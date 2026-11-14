use chrono::{Duration, offset::Local};
use loco_rs::model::ModelError;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter,
};
use stellaria_core::models::{
    _entities::academic_audit_logs,
    users::{self, Model, RegisterParams},
};

use crate::common::TestApp;

fn register_params(email: &str, password: &str) -> RegisterParams {
    RegisterParams {
        username: email
            .split('@')
            .next()
            .unwrap_or("test_user")
            .replace('-', "_"),
        email: email.to_string(),
        password: password.to_string(),
    }
}

#[tokio::test]
async fn create_hashes_password_and_normalizes_email() {
    let app = TestApp::spawn().await;
    let params = register_params("  Test@Example.COM ", "password123");

    let user = Model::create_with_password(&app.app_context.db, &params)
        .await
        .expect("user should be created");

    assert_eq!(user.email, "test@example.com");
    assert_ne!(user.password_hash, params.password);
    assert!(user.verify_password("password123"));
    assert!(!user.verify_password("wrong-password"));
    assert!(!user.api_key.is_empty());
}

#[tokio::test]
async fn duplicate_email_conflicts() {
    let app = TestApp::spawn().await;
    let params = register_params("duplicate@example.com", "password123");

    Model::create_with_password(&app.app_context.db, &params)
        .await
        .expect("first user should be created");

    let err = Model::create_with_password(&app.app_context.db, &params)
        .await
        .expect_err("duplicate email must fail");

    assert!(matches!(err, ModelError::EntityAlreadyExists));
}

#[tokio::test]
async fn duplicate_username_conflicts_case_insensitively() {
    let app = TestApp::spawn().await;
    let first = RegisterParams {
        username: "kohl".to_string(),
        email: "first@example.com".to_string(),
        password: "password123".to_string(),
    };
    let second = RegisterParams {
        username: "  KOHL  ".to_string(),
        email: "second@example.com".to_string(),
        password: "password123".to_string(),
    };

    Model::create_with_password(&app.app_context.db, &first)
        .await
        .expect("first user should be created");

    let err = Model::create_with_password(&app.app_context.db, &second)
        .await
        .expect_err("duplicate username must fail");

    assert!(matches!(err, ModelError::EntityAlreadyExists));
}

