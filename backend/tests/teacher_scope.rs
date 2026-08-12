//! Tests del filtro de alcance D4 + D5 + D5-bis de
//! [ADR-0009](https://docs/decisions/0009-teacher-scope-model.md) y
//! [ADR-0010](https://docs/decisions/0010-teacher-scope-revision.md)
//! sobre los módulos de `grading`.
//!
//! Cubre los casos a, b, c, e y h de la lista "Pendiente a futuro" de
//! ADR-0010. Los casos f (ex-guía) y g (cambio de curso del estudiante,
//! el guía cambia) requieren el endpoint PATCH de `courses` para
//! reasignar `homeroom_teacher_id` y se cubren en `tests/teacher_scope_courses.rs`.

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

#[allow(dead_code)]
struct CourseFixture {
    director_token: String,
    school_year_id: Uuid,
    course_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    evaluation_id: Uuid,
    enrollment_id: Uuid,
    grade_id: Uuid,
    term_result_id: Uuid,
}

/// Crea un año + nivel + curso + materia + estudiante + matrícula +
/// evaluación + nota + resultado de lapso. Todo con el director.
async fn make_course_fixture(app: &common::TestApp) -> CourseFixture {
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _term2_id, _term3_id]) =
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
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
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
        Some(json!({"subject_id": subject_id})),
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

    let (_, grade) = request_json(
        app,
        Method::POST,
        "/api/v1/grades",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": course_subject_id,
            "evaluation_id": evaluation_id,
            "quantitative_grade": 15.5
        })),
    )
    .await;
    let grade_id: Uuid = grade["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, term_result) = request_json(
        app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": course_subject_id,
            "term_id": term_id,
            "quantitative_final": 16.0
        })),
    )
    .await;
    let term_result_id: Uuid = term_result["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    CourseFixture {
        director_token,
        school_year_id: sy_id,
        course_id,
        course_subject_id,
        term_id,
        evaluation_id,
        enrollment_id,
        grade_id,
        term_result_id,
    }
}

// ── Caso (a): Teacher sin teacher_assignments → listas vacías ─────────

#[tokio::test]
async fn teacher_with_no_assignments_sees_empty_evaluations_list() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-a@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/evaluations",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "teacher sin asignaciones debe ver lista de evaluaciones vacía"
    );
}

#[tokio::test]
async fn teacher_with_no_assignments_sees_empty_grades_list() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-a@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, body) = request_json(&app, Method::GET, "/api/v1/grades", &teacher_token, None).await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "teacher sin asignaciones debe ver lista de notas vacía"
    );
}

#[tokio::test]
async fn teacher_with_no_assignments_sees_empty_term_results_list() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-a@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "teacher sin asignaciones debe ver lista de consolidados vacía"
    );
}

// ── Caso (b): Teacher con teacher_assignments → solo sus course_subjects

#[tokio::test]
async fn teacher_with_assignment_sees_only_own_course_subject_evaluations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-b@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    // Crea teacher_assignments para el docente.
    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.director_token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/evaluations",
        &teacher_token,
        None,
    )
    .await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        1,
        "teacher con asignación debe ver 1 evaluación"
    );
    assert_eq!(
        items[0]["course_subject_id"]
            .as_str()
            .expect("test assertion"),
        f.course_subject_id.to_string()
    );
}

#[tokio::test]
async fn teacher_with_assignment_sees_only_own_course_subject_grades() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-b@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.director_token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, body) = request_json(&app, Method::GET, "/api/v1/grades", &teacher_token, None).await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1, "teacher con asignación debe ver 1 nota");
    assert_eq!(
        items[0]["course_subject_id"]
            .as_str()
            .expect("test assertion"),
        f.course_subject_id.to_string()
    );
}

#[tokio::test]
async fn teacher_with_assignment_sees_only_own_course_subject_term_results() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-b@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.director_token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        1,
        "teacher con asignación debe ver 1 consolidado"
    );
}

// ── Caso (c): Director no ve restringido ningún endpoint ──────────────

#[tokio::test]
async fn director_sees_all_evaluations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/evaluations",
        &f.director_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "director debe ver la evaluación completa"
    );
}

#[tokio::test]
async fn director_sees_all_grades() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;

    let (_, body) =
        request_json(&app, Method::GET, "/api/v1/grades", &f.director_token, None).await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "director debe ver la nota completa"
    );
}

