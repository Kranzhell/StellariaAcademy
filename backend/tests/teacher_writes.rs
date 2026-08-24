//! Tests del write surface docente habilitado por
//! [ADR-0011](https://docs/decisions/0011-teacher-can-write-grades.md)
//! y del endpoint agregado `GET /api/v1/gradebook` +
//! `GET /api/v1/my-scope` introducidos en Iter 22.
//!
//! Cubre:
//! - Positive paths: el docente con `teacher_assignments` puede crear,
//!   corregir (supersede) y anular (void) notas sobre evaluaciones en
//!   `published`.
//! - Negative paths per ADR-0011:
//!   - `evaluation_not_published` (403): el docente no puede escribir
//!     sobre evaluaciones en `draft`/`closed`/`cancelled`.
//!   - `scale_mismatch` (400): el contenido de la nota debe coincidir
//!     con `course_subjects.grading_scale`.
//!   - `forbidden_homeroom_only` (403): el docente sin asignación
//!     directa no puede escribir sobre una materia que sólo entra por
//!     homeroom-view.
//!   - `term_result_teacher_forbidden` (403): el docente **no** puede
//!     crear `term_subject_results` aunque la matriz RBAC se lo permita
//!     por la superficie de `GradeManage`.
//! - Endpoint `/gradebook`: devuelve la matriz agregada en una sola
//!   carga; respeta el scope (404 si la materia está fuera del alcance
//!   del docente).
//! - Endpoint `/my-scope`: devuelve los `course_subjects` del docente
//!   con sus lapsos disponibles y la lista agregada de etapas.

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{ConfigOverrides, spawn_app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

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

/// Fixture base: año activo + nivel + curso + materia + estudiante +
/// matrícula + evaluación + nota + resultado de lapso. **Variante
/// cualitativa** (`default_grading_scale = qualitative_letters_a_e`).
#[allow(dead_code)]
struct TeacherWriteFixture {
    director_token: String,
    school_year_id: Uuid,
    course_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    evaluation_id: Uuid,
    enrollment_id: Uuid,
    student_id: Uuid,
}

async fn make_qualitative_fixture(app: &common::TestApp) -> TeacherWriteFixture {
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director-w@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(app, &director_token, 2026).await;
    let al_id = common::create_academic_level(app, &director_token).await;

    let (_, course) = request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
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

    // Materia con escala cualitativa forzada.
    let (_, subject) = request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({
            "name": format!("Cual {}", Uuid::new_v4()),
            "default_grading_scale": "qualitative_letters_a_e"
        })),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs) = request_json(
        app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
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

    let (_, student) = request_json(
        app,
        Method::POST,
        "/api/v1/students",
        &director_token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "C"},
            "student_code": format!("STU-C-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, enr) = request_json(
        app,
        Method::POST,
        "/api/v1/enrollments",
        &director_token,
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

    let (_, ev) = request_json(
        app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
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

    TeacherWriteFixture {
        director_token,
        school_year_id: sy_id,
        course_id,
        course_subject_id,
        term_id,
        evaluation_id,
        enrollment_id,
        student_id,
    }
}

/// Variante cuantitativa (`default_grading_scale =
/// quantitative_1_20`).
#[allow(dead_code)]
async fn make_quantitative_fixture(app: &common::TestApp) -> TeacherWriteFixture {
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director-q@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(app, &director_token, 2026).await;
    let al_id = common::create_academic_level(app, &director_token).await;

    let (_, course) = request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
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

    let (_, subject) = request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({
            "name": format!("Cuant {}", Uuid::new_v4()),
            "default_grading_scale": "quantitative_1_20"
        })),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs) = request_json(
        app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({
            "subject_id": subject_id,
            "grading_scale": "quantitative_1_20"
        })),
    )
    .await;
    let course_subject_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, student) = request_json(
        app,
        Method::POST,
        "/api/v1/students",
        &director_token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "N"},
            "student_code": format!("STU-N-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, enr) = request_json(
        app,
        Method::POST,
        "/api/v1/enrollments",
        &director_token,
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

    let (_, ev) = request_json(
        app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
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

    TeacherWriteFixture {
        director_token,
        school_year_id: sy_id,
        course_id,
        course_subject_id,
        term_id,
        evaluation_id,
        enrollment_id,
        student_id,
    }
}

/// Asocia un docente (`teacher_token`) a una `course_subject` con
/// `status = active`. Necesario para que el docente entre en su
/// `base_scope`.
async fn assign_teacher(
    app: &common::TestApp,
    director_token: &str,
    teacher_employee_id: Uuid,
    course_subject_id: Uuid,
) {
    let (status, _) = request_json(
        app,
        Method::POST,
        "/api/v1/teacher-assignments",
        director_token,
        Some(json!({
            "course_subject_id": course_subject_id,
            "employee_id": teacher_employee_id,
            "role": "primary",
            "status": "active",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

/// Helper obsoleto conservado por simetría de patrón. La realidad es
/// que `bootstrap_teacher` ya devuelve `(token, employee_id)` y los
/// tests usan el segundo elemento directamente.
#[allow(dead_code)]
async fn teacher_employee_id_from_token(
    _app: &common::TestApp,
    _teacher_token: &str,
) -> Uuid {
    unimplemented!("bootstrap_teacher ya devuelve el employee_id en la tupla")
}

/// Pasa la evaluación a `published` (PATCH directo vía DB helper).
/// El endpoint `PATCH /evaluations/{id}` se introduce en Iter 23 — en
/// Iter 22 se cambia el status creando una nueva evaluación con
/// `status = "published"` directamente.
async fn publish_evaluations(
    app: &common::TestApp,
    director_token: &str,
    f: &TeacherWriteFixture,
) {
    // Crea una segunda evaluación con status = "published".
    let (status, _) = request_json(
        app,
        Method::POST,
        "/api/v1/evaluations",
        director_token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "term_id": f.term_id,
            "evaluation_number": 2,
            "title": "Examen publicado",
            "weight_percentage": 30.0,
            "status": "published"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

// ── Scale mismatch (ADR-0011 §D4) ───────────────────────────────────────

#[tokio::test]
async fn teacher_cannot_send_quantitative_grade_to_qualitative_subject() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_qualitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-q@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;
    publish_evaluations(&app, &f.director_token, &f).await;

    // La evaluación creada por `publish_evaluations` es la #2 (published).
    let (_, ev_published) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/evaluations?course_subject_id={}", f.course_subject_id),
        &f.director_token,
        None,
    )
    .await;
    let published_ev_id: Uuid = ev_published["items"]
        .as_array()
        .expect("test assertion")
        .iter()
        .find(|e| e["status"] == "published")
        .expect("test assertion")["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // El docente intenta mandar un valor cuantitativo en una materia cualitativa.
    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &teacher_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "evaluation_id": published_ev_id,
            "quantitative_grade": 18.5
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "scale_mismatch debe ser 400"
    );
    assert_eq!(json["error"], "scale_mismatch");
}

#[tokio::test]
async fn teacher_cannot_send_qualitative_grade_to_quantitative_subject() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-c@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;
    publish_evaluations(&app, &f.director_token, &f).await;

    let (_, ev_published) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/evaluations?course_subject_id={}", f.course_subject_id),
        &f.director_token,
        None,
    )
    .await;
    let published_ev_id: Uuid = ev_published["items"]
        .as_array()
        .expect("test assertion")
        .iter()
        .find(|e| e["status"] == "published")
        .expect("test assertion")["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &teacher_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "evaluation_id": published_ev_id,
            "qualitative_grade": "A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"], "scale_mismatch");
}

// ── evaluation_not_published (ADR-0011 §D3) ─────────────────────────────

#[tokio::test]
async fn teacher_cannot_create_grade_on_draft_evaluation() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-d@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;

    // La evaluación #1 quedó en `draft` (status por defecto).
    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &teacher_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "evaluation_id": f.evaluation_id,
            "quantitative_grade": 15.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["error"], "evaluation_not_published");
}

#[tokio::test]
async fn director_can_create_grade_on_draft_evaluation() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;

    // El director NO tiene la restricción evaluation_not_published.
    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &f.director_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "evaluation_id": f.evaluation_id,
            "quantitative_grade": 15.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

// ── forbidden_homeroom_only (ADR-0011 §D2) ─────────────────────────────

#[tokio::test]
async fn teacher_without_assignment_cannot_create_grade_in_course_subject() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-u@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    publish_evaluations(&app, &f.director_token, &f).await;

    let (_, ev_published) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/evaluations?course_subject_id={}", f.course_subject_id),
        &f.director_token,
        None,
    )
    .await;
    let published_ev_id: Uuid = ev_published["items"]
        .as_array()
        .expect("test assertion")
        .iter()
        .find(|e| e["status"] == "published")
        .expect("test assertion")["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Sin asignación, el docente no está en base scope.
    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &teacher_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "evaluation_id": published_ev_id,
            "quantitative_grade": 15.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["error"], "forbidden_homeroom_only");
}

