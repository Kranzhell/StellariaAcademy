use sea_orm::{
    DatabaseConnection, DatabaseTransaction, EntityTrait, PaginatorTrait, QueryFilter,
    sea_query::{Expr, Value},
};

use crate::core::errors::AppError;
use crate::entities::sea_orm_active_enums::EmployeeType;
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
