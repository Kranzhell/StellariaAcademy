use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::_entities::users;

#[derive(Debug, Deserialize, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl LoginResponse {
    #[must_use]
    pub fn new(user: &users::Model, token: &str, role: &str) -> Self {
        Self {
            token: token.to_owned(),
            user_id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CurrentResponse {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl CurrentResponse {
    #[must_use]
    pub fn new(user: &users::Model, role: &str) -> Self {
        Self {
            user_id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
        }
    }
}