#[tokio::test]
async fn director_sees_all_term_results() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &f.director_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "director debe ver el consolidado completo"
    );
}

// ── Caso (e): Teacher como docente-guía → homeroom-view ────────────────

/// Crea un curso con dos `course_subject` y el docente como
/// `homeroom_teacher_id`. El docente tiene `teacher_assignments`
/// solo sobre `cs1`. Debe ver notas de `cs1` (base) y de `cs2`
/// (homeroom-view).
#[tokio::test]
async fn teacher_as_homeroom_guide_sees_homeroom_view_grades() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-e@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    // Curso con el docente como homeroom-teacher.
    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Dos materias en el curso.
    let (_, subject1) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M1 {}", Uuid::new_v4())})),
    )
    .await;
    let subject1_id: Uuid = subject1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, subject2) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M2 {}", Uuid::new_v4())})),
    )
    .await;
    let subject2_id: Uuid = subject2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs1) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject1_id})),
    )
    .await;
    let cs1_id: Uuid = cs1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs2) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject2_id})),
    )
    .await;
    let cs2_id: Uuid = cs2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Estudiante + matrícula.
    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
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
    let (_, enr) = request_json(
        &app,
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

    // Evaluación + nota en cs1 (el docente SÍ tiene asignación aquí).
    let (_, ev1) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "Examen cs1",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let ev1_id: Uuid = ev1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, _grade1) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs1_id,
            "evaluation_id": ev1_id,
            "quantitative_grade": 15.0
        })),
    )
    .await;

    // Evaluación + nota en cs2 (el docente NO tiene asignación aquí).
    let (_, ev2) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
        Some(json!({
            "course_subject_id": cs2_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "Examen cs2",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let ev2_id: Uuid = ev2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, _grade2) = request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs2_id,
            "evaluation_id": ev2_id,
            "quantitative_grade": 18.0
        })),
    )
    .await;

    // teacher_assignments solo sobre cs1 (base).
    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    // El docente ve ambas notas: cs1 por base, cs2 por homeroom-view.
    let (_, body) = request_json(&app, Method::GET, "/api/v1/grades", &teacher_token, None).await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        2,
        "docente-guía debe ver la nota de cs1 (base) y la de cs2 (homeroom-view)"
    );
    let cs_set: std::collections::HashSet<String> = items
        .iter()
        .map(|i| {
            i["course_subject_id"]
                .as_str()
                .expect("test assertion")
                .to_string()
        })
        .collect();
    assert!(cs_set.contains(&cs1_id.to_string()));
    assert!(cs_set.contains(&cs2_id.to_string()));
}

#[tokio::test]
async fn teacher_as_homeroom_guide_sees_homeroom_view_term_results() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-e2@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let course_subject_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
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
    let (_, enr) = request_json(
        &app,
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

    // term_result en cs (NO hay teacher_assignments, solo homeroom-view).
    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": course_subject_id,
            "term_id": term_id,
            "quantitative_final": 16.0
        })),
    )
    .await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        1,
        "docente-guía sin asignación debe ver el term_result por homeroom-view"
    );
}

#[tokio::test]
async fn teacher_as_homeroom_guide_does_not_see_evaluations_outside_scope() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-e3@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    // Curso con el docente como homeroom-teacher.
    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let course_subject_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Evaluación en cs (no hay teacher_assignments; solo homeroom-view).
    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
        Some(json!({
            "course_subject_id": course_subject_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "Examen",
            "weight_percentage": 30.0
        })),
    )
    .await;

    // El docente NO debe ver la evaluación (ADR-0009 D4: las
    // evaluaciones quedan fuera del homeroom-view, son planificación
    // del docente de la materia).
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/evaluations",
        &teacher_token,
        None,
    )
    .await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        0,
        "evaluaciones NO se exponen por homeroom-view (D4 de ADR-0009)"
    );
}

// ── Caso (h): Teacher intenta escritura → 403 por la matriz RBAC ──────

#[tokio::test]
async fn teacher_attempting_to_create_grade_gets_403_from_matrix() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-h@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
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
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "teacher no tiene GradeManage, así que la matriz RBAC bloquea la escritura"
    );
}

