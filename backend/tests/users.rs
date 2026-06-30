mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{ConfigOverrides, spawn_app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

fn extract_error_code(body_bytes: &[u8]) -> String {
    let json: Value = serde_json::from_slice(body_bytes).expect("test assertion");
    json["error"].as_str().expect("test assertion").to_string()
}

fn auth_header(token: &str) -> (&'static str, String) {
    ("Authorization", format!("Bearer {token}"))
}

async fn request_json(
    app: &common::TestApp,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header(hk, hv);
    let body = match body {
        Some(b) => Body::from(b.to_string()),
        None => Body::empty(),
    };
    let resp = app
        .router
        .clone()
        .oneshot(builder.body(body).expect("test assertion"))
        .await
        .expect("test assertion");
    let status = resp.status();
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("test assertion")
    };
    (status, json)
}

#[allow(dead_code)]
struct Fixture {
    token: String,
    user_id: Uuid,
    director_user_id: Uuid,
    director_employee_id: Uuid,
    employee_id: Uuid,
}

async fn bootstrap(app: &common::TestApp) -> (String, Uuid, Uuid) {
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (_, users_list) = request_json(app, Method::GET, "/api/v1/users", &token, None).await;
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
    let (token, director_user_id, director_employee_id) = bootstrap(app).await;

    // Crear un segundo empleado (sin usuario todavía) para asociarle uno.
    let (_, employee) = request_json(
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

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(
            f.employee_id,
            &format!("teacher{}@test.edu", Uuid::new_v4()),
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
    let email = format!("dup{}@test.edu", Uuid::new_v4());

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Crear otro empleado para reusar el email
    let (_, employee2) = request_json(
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

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(emp2_id, &email)),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "user_email_taken"
    );
}

// AC-3: employee ya con usuario → 409.
#[tokio::test]
async fn create_user_should_return_409_when_employee_already_linked() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email1 = format!("a{}@test.edu", Uuid::new_v4());
    let email2 = format!("b{}@test.edu", Uuid::new_v4());

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email1)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &f.token,
        Some(create_user_body(f.employee_id, &email2)),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "user_employee_already_linked"
    );
}

// AC-4: GET paginado funciona.
#[tokio::test]
async fn list_users_should_paginate() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) =
        request_json(&app, Method::GET, "/api/v1/users?limit=1", &f.token, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 1);
    let cursor = json["next_cursor"].as_str();
    if let Some(c) = cursor {
        let (status, _) = request_json(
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
    let email = format!("g{}@test.edu", Uuid::new_v4());

    let (_, created) = request_json(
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

    let (status, json) = request_json(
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
    let email = format!("p{}@test.edu", Uuid::new_v4());

    let (_, created) = request_json(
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

    let (status, json) = request_json(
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

    let (status, json) = request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/users/{}", f.director_user_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "user_cannot_remove_self"
    );
}

// AC-8: DELETE sobre otro → 204 y status pasa a blocked.
#[tokio::test]
async fn delete_user_should_return_204_when_blocking_other() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let email = format!("d{}@test.edu", Uuid::new_v4());

    let (_, created) = request_json(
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

    let (status, _) = request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/users/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, json) = request_json(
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
    let email = format!("r{}@test.edu", Uuid::new_v4());

    let (_, created) = request_json(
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

    let (status, _) = request_json(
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

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/users",
        &teacher_token,
        Some(create_user_body(
            f.employee_id,
            &format!("t{}@test.edu", Uuid::new_v4()),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
