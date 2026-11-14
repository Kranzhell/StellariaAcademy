use chrono::Utc;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait, PaginatorTrait};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::{
        employees, people,
        sea_orm_active_enums::{EmployeeType, GenderType, UserStatus},
        users,
    },
    users::RegisterParams,
};

use crate::common::TestApp;

use super::prepare_data;

fn error_code(body: &str) -> String {
    let value: Value = serde_json::from_str(body).expect("error body should be valid JSON");
    value["error"]
        .as_str()
        .expect("error body should contain a code")
        .to_string()
}

async fn count_users(app: &TestApp) -> u64 {
    users::Entity::find()
        .count(&app.app_context.db)
        .await
        .expect("users count should run")
}

/// Inserta persona + empleado + usuario y vincula `users.employee_id`.
async fn create_employee_user(
    app: &TestApp,
    email: &str,
    employee_type: EmployeeType,
) -> users::Model {
    let person = people::ActiveModel {
        first_names: ActiveValue::Set("Docente".to_string()),
        last_names: ActiveValue::Set("Prueba".to_string()),
        gender: ActiveValue::Set(GenderType::Unspecified),
        ..Default::default()
    }
    .insert(&app.app_context.db)
    .await
    .expect("person should be inserted");

    let employee = employees::ActiveModel {
        person_id: ActiveValue::Set(person.id),
        employee_type: ActiveValue::Set(employee_type),
        ..Default::default()
    }
    .insert(&app.app_context.db)
    .await
    .expect("employee should be inserted");

    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: email.split('@').next().unwrap_or("empleado").to_string(),
            email: email.to_string(),
            password: prepare_data::USER_PASSWORD.to_string(),
        },
    )
    .await
    .expect("user should be created");

    let mut active: users::ActiveModel = user.into();
    active.employee_id = ActiveValue::Set(Some(employee.id));
    active
        .update(&app.app_context.db)
        .await
        .expect("user should be linked to employee")
}

// ── Bootstrap ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn bootstrap_returns_201_with_director_role() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "maria_gonzalez",
            "email": "maria@test.edu",
            "password": "una-contrasenia-segura-2026"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert!(body["user_id"].is_string());
    assert_eq!(body["username"], "maria_gonzalez");
    assert_eq!(body["email"], "maria@test.edu");
    assert_eq!(body["role"], "director");
    assert!(
        body["employee_id"].is_string(),
        "el bootstrap vincula empleado desde el inicio"
    );
    assert!(body.get("token").is_none(), "bootstrap no emite token");
    assert_eq!(count_users(&app).await, 1);

    // La persona y el empleado director nacen en la misma transacción.
    let user = users::Model::find_by_email(&app.app_context.db, "maria@test.edu")
        .await
        .expect("user should exist");
    let employee_id = user.employee_id.expect("bootstrap links employee_id");
    let employee = employees::Entity::find_by_id(employee_id)
        .one(&app.app_context.db)
        .await
        .expect("employee query should run")
        .expect("employee should exist");
    assert_eq!(employee.employee_type, EmployeeType::Director);
    assert_eq!(employee.hired_on, Some(chrono::Local::now().date_naive()));
    let person = people::Entity::find_by_id(employee.person_id)
        .one(&app.app_context.db)
        .await
        .expect("person query should run")
        .expect("person should exist");
    assert_eq!(person.first_names, "Directora");
    assert_eq!(person.last_names, "Prueba");
    assert_eq!(person.email.as_deref(), Some("maria@test.edu"));
}

#[tokio::test]
async fn bootstrap_returns_409_when_a_user_already_exists() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "director", "admin@test.edu", "password123").await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "otro",
            "email": "otro@test.edu",
            "password": "password123"
        }))
        .await;

    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "bootstrap_done");
}

#[tokio::test]
async fn bootstrap_returns_400_when_password_is_too_short() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "maria",
            "email": "short@test.edu",
            "password": "sevench"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn bootstrap_accepts_an_eight_character_password() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "maria",
            "email": "minlen@test.edu",
            "password": "12345678"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
}

#[tokio::test]
async fn bootstrap_returns_400_when_email_is_invalid() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "maria",
            "email": "not-an-email",
            "password": "password123"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn bootstrap_normalizes_the_email() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "Directora",
            "email": "  Directora@Test.EDU ",
            "password": "password123"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["email"], "directora@test.edu");
    assert_eq!(body["username"], "directora");
}

