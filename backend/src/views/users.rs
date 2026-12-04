
use chrono::{DateTime, Utc};
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{
    _entities::{employees, people, sea_orm_active_enums::UserStatus, users},
    users as user_rules,
};

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub employee_id: Uuid,
    pub username: String,
    pub email: String,
}

impl CreateUserRequest {
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_username_email(&self.username, &self.email)
    }
}

#[derive(Debug, Serialize)]
pub struct CreateUserResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    pub temporary_password: String,
}

#[derive(Debug, Serialize)]
pub struct ResetUserPasswordResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    pub temporary_password: String,
}

#[derive(Debug, Deserialize)]
pub struct ListUsersQuery {
    pub employee_id: Option<Uuid>,
    pub q: Option<String>,
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

pub fn parse_status(raw: &str) -> Result<UserStatus, String> {
    match raw.trim().to_lowercase().as_str() {
        "active" => Ok(UserStatus::Active),
        "inactive" => Ok(UserStatus::Inactive),
        "blocked" => Ok(UserStatus::Blocked),
        other => Err(format!(
            "invalid status '{other}' (expected active, inactive or blocked)"
        )),
    }
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub status: String,
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    pub role: Option<String>,
    pub created_at: DateTime<Utc>,
    pub must_change_password: bool,
}

impl UserResponse {
    #[must_use]
    pub fn new(user: &users::Model) -> Self {
        Self::from_parts(user, None, None)
    }

    #[must_use]
    pub fn from_parts(
        user: &users::Model,
        employee: Option<&employees::Model>,
        person: Option<&people::Model>,
    ) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            status: status_to_str(user.status).to_string(),
            employee_id: user.employee_id,
            employee_name: person
                .map(|person| format!("{} {}", person.first_names, person.last_names)),
            role: employee.map(|employee| {
                crate::views::directory::employee_type_to_str(employee.employee_type).to_string()
            }),
            created_at: user.created_at.with_timezone(&Utc),
            must_change_password: user.must_change_password,
        }
    }
}

impl From<&users::Model> for UserResponse {
    fn from(user: &users::Model) -> Self {
        Self::new(user)
    }
}

impl From<users::Model> for UserResponse {
    fn from(user: users::Model) -> Self {
        Self::new(&user)
    }
}

fn status_to_str(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Active => "active",
        UserStatus::Inactive => "inactive",
        UserStatus::Blocked => "blocked",
    }
}
