mod common;

use axum::http::{Method, StatusCode};
use common::{ConfigOverrides, spawn_app};
use serde_json::{Value, json};
use uuid::Uuid;

#[allow(dead_code)]
struct Fixture {
    token: String,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    evaluation_id: Uuid,
}

async fn make_fixture(app: &common::TestApp) -> Fixture {
    let token = common::bootstrap(app).await;

    // school_year + 3 lapsos auto-creados
    let (sy_id, [term_id, _term2_id, _term3_id]) =
        common::create_school_year_with_lapsos(app, &token, 2026).await;

    // academic_level único
    let al_id = common::create_academic_level(app, &token).await;
    let (_, course) = common::request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy_id,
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

    // subject + course_subject
    let (_, subject) = common::request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &token,
        Some(json!({"name": common::unique_name("M")})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs) = common::request_json(
        app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let course_subject_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // student
    let (_, student) = common::request_json(
        app,
        Method::POST,
        "/api/v1/students",
        &token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "T"},
            "student_code": common::unique_slug("STU")
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // enrollment
    let (_, enr) = common::request_json(
        app,
        Method::POST,
        "/api/v1/enrollments",
        &token,
        Some(json!({
            "student_id": student_id,
            "school_year_id": sy_id,
            "course_id": course_id
        })),
    )
    .await;
    let enrollment_id: Uuid = enr["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // evaluation
    let (_, ev) = common::request_json(
        app,
        Method::POST,
        "/api/v1/evaluations",
        &token,
        Some(json!({
            "course_subject_id": course_subject_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "Examen 1",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let evaluation_id: Uuid = ev["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    Fixture {
        token,
        enrollment_id,
        course_subject_id,
        evaluation_id,
    }
}

fn grade_body(f: &Fixture, quantitative: Option<f64>, qualitative: Option<&str>) -> Value {
    json!({
        "enrollment_id": f.enrollment_id,
        "course_subject_id": f.course_subject_id,
        "evaluation_id": f.evaluation_id,
        "quantitative_grade": quantitative,
        "qualitative_grade": qualitative
    })
}

// AC-1: POST con quantitative_grade válido → 201.
#[tokio::test]
async fn create_grade_should_return_201_when_quantitative() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.5), None)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["quantitative_grade"], "15.50");
    assert!(json["supersedes_grade_id"].is_null());
}

// AC-2: POST con qualitative_grade válido → 201 (en un course_subject con escala cualitativa).
#[tokio::test]
async fn create_grade_should_return_201_when_qualitative() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture_with_qualitative_scale(&app).await;

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, None, Some("A"))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["qualitative_grade"], "A");
}

/// Variante del fixture base con `course_subject.grading_scale =
/// qualitative_letters_a_e`. Necesaria para que el contrato
/// `scale_mismatch` introducido en [ADR-0011](../../docs/decisions/0011-teacher-can-write-grades.md)
/// permita notas cualitativas.
async fn make_fixture_with_qualitative_scale(app: &common::TestApp) -> Fixture {
    let token = common::bootstrap_and_login(
        &app.router,
        "director-grade-q@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(app, &token, 2026).await;
    let al_id = common::create_academic_level(app, &token).await;
    let (_, course) = common::request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy_id,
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
    let (_, subject) = common::request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &token,
        Some(json!({
            "name": common::unique_name("Cual"),
            "default_grading_scale": "qualitative_letters_a_e"
        })),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs) = common::request_json(
        app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &token,
        Some(json!({
            "subject_id": subject_id,
            "grading_scale": "qualitative_letters_a_e"
        })),
    )
    .await;
    let course_subject_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, student) = common::request_json(
        app,
        Method::POST,
        "/api/v1/students",
        &token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "T"},
            "student_code": common::unique_slug("STU")
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, enr) = common::request_json(
        app,
        Method::POST,
        "/api/v1/enrollments",
        &token,
        Some(json!({
            "student_id": student_id,
            "school_year_id": sy_id,
            "course_id": course_id
        })),
    )
    .await;
    let enrollment_id: Uuid = enr["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, ev) = common::request_json(
        app,
        Method::POST,
        "/api/v1/evaluations",
        &token,
        Some(json!({
            "course_subject_id": course_subject_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "Examen 1",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let evaluation_id: Uuid = ev["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    Fixture {
        token,
        enrollment_id,
        course_subject_id,
        evaluation_id,
    }
}

// AC-3: POST sin ninguno → 400.
#[tokio::test]
async fn create_grade_should_return_400_when_no_grade_provided() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, None, None)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-4: POST con ambos → 400.
#[tokio::test]
async fn create_grade_should_return_400_when_both_grades_provided() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), Some("A"))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-5: POST duplicado activo (mismo enrollment + evaluation) → 409 grade_already_exists.
#[tokio::test]
async fn create_grade_should_return_409_when_active_grade_already_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(18.0), None)),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "grade_already_exists"
    );
}

