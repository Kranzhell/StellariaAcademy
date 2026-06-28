use sea_orm::{
    DatabaseConnection, DatabaseTransaction, EntityTrait, FromQueryResult, PaginatorTrait,
    QueryFilter,
    sea_query::{Expr, Value},
};

use crate::core::errors::AppError;
use crate::entities::sea_orm_active_enums::EmployeeType;
use crate::entities::users;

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
    #[derive(FromQueryResult)]
    struct UserRow {
        id: uuid::Uuid,
        employee_id: Option<uuid::Uuid>,
        password_hash: Option<String>,
        external_auth_subject: Option<String>,
        status: String,
        created_at: sea_orm::entity::prelude::DateTimeWithTimeZone,
        updated_at: sea_orm::entity::prelude::DateTimeWithTimeZone,
        email: String,
        employee_type: String,
    }

    let row = UserRow::find_by_statement(sea_orm::Statement::from_sql_and_values(
        db.get_database_backend(),
        "SELECT u.id, u.employee_id, u.password_hash, u.external_auth_subject, \
         u.status, u.created_at, u.updated_at, u.email, e.employee_type \
         FROM users u \
         JOIN employees e ON e.id = u.employee_id \
         WHERE u.email = $1::citext",
        [Value::from(email.to_string())],
    ))
    .one(db)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let status = parse_user_status(&row.status)?;
    let employee_type = parse_employee_type(&row.employee_type)?;

    let user = users::Model {
        id: row.id,
        employee_id: row.employee_id,
        email: row.email,
        password_hash: row.password_hash,
        external_auth_subject: row.external_auth_subject,
        status,
        created_at: row.created_at,
        updated_at: row.updated_at,
    };

    Ok(Some(UserWithRole {
        user,
        employee_type,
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

fn parse_user_status(
    s: &str,
) -> Result<crate::entities::sea_orm_active_enums::UserStatus, AppError> {
    use crate::entities::sea_orm_active_enums::UserStatus;
    match s {
        "active" => Ok(UserStatus::Active),
        "inactive" => Ok(UserStatus::Inactive),
        "blocked" => Ok(UserStatus::Blocked),
        _ => Err(AppError::Internal(format!("unknown user_status: {s}"))),
    }
}

fn parse_employee_type(s: &str) -> Result<EmployeeType, AppError> {
    match s {
        "teacher" => Ok(EmployeeType::Teacher),
        "administrative" => Ok(EmployeeType::Administrative),
        "director" => Ok(EmployeeType::Director),
        "coordinator" => Ok(EmployeeType::Coordinator),
        _ => Err(AppError::Internal(format!("unknown employee_type: {s}"))),
    }
}
