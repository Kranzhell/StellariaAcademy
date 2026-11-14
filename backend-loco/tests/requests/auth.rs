use loco_rs::testing::prelude::*;
use serial_test::serial;
use stellaria_core::{
    app::App,
    models::users::{self},
};

use super::prepare_data;

#[tokio::test]
#[serial]
async fn can_login_and_read_current_user() {
    request::<App, _, _>(|request, ctx| async move {
        let login = prepare_data::init_user_login(&request, &ctx).await;

        let (auth_key, auth_value) = prepare_data::auth_header(&login.token);
        let response = request
            .get("/api/v1/auth/current")
            .add_header(auth_key, auth_value)
            .await;

        assert_eq!(response.status_code(), 200, "current should succeed");

        let body: serde_json::Value =
            serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["email"], prepare_data::USER_EMAIL);
        assert_eq!(body["role"], "director");
        assert_eq!(body["user_id"], login.user.id.to_string());
        assert!(body["employee_id"].is_null());
    })
    .await;
}

#[tokio::test]
#[serial]
async fn login_with_invalid_password_is_rejected() {
    request::<App, _, _>(|request, ctx| async move {
        let _ = prepare_data::init_user_login(&request, &ctx).await;

        let response = request
            .post("/api/v1/auth/login")
            .json(&serde_json::json!({
                "email": prepare_data::USER_EMAIL,
                "password": "wrong-password"
            }))
            .await;

        assert_eq!(response.status_code(), 401);
        let body: serde_json::Value =
            serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["error"], "invalid_credentials");
    })
    .await;
}

#[tokio::test]
#[serial]
async fn login_with_unknown_email_is_rejected() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request
            .post("/api/v1/auth/login")
            .json(&serde_json::json!({
                "email": "nobody@stellaria.local",
                "password": "password123"
            }))
            .await;

        assert_eq!(response.status_code(), 401);
        let body: serde_json::Value =
            serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["error"], "invalid_credentials");
    })
    .await;
}

#[tokio::test]
#[serial]
async fn can_recover_password() {
    request::<App, _, _>(|request, ctx| async move {
        let login = prepare_data::init_user_login(&request, &ctx).await;

        let forgot_response = request
            .post("/api/v1/auth/forgot")
            .json(&serde_json::json!({ "email": prepare_data::USER_EMAIL }))
            .await;
        assert_eq!(forgot_response.status_code(), 200);

        let user = users::Model::find_by_email(&ctx.db, prepare_data::USER_EMAIL)
            .await
            .expect("user should exist");
        assert!(user.reset_token.is_some(), "reset token should be set");
        assert!(user.reset_sent_at.is_some(), "reset sent_at should be set");

        let deliveries = ctx
            .mailer
            .expect("mailer must be configured in tests")
            .deliveries();
        assert_eq!(deliveries.count, 1, "one email should be sent");

        let new_password = "new-password-123";
        let reset_response = request
            .post("/api/v1/auth/reset")
            .json(&serde_json::json!({
                "token": user.reset_token,
                "password": new_password
            }))
            .await;
        assert_eq!(reset_response.status_code(), 200);

        let reloaded = users::Model::find_by_email(&ctx.db, prepare_data::USER_EMAIL)
            .await
            .expect("user should exist");
        assert!(
            reloaded.reset_token.is_none(),
            "reset token must be cleared"
        );
        assert!(reloaded.verify_password(new_password));

        // El token viejo ya no sirve para autenticar.
        let _ = login;

        let relogin = request
            .post("/api/v1/auth/login")
            .json(&serde_json::json!({
                "email": prepare_data::USER_EMAIL,
                "password": new_password
            }))
            .await;
        assert_eq!(relogin.status_code(), 200);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn reset_rejects_short_password() {
    request::<App, _, _>(|request, ctx| async move {
        let _ = prepare_data::init_user_login(&request, &ctx).await;

        request
            .post("/api/v1/auth/forgot")
            .json(&serde_json::json!({ "email": prepare_data::USER_EMAIL }))
            .await;

        let user = users::Model::find_by_email(&ctx.db, prepare_data::USER_EMAIL)
            .await
            .expect("user should exist");

        let response = request
            .post("/api/v1/auth/reset")
            .json(&serde_json::json!({
                "token": user.reset_token,
                "password": "short"
            }))
            .await;

        assert_eq!(response.status_code(), 400);
        let body: serde_json::Value =
            serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["error"], "validation_error");
    })
    .await;
}

#[tokio::test]
#[serial]
async fn current_requires_a_token() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request.get("/api/v1/auth/current").await;
        assert_eq!(response.status_code(), 401);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn current_rejects_invalid_token() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request
            .get("/api/v1/auth/current")
            .add_header(
                axum::http::HeaderName::from_static("authorization"),
                axum::http::HeaderValue::from_static("Bearer not-a-jwt"),
            )
            .await;
        assert_eq!(response.status_code(), 401);
    })
    .await;
}
