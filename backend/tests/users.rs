mod common;

use axum::http::{Method, StatusCode};
use common::{ConfigOverrides, spawn_app};
use serde_json::{Value, json};
use uuid::Uuid;

#[allow(dead_code)]
struct Fixture {
    token: String,
    user_id: Uuid,
    director_user_id: Uuid,
    director_employee_id: Uuid,
    employee_id: Uuid,
}

/// Bootstrap del director + lookup de su `user_id` y `director_employee_id`
/// vía la lista de usuarios. Variante local de `common::bootstrap` que
/// devuelve además esos dos ids.
async fn bootstrap_director(app: &common::TestApp) -> (String, Uuid, Uuid) {
    let token = common::bootstrap(app).await;
    let (_, users_list) =
        common::request_json(app, Method::GET, "/api/v1/users", &token, None).await;
    let user_id: Uuid = users_list["items"][0]["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let director_employee_id: Uuid = users_list["items"][0]["employee_id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    (token, user_id, director_employee_id)
}

async fn make_fixture(app: &common::TestApp) -> Fixture {
    let (token, director_user_id, director_employee_id) = bootstrap_director(app).await;

    // Crear un segundo empleado (sin usuario todavía) para asociarle uno.
    let (_, employee) = common::request_json(
        app,
        Method::POST,
        "/api/v1/employees",
        &token,
        Some(json!({
            "person": {"first_names": "Otro", "last_names": "Docente"},
            "employee_code": common::short_code("EMP"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let employee_id: Uuid = employee["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    Fixture {
        token,
        user_id: director_user_id,
        director_user_id,
        director_employee_id,
        employee_id,
    }
}

fn create_user_body(emp_id: Uuid, email: &str) -> Value {
    json!({
        "employee_id": emp_id,
        "email": email,
        "password": "una-contrasenia-segura-2026"
    })
}

// AC-1: POST válido → 201.
#[tokio::test]
async fn create_user_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(
            f.employee_id,
            &common::unique_email("teacher"),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["status"], "active");
    assert!(json["employee"].is_object());
}

// AC-2: email duplicado → 409.
#[tokio::test]
async fn create_user_should_return_409_when_email_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email = common::unique_email("dup");

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Crear otro empleado para reusar el email
    let (_, employee2) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &f.token,
        Some(json!({
            "person": {"first_names": "X", "last_names": "Y"},
            "employee_code": common::short_code("EMP"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let emp2_id: Uuid = employee2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(emp2_id, &email)),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "user_email_taken"
    );
}

// AC-3: employee ya con usuario → 409.
#[tokio::test]
async fn create_user_should_return_409_when_employee_already_linked() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email1 = common::unique_email("a");
    let email2 = common::unique_email("b");

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email1)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email2)),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "user_employee_already_linked"
    );
}

// AC-4: GET paginado funciona.
#[tokio::test]
async fn list_users_should_paginate() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) =
        common::request_json(&app, Method::GET, "/api/v1/users?limit=1", &f.token, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 1);
    let cursor = json["next_cursor"].as_str();
    if let Some(c) = cursor {
        let (status, _) = common::request_json(
            &app,
            Method::GET,
            &format!("/api/v1/users?limit=10&cursor={c}"),
            &f.token,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
}

// AC-5: GET /users/{id} → 200 con employee anidado.
#[tokio::test]
async fn get_user_should_return_200_with_employee() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email = common::unique_email("g");

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email)),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/users/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["employee"]["id"], f.employee_id.to_string());
}

// AC-6: PATCH status → 200.
#[tokio::test]
async fn update_user_should_return_200_when_status_changes() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email = common::unique_email("p");

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email)),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/users/{id}"),
        &f.token,
        Some(json!({"status": "inactive"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "inactive");
}

// AC-7: DELETE sobre sí mismo (director) → 409 user_cannot_remove_self.
#[tokio::test]
async fn delete_user_should_return_409_when_self_block_for_director() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = common::request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/users/{}", f.director_user_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "user_cannot_remove_self"
    );
}

// AC-8: DELETE sobre otro → 204 y status pasa a blocked.
#[tokio::test]
async fn delete_user_should_return_204_when_blocking_other() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email = common::unique_email("d");

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email)),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = common::request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/users/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/users/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(json["status"], "blocked");
}

// AC-9: POST /users/{id}/password → 204.
#[tokio::test]
async fn admin_reset_password_should_return_204() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email = common::unique_email("r");

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email)),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        &format!("/api/v1/users/{id}/password"),
        &f.token,
        Some(json!({"new_password": "nueva-contrasenia-segura-2026"})),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

// AC-10: Teacher no tiene UserManage → 403.
#[tokio::test]
async fn teacher_cannot_create_user() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &teacher_token,
        Some(create_user_body(f.employee_id, &common::unique_email("t"))),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// ── Case-insensitive email regression tests ─────────────────────────────────

// AC-X: crear usuario con variant mayúscula de email existente → 409.
#[tokio::test]
async fn create_user_should_return_409_when_email_uppercase_variant_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email_lowercase = common::unique_email("bob");

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email_lowercase)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Crear otro empleado para asignarle el usuario con email variant.
    let (_, employee2) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &f.token,
        Some(json!({
            "person": {"first_names": "Otro", "last_names": "Usuario"},
            "employee_code": common::short_code("EMP2"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let emp2_id: Uuid = employee2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status2, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(emp2_id, &email_lowercase.to_uppercase())),
    )
    .await;
    assert_eq!(status2, StatusCode::CONFLICT);
}

// AC-X: actualizar email de usuario a variant mayúscula de otro → 409.
#[tokio::test]
async fn update_user_should_return_409_when_email_uppercase_variant_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email1 = common::unique_email("user1");
    let email2 = common::unique_email("user2");

    // Crear usuario 1.
    let (status1, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email1)),
    )
    .await;
    assert_eq!(status1, StatusCode::CREATED);

    // Crear empleado 2 + usuario 2.
    let (_, employee2) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &f.token,
        Some(json!({
            "person": {"first_names": "Segundo", "last_names": "Usuario"},
            "employee_code": common::short_code("EMP2"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let emp2_id: Uuid = employee2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status2, user2_json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(emp2_id, &email2)),
    )
    .await;
    assert_eq!(status2, StatusCode::CREATED);
    let user2_id: Uuid = user2_json["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Intentar actualizar email de usuario 2 al email variant mayúscula del usuario 1.
    let (status3, _) = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/users/{}", user2_id),
        &f.token,
        Some(json!({"email": email1.to_uppercase()})),
    )
    .await;
    assert_eq!(status3, StatusCode::CONFLICT);
}
