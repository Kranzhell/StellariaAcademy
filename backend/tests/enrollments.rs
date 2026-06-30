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

struct Fixture {
    token: String,
    school_year_id: Uuid,
    course_id: Uuid,
    student_id: Uuid,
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

    let (_, sy) = request_json(
        app,
        Method::POST,
        "/api/v1/school-years",
        &token,
        Some(json!({
            "code": common::short_code("SY"),
            "name": "Año",
            "start_date": "2026-09-15",
            "end_date": "2027-07-15"
        })),
    )
    .await;
    let school_year_id: Uuid = sy["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, al) = request_json(
        app,
        Method::POST,
        "/api/v1/academic-levels",
        &token,
        Some(json!({
            "level_number": 1,
            "name": format!("Nivel {}", Uuid::new_v4()),
            "stage": "primary",
            "default_grading_scale": "quantitative_0_20"
        })),
    )
    .await;
    let al_id: Uuid = al["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, course) = request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": school_year_id,
            "academic_level_id": al_id,
            "section": "A"
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, student) = request_json(
        app,
        Method::POST,
        "/api/v1/students",
        &token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "T"},
            "student_code": format!("STU-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    Fixture {
        token,
        school_year_id,
        course_id,
        student_id,
    }
}

// AC-1: POST válido con status=active por defecto → 201.
#[tokio::test]
async fn create_enrollment_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["status"], "active");
    assert!(json["student"].is_object());
    assert!(json["course"].is_object());
}

// AC-2: student_id inexistente → 400.
#[tokio::test]
async fn create_enrollment_should_return_400_when_student_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": Uuid::new_v4(),
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-3: course_id y school_year_id que no se corresponden → 400.
#[tokio::test]
async fn create_enrollment_should_return_400_when_course_year_mismatch() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    // Crear otro año y curso
    let (_, sy2) = request_json(
        &app,
        Method::POST,
        "/api/v1/school-years",
        &f.token,
        Some(json!({
            "code": common::short_code("SY2"),
            "name": "Año 2",
            "start_date": "2027-09-15",
            "end_date": "2028-07-15"
        })),
    )
    .await;
    let sy2_id: Uuid = sy2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // course_id de f, school_year_id de sy2 → mismatch
    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": sy2_id,
            "course_id": f.course_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-4: estudiante ya con matrícula activa en el mismo año → 409.
#[tokio::test]
async fn create_enrollment_should_return_409_when_already_active_in_year() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Crear otro curso en el mismo año y nivel
    let (_, al) = request_json(
        &app,
        Method::POST,
        "/api/v1/academic-levels",
        &f.token,
        Some(json!({
            "level_number": 1,
            "name": format!("Nivel2-{}", Uuid::new_v4()),
            "stage": "primary",
            "default_grading_scale": "quantitative_0_20"
        })),
    )
    .await;
    let al_id: Uuid = al["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, course2) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &f.token,
        Some(json!({
            "school_year_id": f.school_year_id,
            "academic_level_id": al_id,
            "section": "B"
        })),
    )
    .await;
    let course2_id: Uuid = course2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": course2_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "enrollment_already_exists"
    );
}

// AC-5: GET con ?student_id= filtra.
#[tokio::test]
async fn list_enrollments_should_filter_by_student() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/enrollments?student_id={}", f.student_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["student_id"], f.student_id.to_string());
}

// AC-6: GET con ?status=withdrawn filtra.
#[tokio::test]
async fn list_enrollments_should_filter_by_status() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Hacer patch a withdrawn
    let _ = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({
            "status": "withdrawn",
            "withdrawal_date": "2026-12-15"
        })),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        "/api/v1/enrollments?status=withdrawn",
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["status"], "withdrawn");
}

// AC-7: GET /enrollments/{id} → 200 con student y course anidados.
#[tokio::test]
async fn get_enrollment_should_return_200_with_relations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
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
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["student"]["id"], f.student_id.to_string());
    assert_eq!(json["course"]["id"], f.course_id.to_string());
}

// AC-8: PATCH de active a withdrawn con withdrawal_date válido → 200.
#[tokio::test]
async fn patch_enrollment_to_withdrawn_should_return_200_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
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
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({
            "status": "withdrawn",
            "withdrawal_date": "2026-12-15"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "withdrawn");
    assert_eq!(json["withdrawal_date"], "2026-12-15");
}

// AC-9: PATCH a withdrawn sin withdrawal_date → 400.
#[tokio::test]
async fn patch_enrollment_to_withdrawn_should_return_400_when_no_date() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({"status": "withdrawn"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-10: PATCH a withdrawn con withdrawal_date < enrollment_date → 400.
#[tokio::test]
async fn patch_enrollment_to_withdrawn_should_return_400_when_date_before_enrollment() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id,
            "enrollment_date": "2026-09-20"
        })),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({
            "status": "withdrawn",
            "withdrawal_date": "2026-09-10"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-11: PATCH de withdrawn a active → 409 terminal.
#[tokio::test]
async fn patch_enrollment_should_return_409_when_from_terminal() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // withdrawn
    let _ = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({
            "status": "withdrawn",
            "withdrawal_date": "2026-12-15"
        })),
    )
    .await;

    // active (debe fallar)
    let (status, json) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({"status": "active"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "enrollment_invalid_status_transition"
    );
}

// AC-12: PATCH de active a promoted → 200.
#[tokio::test]
async fn patch_enrollment_to_promoted_should_return_200() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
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
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        Some(json!({"status": "promoted"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "promoted");
}

// AC-13: DELETE → 204; permite volver a matricular.
#[tokio::test]
async fn delete_enrollment_should_return_204_and_free_slot() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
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
        &format!("/api/v1/enrollments/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Soft delete libera el slot del índice único parcial
    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &f.token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

// AC-14: Teacher puede GET pero no POST ni PATCH.
#[tokio::test]
async fn teacher_can_read_but_not_write_enrollments() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    let (status, _) = request_json(
        &app,
        Method::GET,
        "/api/v1/enrollments",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &teacher_token,
        Some(json!({
            "student_id": f.student_id,
            "school_year_id": f.school_year_id,
            "course_id": f.course_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
