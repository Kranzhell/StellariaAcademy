use crate::{
    models::users::{self as user_rules, RegisterParams},
    views::directory::{validate_document_pair, validate_names},
};

pub use crate::services::identity::auth::{
    BootstrapParams, BootstrapResponse, ChangePasswordRequest, CurrentResponse, ForgotParams,
    LoginParams, LoginResponse, PublicContextResponse, ResetParams,
};

impl BootstrapParams {
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_register_params(&RegisterParams {
            username: self.username.clone(),
            email: self.email.clone(),
            password: self.password.clone(),
        })?;
        validate_names(&self.first_names, &self.last_names)?;
        validate_document_pair(
            self.document_type.as_deref(),
            self.document_number.as_deref(),
        )
    }
}

impl ResetParams {
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_password(&self.password)
    }
}

impl ChangePasswordRequest {
    pub fn validate(&self) -> Result<(), String> {
        user_rules::validate_password(&self.new_password)
    }
}
