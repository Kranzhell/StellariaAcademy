use chrono::{DateTime, Utc};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
    sea_query::{Expr, IntoCondition, IntoTableRef, Value},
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
        .filter(Expr::cust_with_values(
            "users.email = $1::citext",
            vec![Value::from(email.to_string())],
        ))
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
        .filter(Expr::cust_with_values(
            "users.email = $1::citext",
            vec![Value::from(email.to_string())],
        ))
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
        .filter(Expr::cust_with_values(
            "users.email = $1::citext",
            vec![Value::from(email.to_string())],
        ))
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
        .filter(Expr::cust_with_values(
            "users.email = $1::citext",
            vec![Value::from(email.to_string())],
        ))
        .filter(Expr::cust_with_values(
            "users.id <> $1::uuid",
            vec![Value::from(exclude_user_id)],
        ))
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
        let filter = Expr::cust_with_values(
            "(users.created_at, users.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(s) = status {
        condition = condition.add(users::Column::Status.eq(s));
    }
    if let Some(e) = email {
        let filter = Expr::cust_with_values("users.email = $1::citext", vec![Value::from(e)])
            .into_condition();
        condition = condition.add(filter);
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

/// Inserta un usuario con `employee_id`, `email` (citext), `password_hash`
/// y `status` dados. Pensado para uso compartido entre bootstrap y
/// gestión administrativa.
pub async fn insert_user_with_password(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    employee_id: Option<Uuid>,
    email: &str,
    password_hash: &str,
    status: UserStatus,
) -> Result<(), AppError> {
    use sea_orm::sea_query::{Alias, Query, TableRef};

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let table: TableRef = (Alias::new("public"), Alias::new("users")).into_table_ref();

    let stmt = Query::insert()
        .into_table(table)
        .columns([
            Alias::new("id"),
            Alias::new("employee_id"),
            Alias::new("email"),
            Alias::new("password_hash"),
            Alias::new("status"),
            Alias::new("created_at"),
            Alias::new("updated_at"),
        ])
        .values_panic([
            user_id.into(),
            employee_id.into(),
            Expr::cust_with_values("$1::citext", vec![Value::from(email.to_string())]),
            password_hash.to_string().into(),
            status.into(),
            now.into(),
            now.into(),
        ])
        .to_owned();

    let result = txn.execute(&stmt).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::Internal("user insert affected 0 rows".into()));
    }
    Ok(())
}

/// Actualiza `email` (citext) y `updated_at` para un usuario dado.
/// Se usa en PATCH.
pub async fn update_user_email(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    new_email: &str,
) -> Result<bool, AppError> {
    use sea_orm::sea_query::{Alias, Query, TableRef};

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let table: TableRef = (Alias::new("public"), Alias::new("users")).into_table_ref();

    let stmt = Query::update()
        .table(table)
        .value(
            Alias::new("email"),
            Expr::cust_with_values("$1::citext", vec![Value::from(new_email.to_string())]),
        )
        .value(Alias::new("updated_at"), now)
        .and_where(Expr::cust_with_values(
            "id = $1::uuid",
            vec![Value::from(user_id)],
        ))
        .to_owned();

    let result = txn.execute(&stmt).await?;
    Ok(result.rows_affected() > 0)
}

/// Actualiza `status` y `updated_at` para un usuario dado.
pub async fn update_user_status(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    new_status: UserStatus,
) -> Result<bool, AppError> {
    use sea_orm::sea_query::{Alias, Query, TableRef};

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let table: TableRef = (Alias::new("public"), Alias::new("users")).into_table_ref();

    let stmt = Query::update()
        .table(table)
        .value(Alias::new("status"), new_status)
        .value(Alias::new("updated_at"), now)
        .and_where(Expr::cust_with_values(
            "id = $1::uuid",
            vec![Value::from(user_id)],
        ))
        .to_owned();

    let result = txn.execute(&stmt).await?;
    Ok(result.rows_affected() > 0)
}

/// Actualiza `password_hash` y `updated_at` para un usuario dado.
pub async fn update_user_password(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    new_password_hash: &str,
) -> Result<bool, AppError> {
    use sea_orm::sea_query::{Alias, Query, TableRef};

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let table: TableRef = (Alias::new("public"), Alias::new("users")).into_table_ref();

    let stmt = Query::update()
        .table(table)
        .value(Alias::new("password_hash"), new_password_hash.to_string())
        .value(Alias::new("updated_at"), now)
        .and_where(Expr::cust_with_values(
            "id = $1::uuid",
            vec![Value::from(user_id)],
        ))
        .to_owned();

    let result = txn.execute(&stmt).await?;
    Ok(result.rows_affected() > 0)
}