#[tokio::test]
async fn teacher_attempting_to_supersede_grade_gets_403_from_matrix() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-h@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/grades/{}", f.grade_id),
        &teacher_token,
        Some(json!({
            "reason": "corrección",
            "quantitative_grade": 15.0
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "teacher no tiene GradeManage, así que la matriz RBAC bloquea la escritura"
    );
}

#[tokio::test]
async fn teacher_attempting_to_void_grade_gets_403_from_matrix() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-h@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/grades/{}", f.grade_id),
        &teacher_token,
        Some(json!({"reason": "anular"})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "teacher no tiene GradeManage, así que la matriz RBAC bloquea la escritura"
    );
}

#[tokio::test]
async fn teacher_attempting_to_create_evaluation_gets_403_from_matrix() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-h@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &teacher_token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "term_id": f.term_id,
            "evaluation_number": 2,
            "title": "Otro examen",
            "weight_percentage": 30.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn teacher_attempting_to_create_term_result_gets_403_from_matrix() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-h@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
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
}

// ── Scheduling: casos a, b, c aplicados a schedule_slots ──────────────

#[tokio::test]
async fn teacher_with_no_assignments_sees_empty_schedule_slots_list() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &f.director_token,
        "teacher-s-a@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/schedule-slots",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "teacher sin asignaciones debe ver lista de schedule_slots vacía"
    );
}

#[tokio::test]
async fn teacher_with_assignment_only_sees_own_course_subject_schedule_slots() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-s-b@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;
    let (_, course) = request_json(
        &app,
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
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (cls_status, classroom) = request_json(
        &app,
        Method::POST,
        "/api/v1/classrooms",
        &director_token,
        Some(json!({"code": common::short_code("CR"), "name": "Aula A", "capacity": 30})),
    )
    .await;
    assert_eq!(
        cls_status,
        StatusCode::CREATED,
        "create classroom failed: {classroom}"
    );
    let classroom_id: Uuid = classroom["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs1) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let cs1_id: Uuid = cs1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Crear teacher_assignment sobre cs1 con nuestro docente.
    let (_, ta1) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    let ta1_id: Uuid = ta1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // schedule_slot en cs1.
    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "term_id": term_id,
            "course_id": course_id,
            "course_subject_id": cs1_id,
            "teacher_assignment_id": ta1_id,
            "classroom_id": classroom_id,
            "day_of_week": 1,
            "starts_at": "08:00:00",
            "ends_at": "09:00:00"
        })),
    )
    .await;

    // Director ve los schedule_slots.
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/schedule-slots",
        &director_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "director debe ver el schedule_slot"
    );

    // Teacher ve el schedule_slot (su única assignment).
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/schedule-slots",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "teacher con assignment sobre cs1 debe ver el schedule_slot"
    );
}

#[tokio::test]
async fn teacher_as_homeroom_guide_does_not_see_schedule_slots_outside_scope() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-s-e@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    // Curso con el docente como homeroom.
    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, subject) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (cls_status, classroom) = request_json(
        &app,
        Method::POST,
        "/api/v1/classrooms",
        &director_token,
        Some(json!({"code": common::short_code("CR"), "name": "Aula A", "capacity": 30})),
    )
    .await;
    assert_eq!(
        cls_status,
        StatusCode::CREATED,
        "create classroom failed: {classroom}"
    );
    let classroom_id: Uuid = classroom["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let cs_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // teacher_assignment con OTRO docente (no el guide).
    let (_, other_teacher) = request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &director_token,
        Some(json!({
            "person": {"first_names": "Otro", "last_names": "Docente"},
            "employee_code": common::short_code("EMP"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let other_employee_id: Uuid = other_teacher["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, ta) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs_id,
            "employee_id": other_employee_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    let ta_id: Uuid = ta["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // schedule_slot en cs (el docente guía NO tiene assignment aquí).
    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "term_id": term_id,
            "course_id": course_id,
            "course_subject_id": cs_id,
            "teacher_assignment_id": ta_id,
            "classroom_id": classroom_id,
            "day_of_week": 1,
            "starts_at": "08:00:00",
            "ends_at": "09:00:00"
        })),
    )
    .await;

    // Guía NO debe ver el schedule_slot (ADR-0010 D5-bis excluye schedule_slots).
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/schedule-slots",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "docente-guía sin assignment NO debe ver schedule_slots por homeroom-view (ADR-0010 D5-bis)"
    );
}

// ── Caso (f): ex-guía pierde el homeroom-view tras desvincularse ──────

#[tokio::test]
async fn ex_guide_loses_homeroom_view_after_unassignment() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-f@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, subject) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let cs_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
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
    let (_, enr) = request_json(
        &app,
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

    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs_id,
            "term_id": term_id,
            "quantitative_final": 16.0
        })),
    )
    .await;

    // Como guía, el docente ve el term_result.
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "docente-guía debe ver el term_result por homeroom-view"
    );

    // Desvincular al docente como guía vía PATCH.
    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{course_id}"),
        &director_token,
        Some(json!({ "homeroom_teacher_id": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "PATCH course failed");

    // El docente ya no es guía: no ve nada.
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "ex-guía debe perder el homeroom-view tras desvincularse (ADR-0010 D5-bis.2)"
    );
}

