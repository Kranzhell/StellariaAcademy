use crate::core::enums::{employee_type_to_str, user_status_to_str};
use crate::models::{
    _entities::{employees, people},
    users as user_rules,
};

pub use crate::services::identity::users::{
    CreateUserRequest, CreateUserResponse, ListUsersQuery, ResetUserPasswordResponse, UserResponse,
    parse_status,
};

impl CreateUserRequest {
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_username_email(&self.username, &self.email)
    }
}

impl UserResponse {
    #[must_use]
    pub fn from_parts(
        user: &crate::models::users::Model,
        employee: Option<&employees::Model>,
        person: Option<&people::Model>,
    ) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            status: user_status_to_str(user.status).to_string(),
            employee_id: user.employee_id,
            employee_name: person
                .map(|person| format!("{} {}", person.first_names, person.last_names)),
            role: employee.map(|employee| employee_type_to_str(employee.employee_type).to_string()),
            created_at: user.created_at.with_timezone(&chrono::Utc),
            must_change_password: user.must_change_password,
        }
    }
}

impl From<&crate::models::users::Model> for UserResponse {
    fn from(user: &crate::models::users::Model) -> Self {
        Self::new(user)
    }
}

impl From<crate::models::users::Model> for UserResponse {
    fn from(user: crate::models::users::Model) -> Self {
        Self::new(&user)
    }
}