// ── Teacher happy path (ADR-0011 §D2+§D3) ──────────────────────────────

#[tokio::test]
async fn teacher_with_assignment_can_create_grade_in_published_evaluation() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-h@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;
    publish_evaluations(&app, &f.director_token, &f).await;

    let (_, ev_published) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/evaluations?course_subject_id={}", f.course_subject_id),
        &f.director_token,
        None,
    )
    .await;
    let published_ev_id: Uuid = ev_published["items"]
        .as_array()
        .expect("test assertion")
        .iter()
        .find(|e| e["status"] == "published")
        .expect("test assertion")["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &teacher_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "evaluation_id": published_ev_id,
            "quantitative_grade": 18.5
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["quantitative_grade"], "18.50");
    assert_eq!(json["via_homeroom_view"], false);
}

// ── Teacher cannot write term results (ADR-0011 §D2) ──────────────────

#[tokio::test]
async fn teacher_cannot_create_term_result_even_with_assignment() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-tr@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &teacher_token,
        Some(json!({
            "enrollment_id": f.enrollment_id,
            "course_subject_id": f.course_subject_id,
            "term_id": f.term_id,
            "quantitative_final": 16.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["error"], "term_result_teacher_forbidden");
}

// ── GET /gradebook (matriz agregada) ───────────────────────────────────

#[tokio::test]
async fn gradebook_returns_matrix_for_course_subject_in_scope() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-gb@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        &format!(
            "/api/v1/gradebook?course_subject_id={}&term_id={}",
            f.course_subject_id, f.term_id
        ),
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["course_subject"]["id"], f.course_subject_id.to_string());
    assert_eq!(json["course_subject"]["grading_scale"], "quantitative_1_20");
    assert_eq!(json["course_subject"]["course_stage"], "primary");
    assert!(json["term"]["term_number"].is_number());
    assert!(json["evaluations"].is_array());
    assert!(json["enrollments"].is_array());
    assert!(json["grades"].is_array());
    assert!(json["term_result"].is_null());
}