#[tokio::test]
async fn find_by_username_is_case_insensitive() {
    let app = TestApp::spawn().await;
    Model::create_with_password(
        &app.app_context.db,
        &register_params("username@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let found = Model::find_by_username(&app.app_context.db, "  Username ")
        .await
        .expect("user should be found regardless of case");
    assert_eq!(found.username, "username");
}

#[tokio::test]
async fn update_username_validates_and_audits_the_change() {
    let app = TestApp::spawn().await;
    let user = Model::create_with_password(
        &app.app_context.db,
        &register_params("username@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let updated =
        Model::update_username(&app.app_context.db, user.id, "  New.Alias ", Some(user.id))
            .await
            .expect("username should update");

    assert_eq!(updated.username, "new.alias");

    let logs = academic_audit_logs::Entity::find()
        .filter(academic_audit_logs::Column::EntityId.eq(user.id))
        .all(&app.app_context.db)
        .await
        .expect("audit logs should be readable");

    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].action, "update_username");
    assert_eq!(logs[0].actor_user_id, Some(user.id));
    assert_eq!(
        logs[0].before_data.as_ref().expect("before data")["username"],
        "username"
    );
    assert_eq!(
        logs[0].after_data.as_ref().expect("after data")["username"],
        "new.alias"
    );
}

#[tokio::test]
async fn update_username_rejects_invalid_or_taken_alias() {
    let app = TestApp::spawn().await;
    Model::create_with_password(
        &app.app_context.db,
        &register_params("first@example.com", "password123"),
    )
    .await
    .expect("first user should be created");
    let second = Model::create_with_password(
        &app.app_context.db,
        &register_params("second@example.com", "password123"),
    )
    .await
    .expect("second user should be created");

    let taken = Model::update_username(&app.app_context.db, second.id, "FIRST", None)
        .await
        .expect_err("taken username must fail");
    assert!(matches!(taken, ModelError::EntityAlreadyExists));

    let invalid = Model::update_username(&app.app_context.db, second.id, "9invalid", None)
        .await
        .expect_err("invalid username must fail");
    assert!(
        invalid
            .to_string()
            .contains("Username must start with a letter")
    );
}

#[tokio::test]
async fn find_by_identifier_accepts_email_and_username() {
    let app = TestApp::spawn().await;
    let user = Model::create_with_password(
        &app.app_context.db,
        &register_params("both@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let by_email = Model::find_by_identifier(&app.app_context.db, "BOTH@example.com")
        .await
        .expect("email should resolve");
    let by_username = Model::find_by_identifier(&app.app_context.db, "BOTH")
        .await
        .expect("username should resolve");

    assert_eq!(by_email.id, user.id);
    assert_eq!(by_username.id, user.id);
}

#[tokio::test]
async fn find_by_email_is_case_insensitive() {
    let app = TestApp::spawn().await;
    Model::create_with_password(
        &app.app_context.db,
        &register_params("case@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let found = Model::find_by_email(&app.app_context.db, "CASE@EXAMPLE.COM")
        .await
        .expect("user should be found regardless of case");
    assert_eq!(found.email, "case@example.com");

    assert!(
        Model::find_by_email(&app.app_context.db, "missing@example.com")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn find_by_id_works_and_rejects_invalid_uuid() {
    let app = TestApp::spawn().await;
    let user = Model::create_with_password(
        &app.app_context.db,
        &register_params("byid@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let found = Model::find_by_id(&app.app_context.db, &user.id.to_string())
        .await
        .expect("user should be found by id");
    assert_eq!(found.id, user.id);

    assert!(
        Model::find_by_id(&app.app_context.db, "not-a-uuid")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn forgot_and_reset_flow() {
    let app = TestApp::spawn().await;
    let user = Model::create_with_password(
        &app.app_context.db,
        &register_params("reset@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&app.app_context.db)
        .await
        .expect("reset token should be created");
    let token = user.reset_token.clone().expect("reset token present");
    assert!(user.reset_sent_at.is_some());

    let found = Model::find_by_reset_token(&app.app_context.db, &token)
        .await
        .expect("reset token should be valid");
    let reset = found
        .into_active_model()
        .reset_password(&app.app_context.db, "another-password")
        .await
        .expect("password should be reset");
    assert!(reset.reset_token.is_none());
    assert!(reset.verify_password("another-password"));

    assert!(
        Model::find_by_reset_token(&app.app_context.db, &token)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn expired_reset_token_is_rejected() {
    let app = TestApp::spawn().await;
    let user = Model::create_with_password(
        &app.app_context.db,
        &register_params("expired@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&app.app_context.db)
        .await
        .expect("reset token should be created");

    let mut active = user.into_active_model();
    active.reset_sent_at = ActiveValue::Set(Some(
        (Local::now() - Duration::minutes(users::RESET_TOKEN_EXPIRATION_MIN + 1)).into(),
    ));
    let user = active
        .update(&app.app_context.db)
        .await
        .expect("user should update");

    let token = user.reset_token.expect("reset token present");
    assert!(
        Model::find_by_reset_token(&app.app_context.db, &token)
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

#[test]
fn username_normalization_trims_and_lowercases() {
    assert_eq!(users::normalize_username("  Kohl.Academy "), "kohl.academy");
}

#[test]
fn username_rules_reject_invalid_aliases() {
    for invalid in [
        "",
        "ab",
        "1kohl",
        "kohl!",
        "kohl@home",
        "kohl..academy",
        "kohl.",
        "kohl academy",
    ] {
        assert!(
            users::validate_username(invalid).is_err(),
            "{invalid:?} should be rejected"
        );
    }

    let too_long = "a".repeat(users::USERNAME_MAX_LENGTH + 1);
    assert!(users::validate_username(&too_long).is_err());
}

#[test]
fn username_rules_accept_canonical_aliases() {
    for valid in ["kohl", "kohl.academy", "kohl_academy", "k0hl", "abc"] {
        assert!(
            users::validate_username(valid).is_ok(),
            "{valid:?} should be accepted"
        );
    }

    let max_length = "a".repeat(users::USERNAME_MAX_LENGTH);
    assert!(users::validate_username(&max_length).is_ok());
    assert!(users::validate_username("  Kohl.Academy  ").is_ok());
}
