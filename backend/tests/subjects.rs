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

async fn create_subject(app: &common::TestApp, token: &str, body: Value) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/subjects")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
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

async fn list_subjects(app: &common::TestApp, token: &str, query: &str) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let uri = if query.is_empty() {
        "/api/v1/subjects".to_string()
    } else {
        format!("/api/v1/subjects?{query}")
    };
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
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

async fn get_subject(app: &common::TestApp, token: &str, id: Uuid) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/subjects/{id}"))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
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

async fn delete_subject(app: &common::TestApp, token: &str, id: Uuid) -> StatusCode {
    let (hk, hv) = auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/subjects/{id}"))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    resp.status()
}

async fn patch_subject(app: &common::TestApp, token: &str, id: Uuid, body: Value) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/subjects/{id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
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

// AC-1: POST con code + name + scale válidos → 201 con id.
#[tokio::test]
async fn create_subject_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, json) = create_subject(
        &app,
        &token,
        json!({
            "code": "MAT",
            "name": "Matemáticas",
            "default_grading_scale": "quantitative_1_20"
        }),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["code"], "MAT");
    assert_eq!(json["name"], "Matemáticas");
    assert_eq!(json["default_grading_scale"], "quantitative_1_20");
    assert!(json["id"].is_string());
}

// AC-2: code duplicado entre activos → 409 subject_code_taken.
#[tokio::test]
async fn create_subject_should_return_409_when_code_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) =
        create_subject(&app, &token, json!({"code": "MAT", "name": "Matemáticas"})).await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = create_subject(
        &app,
        &token,
        json!({"code": "MAT", "name": "Matemáticas II"}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "subject_code_taken"
    );
}

// AC-3: name duplicado → 409 subject_name_taken.
#[tokio::test]
async fn create_subject_should_return_409_when_name_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = create_subject(&app, &token, json!({"name": "Historia"})).await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) =
        create_subject(&app, &token, json!({"code": "HIST", "name": "Historia"})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "subject_name_taken"
    );
}

// AC-4: report_card_order = 0 → 400 validation_error.
#[tokio::test]
async fn create_subject_should_return_400_when_report_order_zero() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, json) = create_subject(
        &app,
        &token,
        json!({"name": "Física", "report_card_order": 0}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "validation_error"
    );
}

// AC-5: name vacío → 400.
#[tokio::test]
async fn create_subject_should_return_400_when_name_empty() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = create_subject(&app, &token, json!({"name": "   "})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-6: GET /subjects sin cursor → 200 con estructura paginada.
#[tokio::test]
async fn list_subjects_should_return_200_with_page_structure() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let _ = create_subject(&app, &token, json!({"name": "A"})).await;
    let _ = create_subject(&app, &token, json!({"name": "B"})).await;

    let (status, json) = list_subjects(&app, &token, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(json["items"].is_array());
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 2);
    assert!(json["next_cursor"].is_null());
}

// AC-7: GET con limit=2 y 3 creados → next_cursor presente, segunda página trae el resto.
#[tokio::test]
async fn list_subjects_should_paginate_with_cursor() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let _ = create_subject(&app, &token, json!({"name": "A"})).await;
    let _ = create_subject(&app, &token, json!({"name": "B"})).await;
    let _ = create_subject(&app, &token, json!({"name": "C"})).await;

    let (status, page1) = list_subjects(&app, &token, "limit=2").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page1["items"].as_array().expect("test assertion").len(), 2);
    let cursor = page1["next_cursor"].as_str().expect("test assertion");
    assert!(!cursor.is_empty());

    let (status, page2) = list_subjects(&app, &token, &format!("limit=2&cursor={cursor}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page2["items"].as_array().expect("test assertion").len(), 1);
    assert!(page2["next_cursor"].is_null());
}

// AC-8: GET /subjects/{id} válido → 200.
#[tokio::test]
async fn get_subject_should_return_200_when_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, created) = create_subject(&app, &token, json!({"name": "Química"})).await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = get_subject(&app, &token, id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["name"], "Química");
}