// ── Caso (g): cambio de curso del estudiante transfiere la visibilidad ──

#[tokio::test]
async fn course_change_transfers_student_visibility_to_new_guide() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_a_token, teacher_a_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-g-a@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (_, teacher_b_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-g-b@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    // Curso A con teacher_a como homeroom.
    let (_, course_a) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_a_id
        })),
    )
    .await;
    let course_a_id: Uuid = course_a["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Curso B con teacher_b como homeroom.
    let (_, course_b) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": common::create_academic_level(&app, &director_token).await,
            "section": "B",
            "homeroom_teacher_id": teacher_b_id
        })),
    )
    .await;
    let course_b_id: Uuid = course_b["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Materia en curso A.
    let (_, subject) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs_a) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_a_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let cs_a_id: Uuid = cs_a["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Estudiante matriculado en A.
    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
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
    let (_, enr) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &director_token,
        Some(json!({
            "student_id": student_id,
            "school_year_id": sy_id,
            "course_id": course_a_id
        })),
    )
    .await;
    let enrollment_id: Uuid = enr["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs_a_id,
            "term_id": term_id,
            "quantitative_final": 16.0
        })),
    )
    .await;

    // teacher_a ve el term_result (su guía).
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_a_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        1,
        "teacher_a como guía de A debe ver el term_result"
    );

    // Cambiar al estudiante de A a B.
    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/enrollments/{enrollment_id}"),
        &director_token,
        Some(json!({"status": "transferred"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "PATCH enrollment failed");

    // Crear nueva matrícula en B.
    let (_, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/enrollments",
        &director_token,
        Some(json!({
            "student_id": student_id,
            "school_year_id": sy_id,
            "course_id": course_b_id
        })),
    )
    .await;

    // teacher_a ya no es guía del estudiante: no ve el term_result.
    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_a_token,
        None,
    )
    .await;
    assert_eq!(
        body["items"].as_array().expect("test assertion").len(),
        0,
        "teacher_a debe perder la visibilidad al cambiar el estudiante de curso"
    );
}

// ── PATCH /courses/{id}: casos del nuevo endpoint ─────────────────────

