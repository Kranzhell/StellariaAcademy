//! Tests HTTP de horarios: aulas y bloques semanales.
//!
//! Cubren el CRUD de aulas, la derivación de año/docente en los bloques, la
//! validación transaccional anti-solape (curso, docente y aula; anual vs
//! lapso), el alcance docente y el bloqueo por año cerrado.

use axum::http::{HeaderName, HeaderValue};
use serde_json::{Value, json};

use crate::common::TestApp;

use super::prepare_data;

// ── Utilidades ─────────────────────────────────────────────────────────────

fn body_json(text: &str) -> Value {
    serde_json::from_str(text).expect("response should be valid JSON")
}

fn error_code(text: &str) -> String {
    body_json(text)["error"]
        .as_str()
        .expect("error body should contain a code")
        .to_string()
}

fn id_of(body: &Value) -> String {
    body["id"]
        .as_str()
        .expect("response should contain an id")
        .to_string()
}

fn header(token: &str) -> (HeaderName, HeaderValue) {
    prepare_data::auth_header(token)
}

async fn director_session(app: &TestApp) -> (String, HeaderName, HeaderValue) {
    let login = prepare_data::init_user_login(app).await;
    let (key, value) = header(&login.token);
    (login.token, key, value)
}

async fn create_classroom(
    app: &TestApp,
    token: &str,
    code: &str,
    name: Option<&str>,
    capacity: Option<i32>,
) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/classrooms")
        .add_header(key, value)
        .json(&json!({ "code": code, "name": name, "capacity": capacity }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create classroom failed ({status}): {body}");
    body_json(&body)
}

// ── Aulas ──────────────────────────────────────────────────────────────────

#[tokio::test]
async fn create_classroom_returns_201_with_default_capacity() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let classroom = create_classroom(&app, &token, "A-101", None, None).await;

    assert_eq!(classroom["code"], "A-101");
    assert_eq!(classroom["capacity"], 30);
    assert!(classroom["name"].is_null());
}

#[tokio::test]
async fn create_classroom_trims_code_and_rejects_duplicates() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let created = create_classroom(&app, &token, "  A-101  ", Some("Aula 1"), Some(25)).await;
    assert_eq!(created["code"], "A-101");
    assert_eq!(created["capacity"], 25);

    let (key, value) = header(&token);
    let duplicate = app
        .server
        .post("/api/v1/classrooms")
        .add_header(key, value)
        .json(&json!({ "code": "A-101" }))
        .await;
    assert_eq!(duplicate.status_code(), 409);
    assert_eq!(error_code(&duplicate.text()), "classroom_code_taken");
}

#[tokio::test]
async fn create_classroom_rejects_invalid_payloads() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    for payload in [
        json!({ "code": "" }),
        json!({ "code": "A-101", "capacity": 0 }),
        json!({ "code": "A-101", "capacity": -5 }),
    ] {
        let (key, value) = header(&token);
        let response = app
            .server
            .post("/api/v1/classrooms")
            .add_header(key, value)
            .json(&payload)
            .await;
        assert_eq!(response.status_code(), 400, "payload: {payload}");
        assert_eq!(error_code(&response.text()), "validation_error");
    }
}

#[tokio::test]
async fn list_classrooms_paginates() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    create_classroom(&app, &token, "A-101", None, None).await;
    create_classroom(&app, &token, "A-102", None, None).await;
    create_classroom(&app, &token, "A-103", None, None).await;

    let (key, value) = header(&token);
    let response = app
        .server
        .get("/api/v1/classrooms?page=1&page_size=2")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(body["total_items"], 3);
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 2);
    assert_eq!(body["total_pages"], 2);
}

#[tokio::test]
async fn update_classroom_changes_fields_and_clears_name() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let classroom = create_classroom(&app, &token, "A-101", Some("Aula 1"), None).await;
    let id = id_of(&classroom);

    let (key, value) = header(&token);
    let updated = app
        .server
        .patch(&format!("/api/v1/classrooms/{id}"))
        .add_header(key, value)
        .json(&json!({ "code": "A-201", "name": null, "capacity": 40 }))
        .await;
    assert_eq!(updated.status_code(), 200);
    let body = body_json(&updated.text());
    assert_eq!(body["code"], "A-201");
    assert!(body["name"].is_null());
    assert_eq!(body["capacity"], 40);
}

#[tokio::test]
async fn update_classroom_rejects_duplicate_code() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    create_classroom(&app, &token, "A-101", None, None).await;
    let second = create_classroom(&app, &token, "A-102", None, None).await;

    let (key, value) = header(&token);
    let response = app
        .server
        .patch(&format!("/api/v1/classrooms/{}", id_of(&second)))
        .add_header(key, value)
        .json(&json!({ "code": "A-101" }))
        .await;
    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "classroom_code_taken");
}

#[tokio::test]
async fn soft_delete_classroom_hides_it_and_keeps_code_reserved() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let classroom = create_classroom(&app, &token, "A-101", None, None).await;
    let id = id_of(&classroom);

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/classrooms/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let get = app
        .server
        .get(&format!("/api/v1/classrooms/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);

    let (key, value) = header(&token);
    let list = app
        .server
        .get("/api/v1/classrooms")
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&list.text())["total_items"], 0);

    // El código sigue reservado por el índice UNIQUE de la tabla.
    let (key, value) = header(&token);
    let reuse = app
        .server
        .post("/api/v1/classrooms")
        .add_header(key, value)
        .json(&json!({ "code": "A-101" }))
        .await;
    assert_eq!(reuse.status_code(), 409);
    assert_eq!(error_code(&reuse.text()), "classroom_code_taken");
}
