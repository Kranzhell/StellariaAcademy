use chrono::{DateTime, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::sea_orm_active_enums::{EmployeeType, UserStatus};
use crate::entities::{employees, users};

/// Usuario con su tipo de empleado, para derivar el rol en el login.
pub struct UserWithRole {
    pub user: users::Model,
    pub employee_type: EmployeeType,
}

pub async fn find_user_by_email(
    db: &DatabaseConnection,
    email: &str,
) -> Result<Option<users::Model>, AppError> {
    let user = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(db)
        .await?;
    Ok(user)
}

pub async fn find_user_with_role_by_email(
    db: &DatabaseConnection,
    email: &str,
) -> Result<Option<UserWithRole>, AppError> {
    let result = users::Entity::find()
        .find_also_related(employees::Entity)
        .filter(users::Column::Email.eq(email))
        .one(db)
        .await?;

    let Some((user, employee)) = result else {
        return Ok(None);
    };
    let Some(employee) = employee else {
        return Ok(None);
    };

    Ok(Some(UserWithRole {
        user,
        employee_type: employee.employee_type,
    }))
}

pub async fn any_user_exists(db: &DatabaseConnection) -> Result<bool, AppError> {
    let count = users::Entity::find().count(db).await?;
    Ok(count > 0)
}

pub async fn any_user_exists_in_txn(txn: &DatabaseTransaction) -> Result<bool, AppError> {
    let count = users::Entity::find().count(txn).await?;
    Ok(count > 0)
}

pub async fn email_taken_in_txn(txn: &DatabaseTransaction, email: &str) -> Result<bool, AppError> {
    let count = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .count(txn)
        .await?;
    Ok(count > 0)
}

pub async fn email_taken_excluding(
    db: &DatabaseConnection,
    email: &str,
    exclude_user_id: Uuid,
) -> Result<bool, AppError> {
    let count = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .filter(users::Column::Id.ne(exclude_user_id))
        .count(db)
        .await?;
    Ok(count > 0)
}

pub async fn find_user_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<users::Model>, AppError> {
    Ok(users::Entity::find_by_id(id).one(db).await?)
}

pub async fn find_employee_active(
    db: &DatabaseConnection,
    id: Uuid,
) -> Result<Option<employees::Model>, AppError> {
    Ok(employees::Entity::find_by_id(id)
        .filter(employees::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_employee_by_id(
    db: &DatabaseConnection,
    id: Uuid,
) -> Result<Option<employees::Model>, AppError> {
    Ok(employees::Entity::find_by_id(id).one(db).await?)
}

/// Resuelve el `employee_id` asociado a un `users.id`. Una cuenta de
/// Teacher sin `employee_id` es un estado de error interno (no se
/// permite registrar usuarios docentes sin empleado vinculado).
pub async fn find_employee_by_user_id<C: ConnectionTrait>(
    db: &C,
    user_id: Uuid,
) -> Result<Option<Uuid>, AppError> {
    let user = users::Entity::find_by_id(user_id).one(db).await?;
    let result = user.and_then(|u| u.employee_id);
    tracing::debug!(user_id = %user_id, employee_id = ?result, "find_employee_by_user_id");
    Ok(result)
}

pub async fn list_users_paginated(
    db: &DatabaseConnection,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    status: Option<UserStatus>,
    email: Option<String>,
    employee_id: Option<Uuid>,
) -> Result<Vec<users::Model>, AppError> {
    use sea_orm::sea_query::Condition;
    let mut condition = Condition::all();

    if let Some((ts, id)) = cursor {
        let filter = Condition::all()
            .add(users::Column::CreatedAt.eq(ts.naive_utc()))
            .add(users::Column::Id.eq(id));
        condition = condition.add(filter);
    }
    if let Some(s) = status {
        condition = condition.add(users::Column::Status.eq(s));
    }
    if let Some(e) = email {
        condition = condition.add(users::Column::Email.eq(e));
    }
    if let Some(emp) = employee_id {
        condition = condition.add(users::Column::EmployeeId.eq(emp));
    }

    let rows = users::Entity::find()
        .filter(condition)
        .order_by_desc(users::Column::CreatedAt)
        .order_by_desc(users::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_employees_by_ids(
    db: &DatabaseConnection,
    ids: Vec<Uuid>,
) -> Result<Vec<employees::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(employees::Entity::find()
        .filter(employees::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

/// Inserta un usuario con `employee_id`, `email`, `password_hash` y `status` dados.
/// Pensado para uso compartido entre bootstrap y gestión administrativa.
pub async fn insert_user_with_password(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    employee_id: Option<Uuid>,
    email: &str,
    password_hash: &str,
    status: UserStatus,
) -> Result<(), AppError> {
    let now: chrono::DateTime<chrono::Utc> = chrono::Utc::now();
    let naive_now = now.naive_utc();

    let active_model = users::ActiveModel {
        id: Set(user_id),
        employee_id: Set(employee_id),
        email: Set(email.to_string()),
        password_hash: Set(Some(password_hash.to_string())),
        external_auth_subject: Set(None),
        status: Set(status),
        created_at: Set(
            sea_orm::entity::prelude::DateTimeWithTimeZone::from_naive_utc_and_offset(
                naive_now,
                chrono::FixedOffset::west_opt(0).expect("UTC offset +00:00 is always valid"),
            ),
        ),
        updated_at: Set(
            sea_orm::entity::prelude::DateTimeWithTimeZone::from_naive_utc_and_offset(
                naive_now,
                chrono::FixedOffset::west_opt(0).expect("UTC offset +00:00 is always valid"),
            ),
        ),
    };

    active_model.insert(txn).await?;
    Ok(())
}

/// Actualiza `email` y `updated_at` para un usuario dado. Se usa en PATCH.
pub async fn update_user_email(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    new_email: &str,
) -> Result<bool, AppError> {
    let user: Option<users::Model> = users::Entity::find_by_id(user_id).one(txn).await?;

    let Some(user) = user else {
        return Ok(false);
    };

    let mut active: users::ActiveModel = user.into();
    active.email = Set(new_email.to_string());
    active.updated_at = Set(
        sea_orm::entity::prelude::DateTimeWithTimeZone::from_naive_utc_and_offset(
            chrono::Utc::now().naive_utc(),
            chrono::FixedOffset::west_opt(0).expect("UTC offset +00:00 is always valid"),
        ),
    );

    active.update(txn).await?;
    Ok(true)
}

/// Actualiza `status` y `updated_at` para un usuario dado.
pub async fn update_user_status(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    new_status: UserStatus,
) -> Result<bool, AppError> {
    let user: Option<users::Model> = users::Entity::find_by_id(user_id).one(txn).await?;

    let Some(user) = user else {
        return Ok(false);
    };

    let mut active: users::ActiveModel = user.into();
    active.status = Set(new_status);
    active.updated_at = Set(
        sea_orm::entity::prelude::DateTimeWithTimeZone::from_naive_utc_and_offset(
            chrono::Utc::now().naive_utc(),
            chrono::FixedOffset::west_opt(0).expect("UTC offset +00:00 is always valid"),
        ),
    );

    active.update(txn).await?;
    Ok(true)
}

/// Actualiza `password_hash` y `updated_at` para un usuario dado.
pub async fn update_user_password(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    new_password_hash: &str,
) -> Result<bool, AppError> {
    let user: Option<users::Model> = users::Entity::find_by_id(user_id).one(txn).await?;

    let Some(user) = user else {
        return Ok(false);
    };

    let mut active: users::ActiveModel = user.into();
    active.password_hash = Set(Some(new_password_hash.to_string()));
    active.updated_at = Set(
        sea_orm::entity::prelude::DateTimeWithTimeZone::from_naive_utc_and_offset(
            chrono::Utc::now().naive_utc(),
            chrono::FixedOffset::west_opt(0).expect("UTC offset +00:00 is always valid"),
        ),
    );

    active.update(txn).await?;
    Ok(true)
}