#[tokio::test]
async fn concurrent_bootstraps_create_exactly_one_user() {
    let app = TestApp::spawn().await;

    let first = app.server.post("/api/v1/auth/bootstrap").json(&json!({
        "first_names": "Directora",
        "last_names": "Prueba",
        "username": "primero",
        "email": "primero@test.edu",
        "password": "password123"
    }));
    let second = app.server.post("/api/v1/auth/bootstrap").json(&json!({
        "first_names": "Directora",
        "last_names": "Prueba",
        "username": "segundo",
        "email": "segundo@test.edu",
        "password": "password123"
    }));

    let (first, second) = tokio::join!(first, second);
    let first_status = first.status_code();
    let second_status = second.status_code();
    let first_body = first.text();
    let second_body = second.text();
    let mut statuses = vec![first_status.as_u16(), second_status.as_u16()];
    statuses.sort_unstable();

    assert_eq!(
        statuses,
        vec![201, 409],
        "exactamente un bootstrap debe ganar la carrera (primero={first_status}: {first_body} | segundo={second_status}: {second_body})"
    );
    assert_eq!(count_users(&app).await, 1);

    let loser = if first_status == 409 {
        first_body
    } else {
        second_body
    };
    assert_eq!(error_code(&loser), "bootstrap_done");
}

// ── Login ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn login_returns_token_role_expiry_and_employee() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "Directora", "directora@test.edu", "password123").await;

    let before = Utc::now();
    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "directora@test.edu", "password": "password123" }))
        .await;

    assert_eq!(response.status_code(), 200);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert!(body["token"].as_str().is_some_and(|t| !t.is_empty()));
    assert_eq!(body["role"], "director");
    assert!(
        body["employee_id"].is_string(),
        "el Director nace vinculado a su empleado"
    );
    assert!(body["user_id"].is_string());

    let expires_at = body["expires_at"]
        .as_str()
        .expect("expires_at should be a string")
        .parse::<chrono::DateTime<Utc>>()
        .expect("expires_at should be RFC3339");
    assert!(expires_at > before, "expires_at debe estar en el futuro");
}

#[tokio::test]
async fn login_rejects_a_wrong_password() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "Directora", "user@test.edu", "password123").await;

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "user@test.edu", "password": "wrong-password" }))
        .await;

    assert_eq!(response.status_code(), 401);
    assert_eq!(error_code(&response.text()), "invalid_credentials");
}

#[tokio::test]
async fn login_rejects_an_unknown_email() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "nobody@test.edu", "password": "password123" }))
        .await;

    assert_eq!(response.status_code(), 401);
    assert_eq!(error_code(&response.text()), "invalid_credentials");
}

#[tokio::test]
async fn login_is_case_insensitive_for_the_email() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "alice", "alice@test.edu", "password123").await;

    for email in ["ALICE@TEST.EDU", "Alice@Test.Edu", "alice@test.edu"] {
        let response = app
            .server
            .post("/api/v1/auth/login")
            .json(&json!({ "identifier": email, "password": "password123" }))
            .await;
        assert_eq!(response.status_code(), 200, "email {email} debe funcionar");
    }
}

#[tokio::test]
async fn login_accepts_the_username_as_identifier() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "kohl", "kohl@test.edu", "password123").await;

    for identifier in ["kohl", "  KOHL "] {
        let response = app
            .server
            .post("/api/v1/auth/login")
            .json(&json!({ "identifier": identifier, "password": "password123" }))
            .await;
        assert_eq!(response.status_code(), 200, "identifier {identifier}");
    }
}

#[tokio::test]
async fn bootstrap_rejects_an_invalid_username() {
    let app = TestApp::spawn().await;

    for username in ["1kohl", "kohl!", "kohl..academy", "ab"] {
        let response = app
            .server
            .post("/api/v1/auth/bootstrap")
            .json(&json!({
                "first_names": "Directora",
                "last_names": "Prueba",
                "username": username,
                "email": "invalid@test.edu",
                "password": "password123"
            }))
            .await;

        assert_eq!(response.status_code(), 400, "username {username}");
        assert_eq!(error_code(&response.text()), "validation_error");
    }
}

#[tokio::test]
async fn bootstrap_normalizes_the_username() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "first_names": "Directora",
            "last_names": "Prueba",
            "username": "  Maria.Gonzalez  ",
            "email": "maria@test.edu",
            "password": "password123"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["username"], "maria.gonzalez");
}

