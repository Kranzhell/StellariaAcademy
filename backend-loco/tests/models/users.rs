use chrono::{Duration, offset::Local};
use loco_rs::model::ModelError;
use loco_rs::testing::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, IntoActiveModel};
use serial_test::serial;
use stellaria_core::{
    app::App,
    models::users::{self, Model, RegisterParams},
};

fn register_params(email: &str, password: &str) -> RegisterParams {
    RegisterParams {
        name: "Test User".to_string(),
        email: email.to_string(),
        password: password.to_string(),
    }
}

#[tokio::test]
#[serial]
async fn create_hashes_password_and_normalizes_email() {
    let boot = boot_test::<App>().await.expect("app should boot");
    let params = register_params("  Test@Example.COM ", "password123");

    let user = Model::create_with_password(&boot.app_context.db, &params)
        .await
        .expect("user should be created");

    assert_eq!(user.email, "test@example.com");
    assert_ne!(user.password_hash, params.password);
    assert!(user.verify_password("password123"));
    assert!(!user.verify_password("wrong-password"));
    assert!(!user.api_key.is_empty());
}

#[tokio::test]
#[serial]
async fn duplicate_email_conflicts() {
    let boot = boot_test::<App>().await.expect("app should boot");
    let params = register_params("duplicate@example.com", "password123");

    Model::create_with_password(&boot.app_context.db, &params)
        .await
        .expect("first user should be created");

    let err = Model::create_with_password(&boot.app_context.db, &params)
        .await
        .expect_err("duplicate email must fail");

    assert!(matches!(err, ModelError::EntityAlreadyExists));
}

#[tokio::test]
#[serial]
async fn find_by_email_is_case_insensitive() {
    let boot = boot_test::<App>().await.expect("app should boot");
    Model::create_with_password(
        &boot.app_context.db,
        &register_params("case@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let found = Model::find_by_email(&boot.app_context.db, "CASE@EXAMPLE.COM")
        .await
        .expect("user should be found regardless of case");
    assert_eq!(found.email, "case@example.com");

    assert!(
        Model::find_by_email(&boot.app_context.db, "missing@example.com")
            .await
            .is_err()
    );
}

#[tokio::test]
#[serial]
async fn find_by_id_works_and_rejects_invalid_uuid() {
    let boot = boot_test::<App>().await.expect("app should boot");
    let user = Model::create_with_password(
        &boot.app_context.db,
        &register_params("byid@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let found = Model::find_by_id(&boot.app_context.db, &user.id.to_string())
        .await
        .expect("user should be found by id");
    assert_eq!(found.id, user.id);

    assert!(
        Model::find_by_id(&boot.app_context.db, "not-a-uuid")
            .await
            .is_err()
    );
}

#[tokio::test]
#[serial]
async fn forgot_and_reset_flow() {
    let boot = boot_test::<App>().await.expect("app should boot");
    let user = Model::create_with_password(
        &boot.app_context.db,
        &register_params("reset@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&boot.app_context.db)
        .await
        .expect("reset token should be created");
    let token = user.reset_token.clone().expect("reset token present");
    assert!(user.reset_sent_at.is_some());

    let found = Model::find_by_reset_token(&boot.app_context.db, &token)
        .await
        .expect("reset token should be valid");
    let reset = found
        .into_active_model()
        .reset_password(&boot.app_context.db, "another-password")
        .await
        .expect("password should be reset");
    assert!(reset.reset_token.is_none());
    assert!(reset.verify_password("another-password"));

    assert!(
        Model::find_by_reset_token(&boot.app_context.db, &token)
            .await
            .is_err()
    );
}

#[tokio::test]
#[serial]
async fn expired_reset_token_is_rejected() {
    let boot = boot_test::<App>().await.expect("app should boot");
    let user = Model::create_with_password(
        &boot.app_context.db,
        &register_params("expired@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&boot.app_context.db)
        .await
        .expect("reset token should be created");

    let mut active = user.into_active_model();
    active.reset_sent_at = ActiveValue::Set(Some(
        (Local::now() - Duration::minutes(users::RESET_TOKEN_EXPIRATION_MIN + 1)).into(),
    ));
    let user = active
        .update(&boot.app_context.db)
        .await
        .expect("user should update");

    let token = user.reset_token.expect("reset token present");
    assert!(
        Model::find_by_reset_token(&boot.app_context.db, &token)
            .await
            .is_err()
    );
}

#[test]
fn password_length_boundaries() {
    assert!(users::validate_password("1234567").is_err());
    assert!(users::validate_password("12345678").is_ok());
    assert!(users::validate_password(&"x".repeat(129)).is_err());
}

#[test]
fn email_normalization_trims_and_lowercases() {
    assert_eq!(
        users::normalize_email("  Director@Colegio.Gob.VE "),
        "director@colegio.gob.ve"
    );
}