#[tokio::test]
async fn patch_course_should_set_homeroom_teacher_id() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (_, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-patch@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, _lapsos) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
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

    assert!(course["homeroom_teacher_id"].is_null());

    let (status, body) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{course_id}"),
        &director_token,
        Some(json!({ "homeroom_teacher_id": teacher_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["homeroom_teacher_id"]
            .as_str()
            .expect("test assertion"),
        teacher_id.to_string()
    );
}

#[tokio::test]
async fn patch_course_should_clear_homeroom_teacher_id_with_null() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (_, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-patch2@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, _lapsos) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    assert_eq!(
        course["homeroom_teacher_id"]
            .as_str()
            .expect("test assertion"),
        teacher_id.to_string()
    );

    let (status, body) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{course_id}"),
        &director_token,
        Some(json!({ "homeroom_teacher_id": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["homeroom_teacher_id"].is_null());
}

#[tokio::test]
async fn patch_course_should_return_404_when_course_missing() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{}", Uuid::new_v4()),
        &director_token,
        Some(json!({ "section": "Z" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn patch_course_should_400_when_max_capacity_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (sy_id, _lapsos) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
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

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{course_id}"),
        &director_token,
        Some(json!({ "max_capacity": 0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn patch_course_should_400_when_homeroom_teacher_id_not_an_employee() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (sy_id, _lapsos) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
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

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/courses/{course_id}"),
        &director_token,
        Some(json!({ "homeroom_teacher_id": Uuid::new_v4() })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// ── via_homeroom_view (ADR-0010 D5-bis.3) ────────────────────────────────
//
// El flag `via_homeroom_view` en GradeResponse y TermResultResponse se
// computa así:
//   - `false` para superusuarios / administrativos (no hay TeacherScope).
//   - `false` cuando el `course_subject_id` está en `base_course_subject_ids`
//     (el docente imparte esa materia — la ve por su asignación directa).
//   - `true` cuando el `course_subject_id` está solo en
//     `homeroom_only_course_subject_ids` (el docente no imparte la materia
//     pero es guía del curso del estudiante).
//
// Las siguientes specs verifican este contrato sobre los endpoints GET.
// El helper ya existente `teacher_as_homeroom_guide_sees_homeroom_view_grades`
// (líneas 500-728) crea un curso con dos `course_subjects` y el docente
// asignado a uno solo: reusamos ese patrón pero inspeccionando el flag.

#[tokio::test]
async fn grade_in_base_scope_has_via_homeroom_view_false() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-base@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject1) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M1 {}", Uuid::new_v4())})),
    )
    .await;
    let subject1_id: Uuid = subject1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs1) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject1_id})),
    )
    .await;
    let cs1_id: Uuid = cs1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // El docente imparte cs1 (entra en base scope).
    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "B"},
            "student_code": format!("STU-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, enr) = request_json(
        &app,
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
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "E1",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let evaluation_id: Uuid = ev["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs1_id,
            "evaluation_id": evaluation_id,
            "quantitative_grade": 18.0
        })),
    )
    .await;

    let (_, body) = request_json(&app, Method::GET, "/api/v1/grades", &teacher_token, None).await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        1,
        "docente con asignación en base scope debe ver 1 nota"
    );
    assert!(
        !items[0]["via_homeroom_view"]
            .as_bool()
            .expect("test assertion"),
        "la nota de un course_subject que el docente imparte NO es homeroom-view"
    );
}

#[tokio::test]
async fn grade_in_homeroom_only_scope_has_via_homeroom_view_true() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-hr@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // cs1 la imparte el docente; cs2 NO — solo visible por homeroom-view.
    let (_, subject1) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M1 {}", Uuid::new_v4())})),
    )
    .await;
    let subject1_id: Uuid = subject1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, subject2) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M2 {}", Uuid::new_v4())})),
    )
    .await;
    let subject2_id: Uuid = subject2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs1) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject1_id})),
    )
    .await;
    let cs1_id: Uuid = cs1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs2) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject2_id})),
    )
    .await;
    let cs2_id: Uuid = cs2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "H"},
            "student_code": format!("STU-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, enr) = request_json(
        &app,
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

    // Nota en cs1 (base scope) y nota en cs2 (homeroom-view).
    let (_, ev1) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "E1",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let ev1_id: Uuid = ev1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, ev2) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &director_token,
        Some(json!({
            "course_subject_id": cs2_id,
            "term_id": term_id,
            "evaluation_number": 1,
            "title": "E2",
            "weight_percentage": 30.0
        })),
    )
    .await;
    let ev2_id: Uuid = ev2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs1_id,
            "evaluation_id": ev1_id,
            "quantitative_grade": 18.0
        })),
    )
    .await;
    request_json(
        &app,
        Method::POST,
        "/api/v1/grades",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs2_id,
            "evaluation_id": ev2_id,
            "quantitative_grade": 12.0
        })),
    )
    .await;

    let (_, body) = request_json(&app, Method::GET, "/api/v1/grades", &teacher_token, None).await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        2,
        "docente guía debe ver 2 notas (base + homeroom-view)"
    );

    // Indexamos por course_subject_id porque el orden por graded_at DESC
    // no garantiza una posición estable al insertar en milisegundos próximos.
    let mut by_cs: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    for item in items {
        let cs_id = item["course_subject_id"]
            .as_str()
            .expect("test assertion")
            .to_string();
        let via = item["via_homeroom_view"].as_bool().expect("test assertion");
        by_cs.insert(cs_id, via);
    }
    assert_eq!(
        by_cs.get(&cs1_id.to_string()).copied(),
        Some(false),
        "nota de materia impartida → via_homeroom_view=false"
    );
    assert_eq!(
        by_cs.get(&cs2_id.to_string()).copied(),
        Some(true),
        "nota de materia que NO imparte → via_homeroom_view=true"
    );
}

