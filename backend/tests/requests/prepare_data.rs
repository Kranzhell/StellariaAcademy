use axum::http::{HeaderName, HeaderValue};
use stellaria_core::{
    models::users,
    views::auth::{BootstrapResponse, LoginResponse},
};

use crate::common::TestApp;

pub const USER_EMAIL: &str = "test@stellaria.local";
pub const USER_USERNAME: &str = "director_test";
pub const USER_PASSWORD: &str = "password123";

pub struct LoggedInUser {
    pub user: users::Model,
    pub token: String,
}

/// Crea la cuenta inicial por el endpoint público de bootstrap y valida el 201.
///
/// El bootstrap crea persona + empleado (`director`) + usuario vinculado, así
/// que el payload incluye el nombre legal del Director.
pub async fn bootstrap(
    app: &TestApp,
    username: &str,
    email: &str,
    password: &str,
) -> BootstrapResponse {
    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&serde_json::json!({
            "username": username,
            "email": email,
            "password": password,
            "first_names": "Director",
            "last_names": "Prueba",
        }))
        .await;

    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "bootstrap failed ({status}): {body}");

    serde_json::from_str(&body).expect("bootstrap response should be valid JSON")
}

/// Inicia sesión por HTTP y devuelve el usuario persistido + el token.
pub async fn login(app: &TestApp, identifier: &str, password: &str) -> LoggedInUser {
    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": identifier,
            "password": password,
        }))
        .await;

    let status = response.status_code();
    let body = response.text();
    let login_response: LoginResponse = serde_json::from_str(&body)
        .unwrap_or_else(|err| panic!("login failed (status {status}): {body} — {err}"));

    LoggedInUser {
        user: users::Model::find_by_identifier(&app.app_context.db, identifier)
            .await
            .expect("logged in user should exist"),
        token: login_response.token,
    }
}

pub async fn init_user_login(app: &TestApp) -> LoggedInUser {
    bootstrap(app, USER_USERNAME, USER_EMAIL, USER_PASSWORD).await;
    login(app, USER_EMAIL, USER_PASSWORD).await
}

pub fn auth_header(token: &str) -> (HeaderName, HeaderValue) {
    let auth_header_value =
        HeaderValue::from_str(&format!("Bearer {token}")).expect("valid auth header");
    (HeaderName::from_static("authorization"), auth_header_value)
}
