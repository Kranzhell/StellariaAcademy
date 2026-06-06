use sea_orm::{sea_query::Expr, DatabaseConnection, EntityTrait, QueryFilter};

use crate::core::errors::AppError;
use crate::entities::users;

pub async fn find_user_by_email(
    db: &DatabaseConnection,
    email: &str,
) -> Result<Option<users::Model>, AppError> {
    let email_values: Vec<sea_orm::Value> = vec![email.into()];
    let user = users::Entity::find()
        .filter(Expr::cust_with_values(
            "users.email = $1::citext",
            email_values,
        ))
        .one(db)
        .await?;
    Ok(user)
}

pub async fn any_user_exists(db: &DatabaseConnection) -> Result<bool, AppError> {
    let any_user = users::Entity::find().one(db).await?;
    Ok(any_user.is_some())
}