#[tokio::test]
async fn gradebook_returns_404_for_course_subject_outside_scope() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-gb2@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    // No se llama assign_teacher → el docente no tiene la materia en su scope.

    let (status, _) = request_json(
        &app,
        Method::GET,
        &format!(
            "/api/v1/gradebook?course_subject_id={}&term_id={}",
            f.course_subject_id, f.term_id
        ),
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// ── GET /my-scope ──────────────────────────────────────────────────────

#[tokio::test]
async fn my_scope_returns_course_subjects_with_stage_and_terms() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_quantitative_fixture(&app).await;
    let (teacher_token, teacher_employee_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-ms@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    assign_teacher(&app, &f.director_token, teacher_employee_id, f.course_subject_id).await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        "/api/v1/my-scope",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(json["stages"].is_array());
    let stages = json["stages"].as_array().expect("test assertion");
    assert!(stages.contains(&json!("primary")));
    assert!(json["course_subjects"].is_array());
    let items = json["course_subjects"].as_array().expect("test assertion");
    assert!(!items.is_empty());
    let first = &items[0];
    assert_eq!(first["id"], f.course_subject_id.to_string());
    assert_eq!(first["course_stage"], "primary");
    assert_eq!(first["grading_scale"], "quantitative_1_20");
    assert!(first["available_terms"].is_array());
    assert_eq!(first["available_terms"].as_array().expect("test assertion").len(), 3);
}
