use serde_json::Value;
use stellaria_core::models::users;

use crate::common::TestApp;

use super::prepare_data;

#[tokio::test]
async fn can_login_and_read_current_user() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    let (auth_key, auth_value) = prepare_data::auth_header(&login.token);
    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(auth_key, auth_value)
        .await;

    assert_eq!(response.status_code(), 200, "current should succeed");

    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["email"], prepare_data::USER_EMAIL);
    assert_eq!(body["username"], prepare_data::USER_USERNAME);
    assert_eq!(body["role"], "director");
    assert_eq!(body["user_id"], login.user.id.to_string());
    assert_eq!(
        body["employee_id"].as_str().expect("employee_id"),
        login
            .user
            .employee_id
            .expect("bootstrap links employee_id")
            .to_string()
    );
}

#[tokio::test]
async fn login_with_invalid_password_is_rejected() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": prepare_data::USER_EMAIL,
            "password": "wrong-password"
        }))
        .await;

    assert_eq!(response.status_code(), 401);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "invalid_credentials");
}

#[tokio::test]
async fn login_with_unknown_email_is_rejected() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": "nobody@stellaria.local",
            "password": "password123"
        }))
        .await;

    assert_eq!(response.status_code(), 401);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "invalid_credentials");
}

#[tokio::test]
async fn can_recover_password() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    let forgot_response = app
        .server
        .post("/api/v1/auth/forgot")
        .json(&serde_json::json!({ "email": prepare_data::USER_EMAIL }))
        .await;
    assert_eq!(forgot_response.status_code(), 200);

    let user = users::Model::find_by_email(&app.app_context.db, prepare_data::USER_EMAIL)
        .await
        .expect("user should exist");
    assert!(user.reset_token.is_some(), "reset token should be set");
    assert!(user.reset_sent_at.is_some(), "reset sent_at should be set");

    let deliveries = app
        .app_context
        .mailer
        .as_ref()
        .expect("mailer must be configured in tests")
        .deliveries();
    assert_eq!(deliveries.count, 1, "one email should be sent");

    let new_password = "new-password-123";
    let reset_response = app
        .server
        .post("/api/v1/auth/reset")
        .json(&serde_json::json!({
            "token": user.reset_token,
            "password": new_password
        }))
        .await;
    assert_eq!(reset_response.status_code(), 200);

    let reloaded = users::Model::find_by_email(&app.app_context.db, prepare_data::USER_EMAIL)
        .await
        .expect("user should exist");
    assert!(
        reloaded.reset_token.is_none(),
        "reset token must be cleared"
    );
    assert!(reloaded.verify_password(new_password));

    let relogin = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": prepare_data::USER_EMAIL,
            "password": new_password
        }))
        .await;
    assert_eq!(relogin.status_code(), 200);
}

#[tokio::test]
async fn reset_rejects_short_password() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    app.server
        .post("/api/v1/auth/forgot")
        .json(&serde_json::json!({ "email": prepare_data::USER_EMAIL }))
        .await;

    let user = users::Model::find_by_email(&app.app_context.db, prepare_data::USER_EMAIL)
        .await
        .expect("user should exist");

    let response = app
        .server
        .post("/api/v1/auth/reset")
        .json(&serde_json::json!({
            "token": user.reset_token,
            "password": "short"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "validation_error");
}

#[tokio::test]
async fn current_requires_a_token() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/api/v1/auth/current").await;
    assert_eq!(response.status_code(), 401);
}

#[tokio::test]
async fn current_rejects_invalid_token() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(
            axum::http::HeaderName::from_static("authorization"),
            axum::http::HeaderValue::from_static("Bearer not-a-jwt"),
        )
        .await;
    assert_eq!(response.status_code(), 401);
}
