use loco_rs::model::ModelError;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use stellaria_core::{
    models::{
        _entities::academic_audit_logs,
        users::{Model, RegisterParams},
    },
    services::identity::users as users_service,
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
async fn update_username_validates_and_audits_the_change() {
    let app = TestApp::spawn().await;
    let user = Model::create_with_password(
        &app.app_context.db,
        &register_params("username@example.com", "password123"),
    )
    .await
    .expect("user should be created");

    let updated =
        users_service::update_username(&app.app_context, user.id, "  New.Alias ", Some(user.id))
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

    let taken = users_service::update_username(&app.app_context, second.id, "FIRST", None)
        .await
        .expect_err("taken username must fail");
    assert!(matches!(taken, ModelError::EntityAlreadyExists));

    let invalid = users_service::update_username(&app.app_context, second.id, "9invalid", None)
        .await
        .expect_err("invalid username must fail");
    assert!(
        invalid
            .to_string()
            .contains("Username must start with a letter")
    );
}