// AC-9: GET /subjects/{id} inexistente → 404.
#[tokio::test]
async fn get_subject_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = get_subject(&app, &token, Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-10: GET /subjects/{id} soft-deleted → 404.
#[tokio::test]
async fn get_subject_should_return_404_after_soft_delete() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, created) = create_subject(&app, &token, json!({"name": "Biología"})).await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let status = delete_subject(&app, &token, id).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = get_subject(&app, &token, id).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-11: DELETE → 204; siguiente GET → 404.
#[tokio::test]
async fn delete_subject_should_return_204_and_soft_delete() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, created) = create_subject(&app, &token, json!({"name": "Geografía"})).await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let status = delete_subject(&app, &token, id).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = get_subject(&app, &token, id).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-12: DELETE /subjects/{id} inexistente → 404.
#[tokio::test]
async fn delete_subject_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let status = delete_subject(&app, &token, Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-13: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_create_subjects() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let _ = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    // GET funciona
    let (status, _) = list_subjects(&app, &teacher_token, "").await;
    assert_eq!(status, StatusCode::OK);

    // POST falla
    let (status, _) = create_subject(&app, &teacher_token, json!({"name": "X"})).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // DELETE falla
    let status = delete_subject(&app, &teacher_token, Uuid::new_v4()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// AC-14: Director puede POST (201).
#[tokio::test]
async fn director_can_create_subjects() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = create_subject(&app, &token, json!({"name": "Educación Física"})).await;
    assert_eq!(status, StatusCode::CREATED);
}

// AC-15: Soft delete permite volver a crear con el mismo code (unicidad parcial).
#[tokio::test]
async fn soft_deleted_subject_frees_unique_code() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status1, _) =
        create_subject(&app, &token, json!({"code": "MAT", "name": "Matemáticas"})).await;
    assert_eq!(status1, StatusCode::CREATED);

    let (_, created) = create_subject(
        &app,
        &token,
        json!({"code": "MAT2", "name": "Matemáticas II"}),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let status = delete_subject(&app, &token, id).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Ahora puedo crear otra con el mismo code MAT2
    let (status2, _) = create_subject(
        &app,
        &token,
        json!({"code": "MAT2", "name": "Matemáticas II (nuevo)"}),
    )
    .await;
    assert_eq!(status2, StatusCode::CREATED);
}

// AC-16: Filtro ?is_specialty=true devuelve solo los specialty.
#[tokio::test]
async fn list_subjects_should_filter_by_is_specialty() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let _ = create_subject(&app, &token, json!({"name": "Común"})).await;
    let _ = create_subject(
        &app,
        &token,
        json!({"name": "Especial", "is_specialty": true}),
    )
    .await;

    let (status, json) = list_subjects(&app, &token, "is_specialty=true").await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["name"], "Especial");
}

// AC-17: PATCH name actualiza solo el nombre, conserva el resto.
#[tokio::test]
async fn patch_subject_should_update_name_and_preserve_rest() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, created) = create_subject(
        &app,
        &token,
        json!({"code": "MAT", "name": "Matemáticas"}),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) =
        patch_subject(&app, &token, id, json!({"name": "Matemáticas I"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["name"], "Matemáticas I");
    assert_eq!(json["code"], "MAT");
}

// AC-18: PATCH code a un code ya tomado → 409 subject_code_taken.
#[tokio::test]
async fn patch_subject_should_return_409_when_code_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let _ = create_subject(&app, &token, json!({"code": "MAT", "name": "Matemáticas"})).await;
    let (_, created) =
        create_subject(&app, &token, json!({"name": "Física"})).await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) =
        patch_subject(&app, &token, id, json!({"code": "MAT"})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "subject_code_taken"
    );
}

// AC-19: PATCH report_card_order = 0 → 400 validation_error.
#[tokio::test]
async fn patch_subject_should_return_400_when_report_order_zero() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, created) = create_subject(&app, &token, json!({"name": "Química"})).await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) =
        patch_subject(&app, &token, id, json!({"report_card_order": 0})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "validation_error"
    );
}

// AC-20: PATCH default_grading_scale inválido → 400.
#[tokio::test]
async fn patch_subject_should_return_400_when_scale_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, created) = create_subject(&app, &token, json!({"name": "Biología"})).await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = patch_subject(
        &app,
        &token,
        id,
        json!({"default_grading_scale": "bogus"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-21: PATCH subject inexistente → 404.
#[tokio::test]
async fn patch_subject_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) =
        patch_subject(&app, &token, Uuid::new_v4(), json!({"name": "X"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
