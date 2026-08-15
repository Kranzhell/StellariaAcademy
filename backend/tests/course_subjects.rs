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
    school_year_id: Uuid,
    academic_level_id: Uuid,
    course_id: Uuid,
    subject_id: Uuid,
}

async fn bootstrap(app: &common::TestApp) -> String {
    common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await
}

async fn make_fixture(app: &common::TestApp) -> Fixture {
    let token = bootstrap(app).await;
    let (school_year_id, _lapsos) = common::create_school_year_with_lapsos(app, &token, 2026).await;

    let academic_level_id = common::create_academic_level(app, &token).await;

    let (_, course) = request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": school_year_id,
            "academic_level_id": academic_level_id,
            "section": "A"
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject) = request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &token,
        Some(json!({"name": format!("Materia {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    Fixture {
        token,
        school_year_id,
        academic_level_id,
        course_id,
        subject_id,
    }
}

// AC-1: POST válido → 201 con subject embebido.
#[tokio::test]
async fn create_course_subject_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({
            "subject_id": f.subject_id,
            "weekly_hours": 4,
            "report_card_order": 1
        })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["subject_id"], f.subject_id.to_string());
    assert_eq!(json["weekly_hours"], 4);
    assert!(json["subject"].is_object());
    assert_eq!(json["subject"]["id"], f.subject_id.to_string());
}

// AC-2: subject_id inexistente → 400.
#[tokio::test]
async fn create_course_subject_should_return_400_when_subject_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": Uuid::new_v4()})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-3: subject ya agregado al curso → 409.
#[tokio::test]
async fn create_course_subject_should_return_409_when_already_in_course() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "course_subject_already_in_course"
    );
}

// AC-4: curso inexistente → 404.
#[tokio::test]
async fn create_course_subject_should_return_404_when_course_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", Uuid::new_v4()),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-5: GET /courses/{id}/subjects devuelve solo los del curso con subject eager-loaded.
#[tokio::test]
async fn list_course_subjects_should_return_only_course_subjects() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    // Crear dos course_subjects en el mismo curso
    let (_, subject2) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &f.token,
        Some(json!({"name": format!("M2-{}", Uuid::new_v4())})),
    )
    .await;
    let subject2_id: Uuid = subject2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let _ = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;
    let _ = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": subject2_id})),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["course_id"], f.course_id.to_string());
        assert!(item["subject"].is_object());
    }
}

// AC-6: DELETE → 204; siguiente GET lo excluye.
#[tokio::test]
async fn delete_course_subject_should_return_204_and_soft_delete() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/courses/{}/subjects/{}", f.course_id, f.subject_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, json) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        None,
    )
    .await;
    let items = json["items"].as_array().expect("test assertion");
    assert!(items.is_empty());
}

// AC-7: DELETE con subject no asignado → 404.
#[tokio::test]
async fn delete_course_subject_should_return_404_when_pair_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/courses/{}/subjects/{}", f.course_id, f.subject_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-8: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_create_course_subjects() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    let (status, _) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &teacher_token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// AC-9: PATCH weekly_hours actualiza solo weekly_hours.
#[tokio::test]
async fn patch_course_subject_should_update_weekly_hours() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id, "weekly_hours": 4})),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{}/subjects/{}", f.course_id, f.subject_id),
        &f.token,
        Some(json!({"weekly_hours": 6})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["weekly_hours"], 6);
}

// AC-10: PATCH weekly_hours negativo → 400 validation_error.
#[tokio::test]
async fn patch_course_subject_should_return_400_when_hours_negative() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{}/subjects/{}", f.course_id, f.subject_id),
        &f.token,
        Some(json!({"weekly_hours": -1})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "validation_error"
    );
}

// AC-11: PATCH grading_scale inválido → 400.
#[tokio::test]
async fn patch_course_subject_should_return_400_when_scale_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": f.subject_id})),
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{}/subjects/{}", f.course_id, f.subject_id),
        &f.token,
        Some(json!({"grading_scale": "bogus"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-12: PATCH en pair (course_id, subject_id) inexistente → 404.
#[tokio::test]
async fn patch_course_subject_should_return_404_when_pair_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{}/subjects/{}", f.course_id, f.subject_id),
        &f.token,
        Some(json!({"weekly_hours": 8})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