#[tokio::test]
async fn director_seeing_a_grade_has_via_homeroom_view_false() {
    // Para roles distintos de Teacher, el TeacherScope es `empty()`
    // (employee_id=None) y `via_homeroom_view` siempre es `false`.
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_course_fixture(&app).await;

    let (_, body) =
        request_json(&app, Method::GET, "/api/v1/grades", &f.director_token, None).await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert!(
        !items[0]["via_homeroom_view"]
            .as_bool()
            .expect("test assertion"),
        "director (no es Teacher) → via_homeroom_view siempre false"
    );
}

#[tokio::test]
async fn term_result_in_base_scope_has_via_homeroom_view_false() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-tr-base@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject1) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M1 {}", Uuid::new_v4())})),
    )
    .await;
    let subject1_id: Uuid = subject1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs1) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject1_id})),
    )
    .await;
    let cs1_id: Uuid = cs1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "TR"},
            "student_code": format!("STU-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, enr) = request_json(
        &app,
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

    request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs1_id,
            "term_id": term_id,
            "quantitative_final": 17.0
        })),
    )
    .await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        1,
        "docente con asignación en base scope debe ver 1 resultado"
    );
    assert!(
        !items[0]["via_homeroom_view"]
            .as_bool()
            .expect("test assertion"),
        "el resultado de un course_subject que el docente imparte NO es homeroom-view"
    );
}

#[tokio::test]
async fn term_result_in_homeroom_only_scope_has_via_homeroom_view_true() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (teacher_token, teacher_id) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher-tr-hr@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (sy_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(&app, &director_token, 2026).await;
    let al_id = common::create_academic_level(&app, &director_token).await;

    let (_, course) = request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &director_token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A",
            "homeroom_teacher_id": teacher_id
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject1) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M1 {}", Uuid::new_v4())})),
    )
    .await;
    let subject1_id: Uuid = subject1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, subject2) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &director_token,
        Some(json!({"name": format!("M2 {}", Uuid::new_v4())})),
    )
    .await;
    let subject2_id: Uuid = subject2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs1) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject1_id})),
    )
    .await;
    let cs1_id: Uuid = cs1["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs2) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &director_token,
        Some(json!({"subject_id": subject2_id})),
    )
    .await;
    let cs2_id: Uuid = cs2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (ta_status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &director_token,
        Some(json!({
            "course_subject_id": cs1_id,
            "employee_id": teacher_id,
            "role": "primary",
            "workload_percentage": 100.0
        })),
    )
    .await;
    assert_eq!(ta_status, StatusCode::CREATED);

    let (_, student) = request_json(
        &app,
        Method::POST,
        "/api/v1/students",
        &director_token,
        Some(json!({
            "person": {"first_names": "S", "last_names": "TR2"},
            "student_code": format!("STU-{}", Uuid::new_v4())
        })),
    )
    .await;
    let student_id: Uuid = student["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, enr) = request_json(
        &app,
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

    // Resultado de lapso en cs1 (base) y en cs2 (homeroom-view).
    request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs1_id,
            "term_id": term_id,
            "quantitative_final": 17.0
        })),
    )
    .await;
    request_json(
        &app,
        Method::POST,
        "/api/v1/term-results",
        &director_token,
        Some(json!({
            "enrollment_id": enrollment_id,
            "course_subject_id": cs2_id,
            "term_id": term_id,
            "quantitative_final": 13.0
        })),
    )
    .await;

    let (_, body) = request_json(
        &app,
        Method::GET,
        "/api/v1/term-results",
        &teacher_token,
        None,
    )
    .await;
    let items = body["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        2,
        "docente guía debe ver 2 resultados (base + homeroom-view)"
    );

    let mut by_cs: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    for item in items {
        let cs_id = item["course_subject_id"]
            .as_str()
            .expect("test assertion")
            .to_string();
        let via = item["via_homeroom_view"].as_bool().expect("test assertion");
        by_cs.insert(cs_id, via);
    }
    assert_eq!(
        by_cs.get(&cs1_id.to_string()).copied(),
        Some(false),
        "resultado de materia impartida → via_homeroom_view=false"
    );
    assert_eq!(
        by_cs.get(&cs2_id.to_string()).copied(),
        Some(true),
        "resultado de materia que NO imparte → via_homeroom_view=true"
    );
}