// AC-6: PATCH (supersede) → 200 con la nueva fila apuntando a la anterior.
#[tokio::test]
async fn supersede_grade_should_create_new_grade_with_supersedes_id() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, original) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
    )
    .await;
    let original_id: Uuid = original["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, new) = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/grades/{original_id}"),
        &f.token,
        Some(json!({
            "quantitative_grade": 18.0,
            "reason": "Re-calificación por revisión"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(new["quantitative_grade"], "18.00");
    assert_eq!(new["supersedes_grade_id"], original_id.to_string());
    assert!(new["voided_at"].is_null());

    // La nota original ahora está anulada
    let (status, original_after) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/grades/{original_id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(original_after["voided_at"].is_string());
    assert_eq!(
        original_after["void_reason"],
        "Re-calificación por revisión"
    );
}

// AC-7: PATCH sin reason → 400.
#[tokio::test]
async fn supersede_grade_should_return_400_when_no_reason() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/grades/{id}"),
        &f.token,
        Some(json!({"quantitative_grade": 18.0, "reason": "  "})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-8: PATCH sobre nota ya anulada → 409 grade_already_voided.
#[tokio::test]
async fn supersede_grade_should_return_409_when_already_voided() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Supersede una vez
    let _ = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/grades/{id}"),
        &f.token,
        Some(json!({"quantitative_grade": 18.0, "reason": "r"})),
    )
    .await;

    // Supersede la original (que ahora está anulada)
    let (status, json) = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/grades/{id}"),
        &f.token,
        Some(json!({"quantitative_grade": 19.0, "reason": "r2"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "grade_already_voided"
    );
}

// AC-9: GET con filtros funciona.
#[tokio::test]
async fn list_grades_should_filter_by_evaluation() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
    )
    .await;

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/grades?evaluation_id={}", f.evaluation_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["evaluation_id"], f.evaluation_id.to_string());
}

// AC-10: DELETE (void) → 204; anula la nota.
#[tokio::test]
async fn delete_grade_should_void_it() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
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
        &format!("/api/v1/grades/{id}"),
        &f.token,
        Some(json!({"reason": "Error de transcripción"})),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/grades/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["void_reason"], "Error de transcripción");
}

// AC-11: GET /grades/{id} → 200 con evaluación anidada.
#[tokio::test]
async fn get_grade_should_return_200_with_evaluation() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.token,
        Some(grade_body(&f, Some(15.0), None)),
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
        &format!("/api/v1/grades/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(json["evaluation"].is_object());
    assert_eq!(json["evaluation"]["id"], f.evaluation_id.to_string());
}

// AC-12: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_create_grades() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.token,
        "teacher@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) =
        common::request_json(&app, Method::GET, "/api/v1/grades", &teacher_token, None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &teacher_token,
        Some(grade_body(&f, Some(15.0), None)),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
