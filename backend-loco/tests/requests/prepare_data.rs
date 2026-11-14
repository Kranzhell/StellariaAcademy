use axum::http::{HeaderName, HeaderValue};
use stellaria_core::{
    models::users::{self, RegisterParams},
    views::auth::LoginResponse,
};

use crate::common::TestApp;

pub const USER_EMAIL: &str = "test@stellaria.local";
pub const USER_PASSWORD: &str = "password123";

pub struct LoggedInUser {
    pub user: users::Model,
    pub token: String,
}

pub async fn init_user_login(app: &TestApp) -> LoggedInUser {
    let params = RegisterParams {
        name: "Director Test".to_string(),
        email: USER_EMAIL.to_string(),
        password: USER_PASSWORD.to_string(),
    };

    users::Model::create_with_password(&app.app_context.db, &params)
        .await
        .expect("test user should be created");

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "email": USER_EMAIL,
            "password": USER_PASSWORD
        }))
        .await;

    let status = response.status_code();
    let body = response.text();
    let login_response: LoginResponse = serde_json::from_str(&body)
        .unwrap_or_else(|err| panic!("login failed (status {status}): {body} — {err}"));

    LoggedInUser {
        user: users::Model::find_by_email(&app.app_context.db, USER_EMAIL)
            .await
            .expect("test user should exist"),
        token: login_response.token,
    }
}

pub fn auth_header(token: &str) -> (HeaderName, HeaderValue) {
    let auth_header_value =
        HeaderValue::from_str(&format!("Bearer {token}")).expect("valid auth header");
    (HeaderName::from_static("authorization"), auth_header_value)
}