#[tokio::test]
async fn login_rejects_a_blocked_user() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "Blocked", "blocked@test.edu", "password123").await;

    let user = users::Model::find_by_email(&app.app_context.db, "blocked@test.edu")
        .await
        .expect("user should exist");
    let mut active: users::ActiveModel = user.into();
    active.status = ActiveValue::Set(UserStatus::Blocked);
    active
        .update(&app.app_context.db)
        .await
        .expect("status should update");

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "blocked@test.edu", "password": "password123" }))
        .await;

    assert_eq!(response.status_code(), 403);
    assert_eq!(error_code(&response.text()), "inactive_user");
}

// ── Derivación de rol desde employees.employee_type ─────────────────────────

#[tokio::test]
async fn role_is_derived_from_employee_type() {
    let app = TestApp::spawn().await;

    for (email, employee_type, expected_role) in [
        ("teacher@test.edu", EmployeeType::Teacher, "teacher"),
        (
            "coordinator@test.edu",
            EmployeeType::Coordinator,
            "coordinator",
        ),
        (
            "administrative@test.edu",
            EmployeeType::Administrative,
            "administrative",
        ),
        ("director@test.edu", EmployeeType::Director, "director"),
    ] {
        let user = create_employee_user(&app, email, employee_type).await;

        let response = app
            .server
            .post("/api/v1/auth/login")
            .json(&json!({ "identifier": email, "password": "password123" }))
            .await;

        assert_eq!(response.status_code(), 200, "login de {email}");
        let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
        assert_eq!(body["role"], expected_role, "rol derivado de {email}");
        assert_eq!(
            body["employee_id"].as_str().expect("employee_id claim"),
            user.employee_id.expect("employee_id").to_string()
        );
    }
}

// ── RequirePermission (sonda solo en entorno Test) ──────────────────────────

#[tokio::test]
async fn require_permission_allows_director() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;
    let (key, value) = prepare_data::auth_header(&login.token);

    let response = app
        .server
        .get("/_test/require-permission")
        .add_header(key, value)
        .await;

    assert_eq!(response.status_code(), 200);
}

#[tokio::test]
async fn require_permission_rejects_teacher() {
    let app = TestApp::spawn().await;
    create_employee_user(&app, "profe@test.edu", EmployeeType::Teacher).await;
    let login = prepare_data::login(&app, "profe@test.edu", "password123").await;
    let (key, value) = prepare_data::auth_header(&login.token);

    let response = app
        .server
        .get("/_test/require-permission")
        .add_header(key, value)
        .await;

    assert_eq!(response.status_code(), 403);
    assert_eq!(error_code(&response.text()), "forbidden");
}

#[tokio::test]
async fn require_permission_requires_authentication() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/_test/require-permission").await;
    assert_eq!(response.status_code(), 401);
}

// ── Recuperación de contraseña ──────────────────────────────────────────────

#[tokio::test]
async fn reset_with_an_invalid_token_does_not_reveal_anything() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/reset")
        .json(&json!({ "token": "not-a-real-token", "password": "password123" }))
        .await;

    assert_eq!(response.status_code(), 200);
}

#[tokio::test]
async fn forgot_then_reset_through_http() {
    let app = TestApp::spawn().await;
    prepare_data::bootstrap(&app, "Reset", "reset@test.edu", "password123").await;

    let forgot = app
        .server
        .post("/api/v1/auth/forgot")
        .json(&json!({ "email": "reset@test.edu" }))
        .await;
    assert_eq!(forgot.status_code(), 200);

    let deliveries = app
        .app_context
        .mailer
        .as_ref()
        .expect("mailer must be configured in tests")
        .deliveries();
    assert_eq!(deliveries.count, 1);

    let user = users::Model::find_by_email(&app.app_context.db, "reset@test.edu")
        .await
        .expect("user should exist");
    let token = user.reset_token.expect("reset token should be set");

    let reset = app
        .server
        .post("/api/v1/auth/reset")
        .json(&json!({ "token": token, "password": "new-password-123" }))
        .await;
    assert_eq!(reset.status_code(), 200);

    let relogin = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "reset@test.edu", "password": "new-password-123" }))
        .await;
    assert_eq!(relogin.status_code(), 200);
}
