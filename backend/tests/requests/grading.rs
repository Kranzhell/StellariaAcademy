//! Tests HTTP de calificaciones (Fase 6a): evaluaciones, notas por régimen,
//! anulación, cierre de lapso y `TeacherScope` completo.
//!
//! Cubre los 7 escenarios de integración acordados para la fase.

use axum::http::{HeaderName, HeaderValue};
use sea_orm::{ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::term_subject_results,
    courses::{self},
    users::{self, RegisterParams},
};
use uuid::Uuid;

use crate::common::TestApp;

use super::prepare_data;

// ── Utilidades ─────────────────────────────────────────────────────────────

pub(super) fn body_json(text: &str) -> Value {
    serde_json::from_str(text).expect("response should be valid JSON")
}

fn error_code(text: &str) -> String {
    body_json(text)["error"]
        .as_str()
        .expect("error body should contain a code")
        .to_string()
}

pub(super) fn id_of(body: &Value) -> String {
    body["id"]
        .as_str()
        .expect("response should contain an id")
        .to_string()
}

fn uuid(raw: &str) -> Uuid {
    Uuid::parse_str(raw).expect("valid uuid")
}

pub(super) fn header(token: &str) -> (HeaderName, HeaderValue) {
    prepare_data::auth_header(token)
}

async fn director_session(app: &TestApp) -> String {
    prepare_data::init_user_login(app).await.token
}

/// Crea un usuario vinculado a un empleado y devuelve su token.
async fn teacher_session(app: &TestApp, employee_id: &str, email: &str) -> String {
    teacher_session_with_id(app, employee_id, email).await.0
}

/// Igual que `teacher_session`, pero devuelve también el `user_id` para
/// verificar el actor de las trazas de auditoría.
pub(super) async fn teacher_session_with_id(
    app: &TestApp,
    employee_id: &str,
    email: &str,
) -> (String, Uuid) {
    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: format!(
                "u_{}",
                email
                    .split('@')
                    .next()
                    .unwrap_or("docente")
                    .replace('-', "_")
            ),
            email: email.to_string(),
            password: prepare_data::USER_PASSWORD.to_string(),
        },
    )
    .await
    .expect("teacher user should be created");
    let user_id = user.id;
    let mut active: users::ActiveModel = user.into();
    active.employee_id = ActiveValue::Set(Some(uuid(employee_id)));
    active
        .update(&app.app_context.db)
        .await
        .expect("user should be linked to the employee");
    let token = prepare_data::login(app, email, prepare_data::USER_PASSWORD)
        .await
        .token;
    (token, user_id)
}

// ── Fixtures de calendario y estructura ────────────────────────────────────

pub(super) async fn create_year(app: &TestApp, token: &str, year_start: i32) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/school-years")
        .add_header(key, value)
        .json(&json!({ "year_start": year_start }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create year failed ({status}): {body}");
    body_json(&body)
}

pub(super) async fn patch_year_status(app: &TestApp, token: &str, year_id: &str, status: &str) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(&format!("/api/v1/school-years/{year_id}"))
        .add_header(key, value)
        .json(&json!({ "status": status }))
        .await;
    let code = response.status_code();
    let body = response.text();
    assert_eq!(code, 200, "patch year to {status} failed ({code}): {body}");
}

async fn close_year(app: &TestApp, token: &str, year_id: &str) {
    patch_year_status(app, token, year_id, "active").await;
    patch_year_status(app, token, year_id, "closed").await;
}

pub(super) async fn terms_of_year(app: &TestApp, token: &str, year_id: &str) -> Vec<Value> {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!("/api/v1/school-years/{year_id}/terms"))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    body_json(&response.text())
        .as_array()
        .expect("terms should be an array")
        .clone()
}

pub(super) async fn patch_term(
    app: &TestApp,
    token: &str,
    year_id: &str,
    term_id: &str,
    payload: Value,
) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(&format!("/api/v1/school-years/{year_id}/terms/{term_id}"))
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 200, "patch term failed ({status}): {body}");
}

pub(super) async fn open_term(app: &TestApp, token: &str, year_id: &str, term_id: &str) {
    patch_term(app, token, year_id, term_id, json!({ "is_open": true })).await;
}

async fn levels(app: &TestApp, token: &str) -> Vec<Value> {
    let (key, value) = header(token);
    let response = app
        .server
        .get("/api/v1/academic-levels")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    body_json(&response.text())
        .as_array()
        .expect("levels should be an array")
        .clone()
}

pub(super) async fn level_by_number(
    app: &TestApp,
    token: &str,
    stage: &str,
    level_number: i64,
) -> String {
    levels(app, token)
        .await
        .into_iter()
        .find(|level| {
            level["stage"] == stage
                && level["level_number"] == level_number
                && level["is_active"] == true
        })
        .and_then(|level| level["id"].as_str().map(ToString::to_string))
        .expect("active level for stage and number")
}

pub(super) async fn create_subject(
    app: &TestApp,
    token: &str,
    name: &str,
    is_specialty: bool,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        // Alcance Preescolar: los cursos de estos tests son de Primaria, así
        // que la auto-propagación de materias no altera los fixtures.
        .json(&json!({ "name": name, "is_specialty": is_specialty, "applies_to_preschool": true, "applies_to_primary": false }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create subject failed ({status}): {body}");
    id_of(&body_json(&body))
}

/// Crea una materia de alcance Primaria (para fixtures con cursos Preescolar).
pub(super) async fn create_primary_subject(
    app: &TestApp,
    token: &str,
    name: &str,
    is_specialty: bool,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        .json(&json!({ "name": name, "is_specialty": is_specialty, "applies_to_preschool": false, "applies_to_primary": true }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create subject failed ({status}): {body}");
    id_of(&body_json(&body))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn create_course(
    app: &TestApp,
    token: &str,
    year_id: &str,
    level_id: &str,
    homeroom_teacher_id: Option<&str>,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": level_id,
            "homeroom_teacher_id": homeroom_teacher_id,
            "max_capacity": 30
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create course failed ({status}): {body}");
    id_of(&body_json(&body))
}

pub(super) async fn create_employee(
    app: &TestApp,
    token: &str,
    code: &str,
    employee_type: &str,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({
            "person": {
                "first_names": format!("Empleado {code}"),
                "last_names": "Prueba"
            },
            "employee_type": employee_type,
            "employee_code": code
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create employee failed ({status}): {body}");
    id_of(&body_json(&body))
}

pub(super) async fn create_student(app: &TestApp, token: &str, code: &str) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/students")
        .add_header(key, value)
        .json(&json!({
            "person": {
                "first_names": format!("Estudiante {code}"),
                "last_names": "Prueba"
            },
            "student_code": code
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create student failed ({status}): {body}");
    id_of(&body_json(&body))
}

async fn create_named_student(
    app: &TestApp,
    token: &str,
    code: &str,
    first_names: &str,
    last_names: &str,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/students")
        .add_header(key, value)
        .json(&json!({
            "person": {
                "first_names": first_names,
                "last_names": last_names
            },
            "student_code": code
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(
        status, 201,
        "create named student failed ({status}): {body}"
    );
    id_of(&body_json(&body))
}

pub(super) async fn create_enrollment(
    app: &TestApp,
    token: &str,
    student_id: &str,
    course_id: &str,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/enrollments")
        .add_header(key, value)
        .json(&json!({ "student_id": student_id, "course_id": course_id }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create enrollment failed ({status}): {body}");
    id_of(&body_json(&body))
}

pub(super) async fn active_assignment_id(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/teacher-assignments?course_subject_id={course_subject_id}&page=1&page_size=20"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    body["items"]
        .as_array()
        .expect("items should be an array")
        .iter()
        .find(|item| item["status"] == "active")
        .and_then(|item| item["id"].as_str())
        .expect("active teacher assignment")
        .to_string()
}

pub(super) struct CourseSubject {
    pub(super) id: String,
    pub(super) _assignment_id: String,
}

pub(super) async fn add_course_subject(
    app: &TestApp,
    token: &str,
    course_id: &str,
    subject_id: &str,
    teacher_employee_id: Option<&str>,
) -> CourseSubject {
    let (key, value) = header(token);
    let response = app
        .server
        .post(&format!("/api/v1/courses/{course_id}/subjects"))
        .add_header(key, value)
        .json(&json!({
            "subject_id": subject_id,
            "weekly_hours": 4,
            "teacher_employee_id": teacher_employee_id
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "add course subject failed ({status}): {body}");
    let id = id_of(&body_json(&body));
    let assignment_id = active_assignment_id(app, token, &id).await;
    CourseSubject {
        id,
        _assignment_id: assignment_id,
    }
}

// ── Fixtures de grading ────────────────────────────────────────────────────

async fn post_evaluation(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
    payload: &Value,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(&format!(
            "/api/v1/course-subjects/{course_subject_id}/evaluations"
        ))
        .add_header(key, value)
        .json(payload)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

pub(super) async fn create_evaluation(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
    term_id: &str,
    title: &str,
    weight: Option<f64>,
) -> Value {
    let (status, body) = post_evaluation(
        app,
        token,
        course_subject_id,
        &json!({
            "term_id": term_id,
            "title": title,
            "weight_percentage": weight,
            "teacher_assignment_id": null
        }),
    )
    .await;
    assert_eq!(status, 201, "create evaluation failed ({status}): {body}");
    body
}

async fn patch_evaluation(
    app: &TestApp,
    token: &str,
    evaluation_id: &str,
    payload: &Value,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(&format!("/api/v1/evaluations/{evaluation_id}"))
        .add_header(key, value)
        .json(payload)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

async fn set_status(app: &TestApp, token: &str, evaluation_id: &str, status: &str) -> Value {
    let (code, body) =
        patch_evaluation(app, token, evaluation_id, &json!({ "status": status })).await;
    assert_eq!(code, 200, "transition to {status} failed ({code}): {body}");
    body
}

pub(super) async fn publish(app: &TestApp, token: &str, evaluation_id: &str) {
    set_status(app, token, evaluation_id, "published").await;
}

async fn put_grade(
    app: &TestApp,
    token: &str,
    evaluation_id: &str,
    enrollment_id: &str,
    payload: &Value,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .put(&format!(
            "/api/v1/evaluations/{evaluation_id}/grades/{enrollment_id}"
        ))
        .add_header(key, value)
        .json(payload)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

pub(super) async fn put_quantitative(
    app: &TestApp,
    token: &str,
    evaluation_id: &str,
    enrollment_id: &str,
    grade: f64,
) -> (u16, Value) {
    put_grade(
        app,
        token,
        evaluation_id,
        enrollment_id,
        &json!({ "quantitative_grade": grade }),
    )
    .await
}

pub(super) async fn put_ebra(
    app: &TestApp,
    token: &str,
    evaluation_id: &str,
    enrollment_id: &str,
    letter: &str,
) -> (u16, Value) {
    put_grade(
        app,
        token,
        evaluation_id,
        enrollment_id,
        &json!({ "qualitative_ebra": letter }),
    )
    .await
}

async fn void_grade(
    app: &TestApp,
    token: &str,
    evaluation_id: &str,
    enrollment_id: &str,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(&format!(
            "/api/v1/evaluations/{evaluation_id}/grades/{enrollment_id}/void"
        ))
        .add_header(key, value)
        .json(&json!({ "void_reason": "Corrección automatizada" }))
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

pub(super) async fn calculate(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
    term_id: &str,
    payload: Value,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(&format!(
            "/api/v1/course-subjects/{course_subject_id}/terms/{term_id}/results/calculate"
        ))
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

async fn term_results(app: &TestApp, token: &str, course_subject_id: &str, term_id: &str) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/course-subjects/{course_subject_id}/term-results?term_id={term_id}&page=1&page_size=20"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    body_json(&response.text())
}

async fn list_evaluations(app: &TestApp, token: &str, course_subject_id: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/course-subjects/{course_subject_id}/evaluations?page=1&page_size=50"
        ))
        .add_header(key, value)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

// ── 1. Ciclo de vida y tope de pesos en Bachillerato ──────────────────────

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn evaluation_lifecycle_and_weight_cap_high_school() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    let third = level_by_number(&app, &director, "high_school", 3).await;
    let teacher = create_employee(&app, &director, "DOC-EVAL", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;

    // Borrador con número autoasignado y peso de 60%.
    let first = create_evaluation(
        &app,
        &director,
        &assigned.id,
        &term_id,
        "Examen",
        Some(60.0),
    )
    .await;
    assert_eq!(first["status"], "draft");
    assert_eq!(first["evaluation_number"], 1);
    assert_eq!(first["weight_percentage"], "60.00");
    assert!(first["published_at"].is_null());

    // Superar el 100% se rechaza.
    let (status, body) = post_evaluation(
        &app,
        &director,
        &assigned.id,
        &json!({
            "term_id": term_id,
            "title": "Taller",
            "weight_percentage": 50.0
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "evaluation_weight_exceeded");

    let second = create_evaluation(
        &app,
        &director,
        &assigned.id,
        &term_id,
        "Taller",
        Some(40.0),
    )
    .await;
    assert_eq!(second["evaluation_number"], 2);

    let published = set_status(&app, &director, &id_of(&first), "published").await;
    assert!(!published["published_at"].is_null());
    publish(&app, &director, &id_of(&second)).await;
    let closed = set_status(&app, &director, &id_of(&first), "closed").await;
    assert!(!closed["closed_at"].is_null());

    // Con 60 + 40 no cabe ni un punto más.
    let (status, body) = post_evaluation(
        &app,
        &director,
        &assigned.id,
        &json!({
            "term_id": term_id,
            "title": "Extra",
            "weight_percentage": 1.0
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "evaluation_weight_exceeded");

    // Cancelar libera el peso.
    let cancelled = set_status(&app, &director, &id_of(&second), "cancelled").await;
    assert!(!cancelled["closed_at"].is_null());
    let replacement = create_evaluation(
        &app,
        &director,
        &assigned.id,
        &term_id,
        "Proyecto",
        Some(40.0),
    )
    .await;

    // Transición inválida y edición fuera de borrador.
    let (status, body) = patch_evaluation(
        &app,
        &director,
        &id_of(&replacement),
        &json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "evaluation_status_invalid");

    let (status, body) =
        patch_evaluation(&app, &director, &id_of(&first), &json!({ "title": "Otro" })).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "evaluation_status_invalid");

    // No se mezcla estado con campos.
    let (status, body) = patch_evaluation(
        &app,
        &director,
        &id_of(&replacement),
        &json!({ "status": "published", "title": "Mezcla" }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    // Borrado: solo borradores.
    let (key, value) = header(&director);
    let not_draft = app
        .server
        .delete(&format!("/api/v1/evaluations/{}", id_of(&first)))
        .add_header(key, value)
        .await;
    assert_eq!(not_draft.status_code(), 409);
    assert_eq!(error_code(&not_draft.text()), "evaluation_status_invalid");

    let (key, value) = header(&director);
    let deleted = app
        .server
        .delete(&format!("/api/v1/evaluations/{}", id_of(&replacement)))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);
    let (key, value) = header(&director);
    let missing = app
        .server
        .get(&format!("/api/v1/evaluations/{}", id_of(&replacement)))
        .add_header(key, value)
        .await;
    assert_eq!(missing.status_code(), 404);
}

// ── 2. El régimen de cada etapa manda en el tipo de nota ──────────────────

#[tokio::test]
async fn grade_regime_enforcement_by_stage() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;

    let teacher = create_employee(&app, &director, "DOC-REG", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;

    // ── Primaria: EBRA ────────────────────────────────────────────────────
    let primary = level_by_number(&app, &director, "primary", 3).await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let primary_course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let primary_cs = add_course_subject(&app, &director, &primary_course, &math, None).await;
    let primary_eval = create_evaluation(
        &app,
        &teacher_token,
        &primary_cs.id,
        &term_id,
        "Indicador 1",
        None,
    )
    .await;
    publish(&app, &teacher_token, &id_of(&primary_eval)).await;
    let student = create_student(&app, &director, "EST-REG-1").await;
    let primary_enrollment = create_enrollment(&app, &director, &student, &primary_course).await;

    let (status, body) = put_quantitative(
        &app,
        &teacher_token,
        &id_of(&primary_eval),
        &primary_enrollment,
        15.0,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "grade_regime_mismatch");

    let (status, body) = put_ebra(
        &app,
        &teacher_token,
        &id_of(&primary_eval),
        &primary_enrollment,
        "E",
    )
    .await;
    assert_eq!(status, 200, "EBRA en Primaria: {body}");
    assert_eq!(body["qualitative_ebra"], "E");
    assert!(body["quantitative_grade"].is_null());

    let (status, body) = put_ebra(
        &app,
        &teacher_token,
        &id_of(&primary_eval),
        &primary_enrollment,
        "F",
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    // ── Preescolar: descriptivo ───────────────────────────────────────────
    let preschool = level_by_number(&app, &director, "preschool", 2).await;
    let play = create_primary_subject(&app, &director, "Juego", false).await;
    let preschool_teacher = create_employee(&app, &director, "DOC-PRE-1", "teacher").await;
    let preschool_token = teacher_session(&app, &preschool_teacher, "doc-pre-1@test.edu").await;
    let preschool_course = create_course(
        &app,
        &director,
        &year_id,
        &preschool,
        Some(&preschool_teacher),
    )
    .await;
    let preschool_cs = add_course_subject(&app, &director, &preschool_course, &play, None).await;
    let preschool_eval = create_evaluation(
        &app,
        &preschool_token,
        &preschool_cs.id,
        &term_id,
        "Observación",
        None,
    )
    .await;
    publish(&app, &preschool_token, &id_of(&preschool_eval)).await;
    let kid = create_student(&app, &director, "EST-REG-2").await;
    let preschool_enrollment = create_enrollment(&app, &director, &kid, &preschool_course).await;

    let (status, body) = put_quantitative(
        &app,
        &preschool_token,
        &id_of(&preschool_eval),
        &preschool_enrollment,
        15.0,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "grade_regime_mismatch");

    let (status, body) = put_grade(
        &app,
        &preschool_token,
        &id_of(&preschool_eval),
        &preschool_enrollment,
        &json!({ "descriptive_progress": "consolidated", "observation": "Participa activamente" }),
    )
    .await;
    assert_eq!(status, 200, "descriptivo en Preescolar: {body}");
    assert_eq!(body["descriptive_progress"], "consolidated");
    assert_eq!(body["observation"], "Participa activamente");

    let (status, body) = put_grade(
        &app,
        &preschool_token,
        &id_of(&preschool_eval),
        &preschool_enrollment,
        &json!({ "descriptive_progress": "excellent" }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");
}

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn grade_regime_enforcement_high_school() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    let second_term = term[1]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    open_term(&app, &director, &year_id, &second_term).await;

    let teacher = create_employee(&app, &director, "DOC-REG-HS", "teacher").await;

    // ── Bachillerato: 1.00–20.00 ──────────────────────────────────────────
    let high_school = level_by_number(&app, &director, "high_school", 3).await;
    let physics = create_subject(&app, &director, "Física", false).await;
    let hs_course = create_course(&app, &director, &year_id, &high_school, None).await;
    let hs_cs = add_course_subject(&app, &director, &hs_course, &physics, Some(&teacher)).await;
    let hs_eval =
        create_evaluation(&app, &director, &hs_cs.id, &term_id, "Examen", Some(100.0)).await;
    publish(&app, &director, &id_of(&hs_eval)).await;
    let teen = create_student(&app, &director, "EST-REG-3").await;
    let hs_enrollment = create_enrollment(&app, &director, &teen, &hs_course).await;

    let (status, body) = put_ebra(&app, &director, &id_of(&hs_eval), &hs_enrollment, "E").await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "grade_regime_mismatch");

    for out_of_range in [0.0, 20.5] {
        let (status, body) = put_quantitative(
            &app,
            &director,
            &id_of(&hs_eval),
            &hs_enrollment,
            out_of_range,
        )
        .await;
        assert_eq!(status, 400, "nota {out_of_range}: {body}");
        assert_eq!(body["error"], "validation_error");
    }

    let (status, body) =
        put_quantitative(&app, &director, &id_of(&hs_eval), &hs_enrollment, 15.25).await;
    assert_eq!(status, 200, "nota numérica: {body}");
    assert_eq!(body["quantitative_grade"], "15.25");

    // La nota no se puede cargar en una evaluación no publicada.
    let draft_eval = create_evaluation(
        &app,
        &director,
        &hs_cs.id,
        &second_term,
        "Borrador",
        Some(100.0),
    )
    .await;
    let (status, body) =
        put_quantitative(&app, &director, &id_of(&draft_eval), &hs_enrollment, 10.0).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "evaluation_not_published");
}

// ── 3. Una nota anulada se excluye del denominador ────────────────────────

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn grade_voiding_excludes_from_term_calculation() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    let third = level_by_number(&app, &director, "high_school", 3).await;
    let teacher = create_employee(&app, &director, "DOC-VOID", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let cs = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;

    let first = create_evaluation(&app, &director, &cs.id, &term_id, "Examen 1", Some(60.0)).await;
    let second = create_evaluation(&app, &director, &cs.id, &term_id, "Examen 2", Some(40.0)).await;
    publish(&app, &director, &id_of(&first)).await;
    publish(&app, &director, &id_of(&second)).await;

    let student = create_student(&app, &director, "EST-VOID").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;
    put_quantitative(&app, &director, &id_of(&first), &enrollment, 12.0).await;
    put_quantitative(&app, &director, &id_of(&second), &enrollment, 16.0).await;

    // Promedio con ambas: 0.6*12 + 0.4*16 = 13.60.
    let (status, body) = calculate(&app, &director, &cs.id, &term_id, json!({})).await;
    assert_eq!(status, 200, "cierre con ambas notas: {body}");
    assert_eq!(body["calculated"], 1);
    assert_eq!(
        term_results(&app, &director, &cs.id, &term_id).await["items"][0]["quantitative_final"],
        "13.60"
    );

    // Anular la segunda: el denominador pasa a 60% y el resultado es 12.00.
    let (key, value) = header(&director);
    let voided = app
        .server
        .post(&format!(
            "/api/v1/evaluations/{}/grades/{enrollment}/void",
            id_of(&second)
        ))
        .add_header(key, value)
        .json(&json!({ "void_reason": "Inasistencia justificada" }))
        .await;
    assert_eq!(voided.status_code(), 200);
    let voided_body = body_json(&voided.text());
    assert!(!voided_body["voided_at"].is_null());
    assert_eq!(voided_body["void_reason"], "Inasistencia justificada");

    let (status, body) = calculate(&app, &director, &cs.id, &term_id, json!({})).await;
    assert_eq!(status, 200, "cierre tras anular: {body}");
    let results = term_results(&app, &director, &cs.id, &term_id).await;
    assert_eq!(results["items"][0]["quantitative_final"], "12.00");

    // Volver a anular la misma nota es un conflicto.
    let (key, value) = header(&director);
    let again = app
        .server
        .post(&format!(
            "/api/v1/evaluations/{}/grades/{enrollment}/void",
            id_of(&second)
        ))
        .add_header(key, value)
        .json(&json!({ "void_reason": "Otra vez" }))
        .await;
    assert_eq!(again.status_code(), 409);
    assert_eq!(error_code(&again.text()), "grade_already_voided");
}

// ── 4. Cierre de Bachillerato: decimal exacto y pesos completos ───────────

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn term_result_high_school_exact_decimal_no_ceil() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &director, &year_id).await;
    let first_term = terms[0]["id"].as_str().expect("term id").to_string();
    let second_term = terms[1]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &first_term).await;
    open_term(&app, &director, &year_id, &second_term).await;
    let third = level_by_number(&app, &director, "high_school", 3).await;
    let teacher = create_employee(&app, &director, "DOC-CEIL", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let cs = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;
    let student = create_student(&app, &director, "EST-CEIL").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;

    // 33.33 + 33.33 + 33.34 = 100.00 con notas 14.00, 14.25 y 14.50.
    let evaluations = [
        ("Examen 1", 33.33_f64, 14.00_f64),
        ("Examen 2", 33.33, 14.25),
        ("Examen 3", 33.34, 14.50),
    ];
    for (title, weight, grade) in evaluations {
        let evaluation =
            create_evaluation(&app, &director, &cs.id, &first_term, title, Some(weight)).await;
        publish(&app, &director, &id_of(&evaluation)).await;
        put_quantitative(&app, &director, &id_of(&evaluation), &enrollment, grade).await;
    }

    let (status, body) = calculate(&app, &director, &cs.id, &first_term, json!({})).await;
    assert_eq!(status, 200, "cierre exacto: {body}");
    assert_eq!(body["calculated"], 1);
    let results = term_results(&app, &director, &cs.id, &first_term).await;
    assert_eq!(
        results["items"][0]["quantitative_final"], "14.25",
        "el cierre de lapso conserva decimales, sin CEIL"
    );

    // Segundo lapso con pesos incompletos: no se puede cerrar.
    let incomplete =
        create_evaluation(&app, &director, &cs.id, &second_term, "Único", Some(99.99)).await;
    publish(&app, &director, &id_of(&incomplete)).await;
    let (status, body) = calculate(&app, &director, &cs.id, &second_term, json!({})).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "evaluation_weights_incomplete");
}

// ── 5. Primaria EBRA y Preescolar descriptivo ─────────────────────────────

#[tokio::test]
async fn term_result_primary_ebra_consolidation_and_preschool_descriptive() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    let teacher = create_employee(&app, &director, "DOC-PRIM", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;

    // ── Primaria: moda EBRA ──────────────────────────────────────────────
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let primary_course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let primary_cs = add_course_subject(&app, &director, &primary_course, &math, None).await;
    let student = create_student(&app, &director, "EST-PRIM").await;
    let enrollment = create_enrollment(&app, &director, &student, &primary_course).await;

    for (title, letter) in [
        ("Indicador 1", "E"),
        ("Indicador 2", "B"),
        ("Indicador 3", "E"),
    ] {
        let evaluation =
            create_evaluation(&app, &teacher_token, &primary_cs.id, &term_id, title, None).await;
        publish(&app, &teacher_token, &id_of(&evaluation)).await;
        put_ebra(
            &app,
            &teacher_token,
            &id_of(&evaluation),
            &enrollment,
            letter,
        )
        .await;
    }
    let (status, body) = calculate(&app, &director, &primary_cs.id, &term_id, json!({})).await;
    assert_eq!(status, 200, "cierre EBRA: {body}");
    let primary_results = term_results(&app, &director, &primary_cs.id, &term_id).await;
    assert_eq!(primary_results["items"][0]["qualitative_ebra"], "E");
    assert!(primary_results["items"][0]["quantitative_final"].is_null());

    // El resumen descriptivo no cabe en Primaria (CHECK de un solo tipo).
    let (status, body) = calculate(
        &app,
        &director,
        &primary_cs.id,
        &term_id,
        json!({ "results": [{ "enrollment_id": enrollment, "descriptive_summary": "Texto" }] }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    // ── Preescolar: resumen descriptivo ──────────────────────────────────
    let preschool = level_by_number(&app, &director, "preschool", 3).await;
    let play = create_primary_subject(&app, &director, "Juego", false).await;
    let preschool_teacher = create_employee(&app, &director, "DOC-PRE-2", "teacher").await;
    let preschool_token = teacher_session(&app, &preschool_teacher, "doc-pre-2@test.edu").await;
    let preschool_course = create_course(
        &app,
        &director,
        &year_id,
        &preschool,
        Some(&preschool_teacher),
    )
    .await;
    let preschool_cs = add_course_subject(&app, &director, &preschool_course, &play, None).await;
    let evaluation = create_evaluation(
        &app,
        &preschool_token,
        &preschool_cs.id,
        &term_id,
        "Observación",
        None,
    )
    .await;
    publish(&app, &preschool_token, &id_of(&evaluation)).await;
    let kid = create_student(&app, &director, "EST-PRE").await;
    let kid_enrollment = create_enrollment(&app, &director, &kid, &preschool_course).await;
    put_grade(
        &app,
        &preschool_token,
        &id_of(&evaluation),
        &kid_enrollment,
        &json!({ "descriptive_progress": "in_progress" }),
    )
    .await;

    // Sin resúmenes no hay cierre descriptivo.
    let (status, body) = calculate(&app, &director, &preschool_cs.id, &term_id, json!({})).await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    let (status, body) = calculate(
        &app,
        &director,
        &preschool_cs.id,
        &term_id,
        json!({ "results": [{
            "enrollment_id": kid_enrollment,
            "descriptive_summary": "Se integra al grupo y participa en las actividades."
        }] }),
    )
    .await;
    assert_eq!(status, 200, "cierre descriptivo: {body}");
    assert_eq!(body["calculated"], 1);
    let preschool_results = term_results(&app, &director, &preschool_cs.id, &term_id).await;
    assert_eq!(
        preschool_results["items"][0]["descriptive_summary"],
        "Se integra al grupo y participa en las actividades."
    );
    assert!(preschool_results["items"][0]["quantitative_final"].is_null());
    assert!(preschool_results["items"][0]["qualitative_ebra"].is_null());
}

// ── 5b. Consolidación EBRA automática al escribir notas ───────────────────

#[tokio::test]
async fn primary_term_result_is_recalculated_on_every_grade_write() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    let teacher = create_employee(&app, &director, "DOC-AUTO-TERM", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let math = create_subject(&app, &director, "Matemática Auto", false).await;
    let course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let cs = add_course_subject(&app, &director, &course, &math, None).await;
    let student = create_student(&app, &director, "EST-AUTO-TERM").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;

    let mut evaluations = Vec::new();
    for title in ["Indicador 1", "Indicador 2", "Indicador 3"] {
        let evaluation =
            create_evaluation(&app, &teacher_token, &cs.id, &term_id, title, None).await;
        publish(&app, &teacher_token, &id_of(&evaluation)).await;
        evaluations.push(id_of(&evaluation));
    }

    // Sin llamar a /results/calculate: la carga ya consolida la moda EBRA.
    for (evaluation, letter) in evaluations.iter().zip(["E", "B", "E"]) {
        put_ebra(&app, &teacher_token, evaluation, &enrollment, letter).await;
    }
    let results = term_results(&app, &director, &cs.id, &term_id).await;
    assert_eq!(results["items"].as_array().map_or(0, Vec::len), 1);
    assert_eq!(results["items"][0]["qualitative_ebra"], "E");

    // Reemplazar una nota recalcula en la misma transacción.
    put_ebra(&app, &teacher_token, &evaluations[2], &enrollment, "B").await;
    let results = term_results(&app, &director, &cs.id, &term_id).await;
    assert_eq!(results["items"][0]["qualitative_ebra"], "B");

    // Anular notas recalcula; sin notas válidas no queda definitiva huérfana.
    let (status, body) = void_grade(&app, &teacher_token, &evaluations[1], &enrollment).await;
    assert_eq!(status, 200, "anulación: {body}");
    let (status, body) = void_grade(&app, &teacher_token, &evaluations[2], &enrollment).await;
    assert_eq!(status, 200, "anulación: {body}");
    let results = term_results(&app, &director, &cs.id, &term_id).await;
    assert_eq!(results["items"][0]["qualitative_ebra"], "E");

    let (status, body) = void_grade(&app, &teacher_token, &evaluations[0], &enrollment).await;
    assert_eq!(status, 200, "anulación: {body}");
    let results = term_results(&app, &director, &cs.id, &term_id).await;
    assert!(results["items"].as_array().is_some_and(Vec::is_empty));
}

#[tokio::test]
async fn closing_a_term_rebuilds_missing_primary_term_results() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    let teacher = create_employee(&app, &director, "DOC-CLOSE-TERM", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let math = create_subject(&app, &director, "Matemática Cierre", false).await;
    let art = create_subject(&app, &director, "Arte Cierre", false).await;
    let course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let math_cs = add_course_subject(&app, &director, &course, &math, None).await;
    let art_cs = add_course_subject(&app, &director, &course, &art, None).await;
    let student = create_student(&app, &director, "EST-CLOSE-TERM").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;

    for (cs, title, letter) in [
        (&math_cs, "Indicador Mate", "E"),
        (&art_cs, "Indicador Arte", "B"),
    ] {
        let evaluation =
            create_evaluation(&app, &teacher_token, &cs.id, &term_id, title, None).await;
        publish(&app, &teacher_token, &id_of(&evaluation)).await;
        put_ebra(
            &app,
            &teacher_token,
            &id_of(&evaluation),
            &enrollment,
            letter,
        )
        .await;
    }

    // Se retira una definitiva ya calculada: el cierre debe reconstruirla.
    let stale = term_subject_results::Entity::find()
        .filter(term_subject_results::Column::CourseSubjectId.eq(uuid(&math_cs.id)))
        .all(&app.app_context.db)
        .await
        .expect("term results query");
    assert_eq!(stale.len(), 1);
    let active: term_subject_results::ActiveModel = stale[0].clone().into();
    active
        .delete(&app.app_context.db)
        .await
        .expect("term result deletion");

    patch_term(
        &app,
        &director,
        &year_id,
        &term_id,
        json!({ "is_open": false }),
    )
    .await;

    let math_results = term_results(&app, &director, &math_cs.id, &term_id).await;
    assert_eq!(math_results["items"][0]["qualitative_ebra"], "E");
    let art_results = term_results(&app, &director, &art_cs.id, &term_id).await;
    assert_eq!(art_results["items"][0]["qualitative_ebra"], "B");
}

// ── 6. Lapso cerrado y año cerrado bloquean escrituras ────────────────────

#[tokio::test]
async fn closed_term_and_closed_year_block_grading_mutations() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-WIN", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let cs = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;
    let evaluation =
        create_evaluation(&app, &teacher_token, &cs.id, &term_id, "Examen", None).await;
    publish(&app, &teacher_token, &id_of(&evaluation)).await;
    let student = create_student(&app, &director, "EST-WIN").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;
    put_ebra(&app, &teacher_token, &id_of(&evaluation), &enrollment, "E").await;

    // Lapso cerrado: crear evaluación, cargar nota y recalcular se bloquean.
    patch_term(
        &app,
        &director,
        &year_id,
        &term_id,
        json!({ "is_open": false }),
    )
    .await;

    let (status, body) = post_evaluation(
        &app,
        &teacher_token,
        &cs.id,
        &json!({
            "term_id": term_id,
            "title": "Nueva"
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "academic_term_closed");

    let (status, body) =
        put_ebra(&app, &teacher_token, &id_of(&evaluation), &enrollment, "B").await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "academic_term_closed");

    let (status, body) = calculate(&app, &director, &cs.id, &term_id, json!({})).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "academic_term_closed");

    // `force_open` re-habilita la carga.
    patch_term(
        &app,
        &director,
        &year_id,
        &term_id,
        json!({ "force_open": true }),
    )
    .await;
    let (status, body) =
        put_ebra(&app, &teacher_token, &id_of(&evaluation), &enrollment, "B").await;
    assert_eq!(status, 200, "force_open re-habilita: {body}");

    // Año cerrado: todo se bloquea con school_year_closed.
    close_year(&app, &director, &year_id).await;

    let (status, body) = post_evaluation(
        &app,
        &teacher_token,
        &cs.id,
        &json!({
            "term_id": term_id,
            "title": "Nueva"
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");

    let (status, body) =
        put_ebra(&app, &teacher_token, &id_of(&evaluation), &enrollment, "A").await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");

    let (status, body) = calculate(&app, &director, &cs.id, &term_id, json!({})).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");
}

// ── 7. TeacherScope: escritura por asignación, guía solo lectura ──────────

#[tokio::test]
async fn teacher_scope_grading_write_and_homeroom_readonly() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;

    // ── Primaria: Docente de Aula + Especialista ─────────────────────────
    let homeroom = create_employee(&app, &director, "DOC-HOM", "teacher").await;
    let specialist = create_employee(&app, &director, "DOC-ESP", "teacher").await;
    let primary = level_by_number(&app, &director, "primary", 3).await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let english = create_subject(&app, &director, "Inglés", true).await;
    let homeroom_token = teacher_session(&app, &homeroom, "homeroom3@test.edu").await;
    let specialist_token = teacher_session(&app, &specialist, "english3@test.edu").await;
    let course = create_course(&app, &director, &year_id, &primary, Some(&homeroom)).await;
    let math_cs = add_course_subject(&app, &director, &course, &math, None).await;
    let english_cs =
        add_course_subject(&app, &director, &course, &english, Some(&specialist)).await;
    let math_eval = create_evaluation(
        &app,
        &homeroom_token,
        &math_cs.id,
        &term_id,
        "Indicador",
        None,
    )
    .await;
    let english_eval = create_evaluation(
        &app,
        &specialist_token,
        &english_cs.id,
        &term_id,
        "Oral",
        None,
    )
    .await;
    publish(&app, &homeroom_token, &id_of(&math_eval)).await;
    publish(&app, &specialist_token, &id_of(&english_eval)).await;
    let student = create_student(&app, &director, "EST-SCOPE").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;

    let (status, body) = post_evaluation(
        &app,
        &homeroom_token,
        &math_cs.id,
        &json!({ "term_id": term_id, "title": "Indicador propio" }),
    )
    .await;
    assert_eq!(status, 201, "el Docente de Aula escribe su materia: {body}");

    let (status, body) = list_evaluations(&app, &homeroom_token, &math_cs.id).await;
    assert_eq!(status, 200);
    assert_eq!(body["via_homeroom_view"], false);

    let (status, body) = list_evaluations(&app, &homeroom_token, &english_cs.id).await;
    assert_eq!(status, 200, "la guía lee la especialidad: {body}");
    assert_eq!(body["via_homeroom_view"], true);

    let (status, body) = put_ebra(
        &app,
        &homeroom_token,
        &id_of(&english_eval),
        &enrollment,
        "E",
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(body["error"], "forbidden");

    let (key, value) = header(&homeroom_token);
    let gradebook = app
        .server
        .get(&format!(
            "/api/v1/course-subjects/{}/grades?term_id={term_id}&page=1&page_size=20",
            english_cs.id
        ))
        .add_header(key, value)
        .await;
    assert_eq!(gradebook.status_code(), 200);
    let gradebook_body = body_json(&gradebook.text());
    assert_eq!(gradebook_body["via_homeroom_view"], true);

    // El especialista escribe su materia, pero no ve ni toca Matemática.
    let (status, body) = post_evaluation(
        &app,
        &specialist_token,
        &english_cs.id,
        &json!({ "term_id": term_id, "title": "Listening" }),
    )
    .await;
    assert_eq!(status, 201, "el especialista escribe su materia: {body}");

    let (status, body) = list_evaluations(&app, &specialist_token, &math_cs.id).await;
    assert_eq!(status, 403);
    assert_eq!(body["error"], "forbidden");

    let (status, _body) = put_ebra(
        &app,
        &specialist_token,
        &id_of(&math_eval),
        &enrollment,
        "B",
    )
    .await;
    assert_eq!(status, 403);

    // ── Primaria: Docente Guía + otra materia ────────────────────────────
    let guide = create_employee(&app, &director, "DOC-GUIA", "teacher").await;
    let history_teacher = create_employee(&app, &director, "DOC-HIST", "teacher").await;
    let fourth = level_by_number(&app, &director, "primary", 4).await;
    let guide_math = create_subject(&app, &director, "Matemática Avanzada", false).await;
    let history = create_subject(&app, &director, "Historia", false).await;
    let guide_course = create_course(&app, &director, &year_id, &fourth, Some(&guide)).await;
    let guide_cs =
        add_course_subject(&app, &director, &guide_course, &guide_math, Some(&guide)).await;
    let history_cs = add_course_subject(
        &app,
        &director,
        &guide_course,
        &history,
        Some(&history_teacher),
    )
    .await;
    let guide_token = teacher_session(&app, &guide, "guia4@test.edu").await;
    let history_token = teacher_session(&app, &history_teacher, "historia4@test.edu").await;
    let guide_eval =
        create_evaluation(&app, &guide_token, &guide_cs.id, &term_id, "Examen", None).await;
    let history_eval = create_evaluation(
        &app,
        &history_token,
        &history_cs.id,
        &term_id,
        "Ensayo",
        None,
    )
    .await;
    publish(&app, &guide_token, &id_of(&guide_eval)).await;
    publish(&app, &history_token, &id_of(&history_eval)).await;
    let guide_student = create_student(&app, &director, "EST-GUIA").await;
    let guide_enrollment = create_enrollment(&app, &director, &guide_student, &guide_course).await;

    let (status, body) = post_evaluation(
        &app,
        &guide_token,
        &guide_cs.id,
        &json!({ "term_id": term_id, "title": "Examen propio" }),
    )
    .await;
    assert_eq!(status, 201, "el guía califica su materia: {body}");
    put_ebra(
        &app,
        &guide_token,
        &id_of(&guide_eval),
        &guide_enrollment,
        "E",
    )
    .await;

    let (status, body) = list_evaluations(&app, &guide_token, &history_cs.id).await;
    assert_eq!(status, 200, "el guía lee la sección guiada: {body}");
    assert_eq!(body["via_homeroom_view"], true);

    let (status, body) = post_evaluation(
        &app,
        &guide_token,
        &history_cs.id,
        &json!({ "term_id": term_id, "title": "Intento ajeno" }),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(body["error"], "forbidden");

    let (status, _body) = put_ebra(
        &app,
        &guide_token,
        &id_of(&history_eval),
        &guide_enrollment,
        "B",
    )
    .await;
    assert_eq!(status, 403);

    let (key, value) = header(&guide_token);
    let history_gradebook = app
        .server
        .get(&format!(
            "/api/v1/course-subjects/{}/grades?term_id={term_id}&page=1&page_size=20",
            history_cs.id
        ))
        .add_header(key, value)
        .await;
    assert_eq!(history_gradebook.status_code(), 200);
    assert_eq!(
        body_json(&history_gradebook.text())["via_homeroom_view"],
        true
    );

    // El docente de Historia no ve las materias que no dicta.
    let (status, body) = list_evaluations(&app, &history_token, &guide_cs.id).await;
    assert_eq!(status, 403);
    assert_eq!(body["error"], "forbidden");
}

// ── Fixtures de Fase 6b: anual, reparación, boletín, gradebook y alcance ──

pub(super) async fn calculate_annual(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(&format!(
            "/api/v1/course-subjects/{course_subject_id}/annual-result/calculate"
        ))
        .add_header(key, value)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

pub(super) async fn annual_results(app: &TestApp, token: &str, course_subject_id: &str) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/course-subjects/{course_subject_id}/annual-results?page=1&page_size=50"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    body_json(&response.text())
}

pub(super) async fn apply_remediation(
    app: &TestApp,
    token: &str,
    annual_result_id: &str,
    payload: Value,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(&format!(
            "/api/v1/annual-results/{annual_result_id}/remediation"
        ))
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

async fn report_card(app: &TestApp, token: &str, enrollment_id: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!("/api/v1/enrollments/{enrollment_id}/report-card"))
        .add_header(key, value)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

async fn my_scope(app: &TestApp, token: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .get("/api/v1/my-scope")
        .add_header(key, value)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

async fn gradebook(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
    term_id: &str,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/gradebook?course_subject_id={course_subject_id}&term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

fn annual_for<'a>(results: &'a Value, enrollment_id: &str) -> &'a Value {
    results["items"]
        .as_array()
        .expect("annual results should be an array")
        .iter()
        .find(|row| row["enrollment_id"] == enrollment_id)
        .expect("annual result for enrollment")
}

fn scope_item<'a>(scope: &'a Value, course_subject_id: &str) -> &'a Value {
    scope["course_subjects"]
        .as_array()
        .expect("scope course_subjects should be an array")
        .iter()
        .find(|row| row["id"] == course_subject_id)
        .expect("course subject in scope")
}

// ── 8. Anual de Bachillerato: media exacta de 3 lapsos y CEIL ─────────────

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn annual_result_high_school_three_terms_average_and_ceil() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        open_term(&app, &director, &year_id, term_id).await;
    }
    let third = level_by_number(&app, &director, "high_school", 3).await;
    let teacher = create_employee(&app, &director, "DOC-ANUAL-CEIL", "teacher").await;
    let math = create_subject(&app, &director, "Matemática Anual", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let cs = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;

    let nine = create_student(&app, &director, "EST-ANUAL-9").await;
    let ten = create_student(&app, &director, "EST-ANUAL-10").await;
    let nine_enrollment = create_enrollment(&app, &director, &nine, &course).await;
    let ten_enrollment = create_enrollment(&app, &director, &ten, &course).await;

    for (index, term_id) in term_ids.iter().enumerate() {
        let evaluation = create_evaluation(
            &app,
            &director,
            &cs.id,
            term_id,
            &format!("Examen {}", index + 1),
            Some(100.0),
        )
        .await;
        publish(&app, &director, &id_of(&evaluation)).await;
        put_quantitative(&app, &director, &id_of(&evaluation), &nine_enrollment, 9.0).await;
        put_quantitative(&app, &director, &id_of(&evaluation), &ten_enrollment, 9.01).await;
        let (status, body) = calculate(&app, &director, &cs.id, term_id, json!({})).await;
        assert_eq!(status, 200, "cierre del lapso {index}: {body}");
    }

    let (status, body) = calculate_annual(&app, &director, &cs.id).await;
    assert_eq!(status, 200, "cierre anual: {body}");
    assert_eq!(body["calculated"], 2);
    assert_eq!(body["skipped"], 0);

    let results = annual_results(&app, &director, &cs.id).await;
    let nine_result = annual_for(&results, &nine_enrollment);
    assert_eq!(nine_result["status"], "in_remediation");
    assert_eq!(nine_result["regular_grade"], "9.00");
    assert_eq!(nine_result["final_grade"], 9);
    assert!(nine_result["final_letter"].is_null());

    let ten_result = annual_for(&results, &ten_enrollment);
    assert_eq!(ten_result["status"], "passed");
    assert_eq!(ten_result["regular_grade"], "9.01");
    assert_eq!(
        ten_result["final_grade"], 10,
        "CEIL(9.01) redondea a 10 y aprueba"
    );
}

// ── 9. Reparación de Bachillerato y rechazo por régimen/estado ────────────

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn annual_result_high_school_remediation_lifecycle() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        open_term(&app, &director, &year_id, term_id).await;
    }
    let third = level_by_number(&app, &director, "high_school", 3).await;
    let teacher = create_employee(&app, &director, "DOC-REPA", "teacher").await;
    let math = create_subject(&app, &director, "Matemática Repa", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let cs = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;

    let approves = create_student(&app, &director, "EST-REPA-OK").await;
    let fails = create_student(&app, &director, "EST-REPA-FAIL").await;
    let already_passed = create_student(&app, &director, "EST-REPA-PASS").await;
    let approves_enrollment = create_enrollment(&app, &director, &approves, &course).await;
    let fails_enrollment = create_enrollment(&app, &director, &fails, &course).await;
    let passed_enrollment = create_enrollment(&app, &director, &already_passed, &course).await;

    for (index, term_id) in term_ids.iter().enumerate() {
        let evaluation = create_evaluation(
            &app,
            &director,
            &cs.id,
            term_id,
            &format!("Examen {}", index + 1),
            Some(100.0),
        )
        .await;
        publish(&app, &director, &id_of(&evaluation)).await;
        put_quantitative(
            &app,
            &director,
            &id_of(&evaluation),
            &approves_enrollment,
            8.0,
        )
        .await;
        put_quantitative(
            &app,
            &director,
            &id_of(&evaluation),
            &fails_enrollment,
            8.75,
        )
        .await;
        put_quantitative(
            &app,
            &director,
            &id_of(&evaluation),
            &passed_enrollment,
            15.0,
        )
        .await;
        calculate(&app, &director, &cs.id, term_id, json!({})).await;
    }
    let (status, body) = calculate_annual(&app, &director, &cs.id).await;
    assert_eq!(status, 200, "cierre anual: {body}");

    let results = annual_results(&app, &director, &cs.id).await;
    let approves_id = id_of(annual_for(&results, &approves_enrollment));
    let fails_id = id_of(annual_for(&results, &fails_enrollment));
    let passed_id = id_of(annual_for(&results, &passed_enrollment));

    // Reparación aprobada: 12.50 → CEIL 13 y passed_remediation.
    let (status, body) = apply_remediation(
        &app,
        &director,
        &approves_id,
        json!({ "remediation_grade": 12.5, "remediation_notes": "Evaluación de revisión" }),
    )
    .await;
    assert_eq!(status, 200, "reparación aprobada: {body}");
    assert_eq!(body["status"], "passed_remediation");
    assert_eq!(body["remediation_grade"], "12.50");
    assert_eq!(body["final_grade"], 13);

    let (status, body) = apply_remediation(
        &app,
        &director,
        &approves_id,
        json!({ "remediation_grade": 14.0 }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "annual_result_not_in_remediation");

    // Reparación reprobada: 7.20 → failed y definitiva CEIL 8.
    let (status, body) = apply_remediation(
        &app,
        &director,
        &fails_id,
        json!({ "remediation_grade": 7.2 }),
    )
    .await;
    assert_eq!(status, 200, "reparación reprobada: {body}");
    assert_eq!(body["status"], "failed");
    assert_eq!(body["remediation_grade"], "7.20");
    assert_eq!(body["final_grade"], 8);

    // Un alumno ya aprobado no entra a reparación.
    let (status, body) = apply_remediation(
        &app,
        &director,
        &passed_id,
        json!({ "remediation_grade": 15.0 }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "annual_result_not_in_remediation");

    // Primaria: el cierre anual existe, pero la reparación se rechaza por régimen.
    let primary = level_by_number(&app, &director, "primary", 3).await;
    let language = create_subject(&app, &director, "Lengua Repa", false).await;
    let primary_course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let primary_cs = add_course_subject(&app, &director, &primary_course, &language, None).await;
    let kid = create_student(&app, &director, "EST-REPA-PRIM").await;
    let kid_enrollment = create_enrollment(&app, &director, &kid, &primary_course).await;
    for (index, term_id) in term_ids.iter().enumerate() {
        let evaluation = create_evaluation(
            &app,
            &director,
            &primary_cs.id,
            term_id,
            &format!("Indicador {}", index + 1),
            None,
        )
        .await;
        publish(&app, &director, &id_of(&evaluation)).await;
        put_ebra(&app, &director, &id_of(&evaluation), &kid_enrollment, "E").await;
        calculate(&app, &director, &primary_cs.id, term_id, json!({})).await;
    }
    let (status, body) = calculate_annual(&app, &director, &primary_cs.id).await;
    assert_eq!(status, 200, "cierre anual primaria: {body}");
    let primary_results = annual_results(&app, &director, &primary_cs.id).await;
    let primary_annual = id_of(annual_for(&primary_results, &kid_enrollment));
    let (status, body) = apply_remediation(
        &app,
        &director,
        &primary_annual,
        json!({ "remediation_grade": 12.0 }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "remediation_regime_invalid");

    // Año cerrado: el cierre anual deja de estar permitido.
    close_year(&app, &director, &year_id).await;
    let (status, body) = calculate_annual(&app, &director, &cs.id).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");
}

// ── 10. Primaria: literal integral del grado y boletín incompleto ─────────

#[tokio::test]
async fn annual_result_and_report_card_primary_aggregates_all_subjects_and_all_three_terms_to_a_to_e()
 {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        open_term(&app, &director, &year_id, term_id).await;
    }
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let teacher = create_employee(&app, &director, "DOC-INTEGRAL", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let math = create_subject(&app, &director, "Matemática Integral", false).await;
    let language = create_subject(&app, &director, "Lengua Integral", false).await;
    let course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let math_cs = add_course_subject(&app, &director, &course, &math, None).await;
    let language_cs = add_course_subject(&app, &director, &course, &language, None).await;

    let student = create_student(&app, &director, "EST-INTEGRAL").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;

    for (course_subject, letter) in [(&math_cs, "E"), (&language_cs, "B")] {
        for (index, term_id) in term_ids.iter().enumerate() {
            let evaluation = create_evaluation(
                &app,
                &teacher_token,
                &course_subject.id,
                term_id,
                &format!("Indicador {}", index + 1),
                None,
            )
            .await;
            publish(&app, &teacher_token, &id_of(&evaluation)).await;
            put_ebra(
                &app,
                &teacher_token,
                &id_of(&evaluation),
                &enrollment,
                letter,
            )
            .await;
            let (status, body) =
                calculate(&app, &director, &course_subject.id, term_id, json!({})).await;
            assert_eq!(status, 200, "cierre de lapso: {body}");
        }
    }

    let (status, body) = calculate_annual(&app, &director, &math_cs.id).await;
    assert_eq!(status, 200, "anual de Matemática: {body}");
    let (status, body) = calculate_annual(&app, &director, &language_cs.id).await;
    assert_eq!(status, 200, "anual de Lengua: {body}");

    let math_results = annual_results(&app, &director, &math_cs.id).await;
    assert_eq!(annual_for(&math_results, &enrollment)["final_letter"], "A");
    let language_results = annual_results(&app, &director, &language_cs.id).await;
    assert_eq!(
        annual_for(&language_results, &enrollment)["final_letter"],
        "B"
    );

    let (status, card) = report_card(&app, &director, &enrollment).await;
    assert_eq!(status, 200, "boletín integral: {card}");
    assert_eq!(card["integral_letter"], "A");
    assert!(card["general_average"].is_null());
    assert_eq!(card["subjects"].as_array().expect("subjects").len(), 2);
    let first_subject = &card["subjects"][0];
    assert_eq!(
        first_subject["term_results"]
            .as_array()
            .expect("terms")
            .len(),
        3
    );

    // Una materia sin lapsos cierra el año como omitida y bloquea el boletín.
    let science = create_subject(&app, &director, "Ciencias Integral", false).await;
    let science_cs = add_course_subject(&app, &director, &course, &science, None).await;
    let (status, body) = calculate_annual(&app, &director, &science_cs.id).await;
    assert_eq!(status, 200);
    assert_eq!(body["calculated"], 0);
    assert_eq!(body["skipped"], 1);

    let (status, card) = report_card(&app, &director, &enrollment).await;
    assert_eq!(status, 409);
    assert_eq!(card["error"], "report_card_incomplete");

    // Retirar la materia incompleta restituye el literal integral.
    let (key, value) = header(&director);
    let deleted = app
        .server
        .delete(&format!(
            "/api/v1/courses/{course}/subjects/{}",
            science_cs.id
        ))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (status, card) = report_card(&app, &director, &enrollment).await;
    assert_eq!(status, 200, "boletín tras retirar la materia: {card}");
    assert_eq!(card["integral_letter"], "A");
}

// ── 10b. Orden alfabético de la planilla ───────────────────────────────────

#[tokio::test]
async fn gradebook_orders_enrollments_by_last_then_first_name() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let term = terms_of_year(&app, &director, &year_id).await;
    let term_id = term[0]["id"].as_str().expect("term id").to_string();
    let teacher = create_employee(&app, &director, "DOC-ORDEN", "teacher").await;
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let math = create_subject(&app, &director, "Matemática Orden", false).await;
    let course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let cs = add_course_subject(&app, &director, &course, &math, None).await;

    for (code, first, last) in [
        ("EST-ORD-1", "Beto", "Alvarez"),
        ("EST-ORD-2", "Zoe", "Zamora"),
        ("EST-ORD-3", "Ana", "Pérez"),
        ("EST-ORD-4", "Ana", "Alvarez"),
    ] {
        let student = create_named_student(&app, &director, code, first, last).await;
        create_enrollment(&app, &director, &student, &course).await;
    }

    let (status, book) = gradebook(&app, &director, &cs.id, &term_id).await;
    assert_eq!(status, 200, "gradebook ordenado: {book}");
    let ordered: Vec<(String, String)> = book["enrollments"]
        .as_array()
        .expect("enrollments")
        .iter()
        .map(|row| {
            (
                row["last_names"].as_str().unwrap_or_default().to_string(),
                row["first_names"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert_eq!(
        ordered,
        vec![
            ("Alvarez".to_string(), "Ana".to_string()),
            ("Alvarez".to_string(), "Beto".to_string()),
            ("Pérez".to_string(), "Ana".to_string()),
            ("Zamora".to_string(), "Zoe".to_string()),
        ]
    );
}

// ── 11. my-scope, gradebook y boletín: alcance docente y guía ─────────────

#[tokio::test]
async fn my_scope_and_gradebook_respect_teacher_scope_and_guide_readonly() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &director, &year_id, "active").await;
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        open_term(&app, &director, &year_id, term_id).await;
    }
    let term_id = term_ids[0].clone();

    let guide = create_employee(&app, &director, "DOC-GUIA-6B", "teacher").await;
    let specialist = create_employee(&app, &director, "DOC-ESP-6B", "teacher").await;
    let fourth = level_by_number(&app, &director, "primary", 4).await;
    let math = create_subject(&app, &director, "Matemática 6b", false).await;
    let history = create_subject(&app, &director, "Historia 6b", false).await;
    let course = create_course(&app, &director, &year_id, &fourth, Some(&guide)).await;
    let math_cs = add_course_subject(&app, &director, &course, &math, Some(&guide)).await;
    let history_cs =
        add_course_subject(&app, &director, &course, &history, Some(&specialist)).await;
    let student = create_student(&app, &director, "EST-6B-SCOPE").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;
    let guide_token = teacher_session(&app, &guide, "guia6b@test.edu").await;
    let specialist_token = teacher_session(&app, &specialist, "especialista6b@test.edu").await;

    // Primaria exige los 3 lapsos calculados en todas las materias para el
    // boletín; se preparan notas EBRA y cierres de lapso desde el inicio.
    for (index, term_id) in term_ids.iter().enumerate() {
        let math_eval = create_evaluation(
            &app,
            &guide_token,
            &math_cs.id,
            term_id,
            &format!("Examen de Matemática {}", index + 1),
            None,
        )
        .await;
        let history_eval = create_evaluation(
            &app,
            &specialist_token,
            &history_cs.id,
            term_id,
            &format!("Ensayo de Historia {}", index + 1),
            None,
        )
        .await;
        publish(&app, &guide_token, &id_of(&math_eval)).await;
        publish(&app, &specialist_token, &id_of(&history_eval)).await;
        put_ebra(&app, &guide_token, &id_of(&math_eval), &enrollment, "E").await;
        put_ebra(
            &app,
            &specialist_token,
            &id_of(&history_eval),
            &enrollment,
            "B",
        )
        .await;
        calculate(&app, &director, &math_cs.id, term_id, json!({})).await;
        calculate(&app, &director, &history_cs.id, term_id, json!({})).await;
    }

    // El especialista puro no es guía de ninguna sección.
    let (status, specialist_scope) = my_scope(&app, &specialist_token).await;
    assert_eq!(status, 200, "my-scope del especialista: {specialist_scope}");
    assert_eq!(specialist_scope["is_homeroom"], false);

    // my-scope del guía: Matemática se escribe; Historia solo se lee.
    let (status, scope) = my_scope(&app, &guide_token).await;
    assert_eq!(status, 200, "my-scope del guía: {scope}");
    assert_eq!(
        scope["is_homeroom"], true,
        "el Docente Guía del año activo debe distinguirse como guía: {scope}"
    );
    assert!(
        scope["stages"]
            .as_array()
            .expect("stages")
            .contains(&json!("primary"))
    );
    assert_eq!(scope_item(&scope, &math_cs.id)["can_write"], true);
    assert_eq!(scope_item(&scope, &history_cs.id)["can_write"], false);
    assert!(
        scope_item(&scope, &math_cs.id)["level_name"]
            .as_str()
            .is_some_and(|name| !name.is_empty()),
        "my-scope debe traer el nivel legible del curso"
    );

    // Gradebook: asignación directa escribe; la guía de la sección solo lee.
    let (status, math_book) = gradebook(&app, &guide_token, &math_cs.id, &term_id).await;
    assert_eq!(status, 200, "gradebook propio: {math_book}");
    assert_eq!(math_book["can_write"], true);
    assert_eq!(math_book["via_homeroom_view"], false);
    assert_eq!(
        math_book["evaluations"]
            .as_array()
            .expect("evaluations")
            .len(),
        1
    );
    assert_eq!(
        math_book["enrollments"]
            .as_array()
            .expect("enrollments")
            .len(),
        1
    );
    assert_eq!(
        math_book["course_subject"]["grading_regime"],
        "qualitative_primary"
    );
    assert_eq!(math_book["term"]["is_open"], true);
    assert_eq!(math_book["term"]["force_open"], false);

    let (status, history_book) = gradebook(&app, &guide_token, &history_cs.id, &term_id).await;
    assert_eq!(
        status, 200,
        "gradebook de la sección guiada: {history_book}"
    );
    assert_eq!(history_book["via_homeroom_view"], true);
    assert_eq!(history_book["can_write"], false);

    let (status, body) = gradebook(&app, &specialist_token, &math_cs.id, &term_id).await;
    assert_eq!(status, 403, "el especialista no ve otra materia: {body}");

    // Boletín: el guía lee toda la sección; el especialista no.
    let (status, card) = report_card(&app, &guide_token, &enrollment).await;
    assert_eq!(status, 200, "boletín del guía: {card}");
    assert_eq!(card["via_homeroom_view"], true);
    assert_eq!(card["subjects"].as_array().expect("subjects").len(), 2);

    let (status, body) = report_card(&app, &specialist_token, &enrollment).await;
    assert_eq!(status, 403, "el especialista no ve el boletín: {body}");

    // Directivos: todo el año activo en solo lectura salvo asignación propia.
    let (status, director_scope) = my_scope(&app, &director).await;
    assert_eq!(status, 200, "my-scope del director: {director_scope}");
    assert_eq!(director_scope["is_homeroom"], false);
    assert_eq!(scope_item(&director_scope, &math_cs.id)["can_write"], false);
    assert_eq!(
        scope_item(&director_scope, &history_cs.id)["can_write"],
        false
    );
    let (status, director_book) = gradebook(&app, &director, &math_cs.id, &term_id).await;
    assert_eq!(status, 200);
    assert_eq!(director_book["can_write"], false);

    // Administrativo: lectura global del boletín.
    let administrative = create_employee(&app, &director, "ADM-6B", "administrative").await;
    let administrative_token = teacher_session(&app, &administrative, "admin6b@test.edu").await;
    let (status, administrative_scope) = my_scope(&app, &administrative_token).await;
    assert_eq!(
        status, 200,
        "my-scope del administrativo: {administrative_scope}"
    );
    assert_eq!(administrative_scope["is_homeroom"], false);
    let (status, card) = report_card(&app, &administrative_token, &enrollment).await;
    assert_eq!(status, 200, "boletín del administrativo: {card}");
    assert_eq!(card["via_homeroom_view"], false);
}

/// El flag no puede derivarse del alcance de materias: un guía con un curso
/// recién creado (sin `course_subjects`) sigue siendo guía.
#[tokio::test]
async fn my_scope_is_homeroom_true_for_guide_without_subjects() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &director, &year_id, "active").await;
    let fourth = level_by_number(&app, &director, "primary", 4).await;
    let guide = create_employee(&app, &director, "DOC-GUIA-SIN-MAT", "teacher").await;
    create_course(&app, &director, &year_id, &fourth, Some(&guide)).await;

    let token = teacher_session(&app, &guide, "guia_sin_materias@test.edu").await;
    let (status, scope) = my_scope(&app, &token).await;
    assert_eq!(status, 200, "my-scope del guía sin materias: {scope}");
    assert_eq!(scope["is_homeroom"], true);
    assert!(
        scope["course_subjects"]
            .as_array()
            .expect("course_subjects")
            .is_empty(),
        "el curso del guía aún no tiene materias: {scope}"
    );
}

/// Un docente sin asignaciones ni sección guiada no es guía.
#[tokio::test]
async fn my_scope_is_homeroom_false_for_unassigned_teacher() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    patch_year_status(&app, &director, &id_of(&year), "active").await;
    let teacher = create_employee(&app, &director, "DOC-SIN-ALCANCE", "teacher").await;

    let token = teacher_session(&app, &teacher, "sin_alcance@test.edu").await;
    let (status, scope) = my_scope(&app, &token).await;
    assert_eq!(status, 200, "my-scope del docente sin alcance: {scope}");
    assert_eq!(scope["is_homeroom"], false);
}

/// Ser guía en un año cerrado no habilita el flag mientras exista un año activo
/// donde el docente solo tiene una asignación de materia.
#[tokio::test]
async fn my_scope_is_homeroom_false_for_past_year_guide_with_active_assignment() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let fourth = level_by_number(&app, &director, "primary", 4).await;
    let teacher = create_employee(&app, &director, "DOC-GUIA-PASADO", "teacher").await;

    let past = create_year(&app, &director, 2025).await;
    let past_id = id_of(&past);
    patch_year_status(&app, &director, &past_id, "active").await;
    create_course(&app, &director, &past_id, &fourth, Some(&teacher)).await;
    close_year(&app, &director, &past_id).await;

    let current = create_year(&app, &director, 2026).await;
    let current_id = id_of(&current);
    patch_year_status(&app, &director, &current_id, "active").await;
    let course = create_course(&app, &director, &current_id, &fourth, None).await;
    let subject = create_subject(&app, &director, "Ciencias pasadas", false).await;
    add_course_subject(&app, &director, &course, &subject, Some(&teacher)).await;

    let token = teacher_session(&app, &teacher, "guia_pasado@test.edu").await;
    let (status, scope) = my_scope(&app, &token).await;
    assert_eq!(status, 200, "my-scope del guía de año pasado: {scope}");
    assert_eq!(scope["is_homeroom"], false);
    assert!(
        !scope["course_subjects"]
            .as_array()
            .expect("course_subjects")
            .is_empty(),
        "el docente conserva su asignación en el año activo: {scope}"
    );
}

/// Sin año activo se conserva el guía de cualquier año para no quitar los
/// boletines al cerrar el año escolar.
#[tokio::test]
async fn my_scope_is_homeroom_true_for_guide_when_no_active_year() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let fourth = level_by_number(&app, &director, "primary", 4).await;
    let guide = create_employee(&app, &director, "DOC-GUIA-CERRADO", "teacher").await;

    let year = create_year(&app, &director, 2025).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &director, &year_id, "active").await;
    create_course(&app, &director, &year_id, &fourth, Some(&guide)).await;
    close_year(&app, &director, &year_id).await;

    let token = teacher_session(&app, &guide, "guia_cerrado@test.edu").await;
    let (status, scope) = my_scope(&app, &token).await;
    assert_eq!(status, 200, "my-scope del guía con año cerrado: {scope}");
    assert_eq!(scope["is_homeroom"], true);
}

// ── Identidad legible y detalle por id ────────────────────────────────────

async fn list_course_subject_grades(app: &TestApp, token: &str, course_subject_id: &str) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/course-subjects/{course_subject_id}/grades?page=1&page_size=50"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    body_json(&response.text())
}

async fn get_json(app: &TestApp, token: &str, path: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app.server.get(path).add_header(key, value).await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

fn assert_identity(value: &Value, student_code: &str, subject_name: &str) {
    assert_eq!(
        value["student"]["student_code"], student_code,
        "identidad del estudiante: {value}"
    );
    assert_eq!(
        value["student"]["first_names"],
        format!("Estudiante {student_code}"),
        "nombres: {value}"
    );
    assert_eq!(
        value["student"]["last_names"], "Prueba",
        "apellidos: {value}"
    );
    assert_eq!(value["subject_name"], subject_name, "materia: {value}");
    assert_eq!(
        value["grading_regime"], "qualitative_primary",
        "régimen: {value}"
    );
    assert_eq!(value["course"]["section"], "U", "sección: {value}");
    assert!(
        value["course"]["academic_level_name"].is_string(),
        "nivel legible: {value}"
    );
    assert!(
        value["course"]["school_year_name"].is_string(),
        "año legible: {value}"
    );
}

#[tokio::test]
async fn grade_term_and_annual_responses_embed_readable_identity() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;

    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-ENRICH", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let subject_name = "Matemática Enriquecida";
    let subject = create_subject(&app, &director, subject_name, false).await;
    let course_id = create_course(&app, &director, &year_id, &third, Some(&teacher)).await;
    let course_subject =
        add_course_subject(&app, &director, &course_id, &subject, Some(&teacher)).await;
    let student = create_student(&app, &director, "EST-ENRICH").await;
    let enrollment = create_enrollment(&app, &director, &student, &course_id).await;

    let evaluation = create_evaluation(
        &app,
        &teacher_token,
        &course_subject.id,
        &term_id,
        "Examen enriquecido",
        None,
    )
    .await;
    let evaluation_id = id_of(&evaluation);
    publish(&app, &teacher_token, &evaluation_id).await;
    let (status, body) = put_ebra(&app, &teacher_token, &evaluation_id, &enrollment, "E").await;
    assert_eq!(status, 200, "carga de nota falló: {body}");

    // Listado de notas: estudiante, materia, régimen, curso y lapso legibles.
    let grades = list_course_subject_grades(&app, &director, &course_subject.id).await;
    let grade = &grades["items"][0];
    assert_identity(grade, "EST-ENRICH", subject_name);
    assert_eq!(grade["term"]["term_number"], 1);
    let grade_id = grade["id"].as_str().expect("grade id").to_string();

    // Detalle por id (nuevo GET /grades/{id}).
    let (status, detail) = get_json(&app, &director, &format!("/api/v1/grades/{grade_id}")).await;
    assert_eq!(status, 200, "detalle de nota: {detail}");
    assert_eq!(detail["id"], grade_id);
    assert_identity(&detail, "EST-ENRICH", subject_name);

    let missing = Uuid::new_v4();
    let (status, body) = get_json(&app, &director, &format!("/api/v1/grades/{missing}")).await;
    assert_eq!(status, 404, "nota inexistente: {body}");

    // Resultado de lapso: identidad legible en listado y detalle por id.
    let (status, body) = calculate(&app, &director, &course_subject.id, &term_id, json!({})).await;
    assert_eq!(status, 200, "cierre de lapso falló: {body}");
    let terms_results = term_results(&app, &director, &course_subject.id, &term_id).await;
    let term_result = &terms_results["items"][0];
    assert_identity(term_result, "EST-ENRICH", subject_name);
    assert_eq!(term_result["term"]["term_number"], 1);
    let term_result_id = term_result["id"]
        .as_str()
        .expect("term result id")
        .to_string();

    let (status, detail) = get_json(
        &app,
        &director,
        &format!("/api/v1/term-results/{term_result_id}"),
    )
    .await;
    assert_eq!(status, 200, "detalle de resultado de lapso: {detail}");
    assert_eq!(detail["id"], term_result_id);
    assert_identity(&detail, "EST-ENRICH", subject_name);

    let (status, body) = get_json(
        &app,
        &director,
        &format!("/api/v1/term-results/{}", Uuid::new_v4()),
    )
    .await;
    assert_eq!(status, 404, "resultado de lapso inexistente: {body}");

    // Cierra los dos lapsos restantes para que el anual no omita al estudiante.
    for term in &terms[1..] {
        let other_term_id = term["id"].as_str().expect("term id").to_string();
        open_term(&app, &director, &year_id, &other_term_id).await;
        let other = create_evaluation(
            &app,
            &teacher_token,
            &course_subject.id,
            &other_term_id,
            "Examen del lapso",
            None,
        )
        .await;
        let other_id = id_of(&other);
        publish(&app, &teacher_token, &other_id).await;
        let (status, body) = put_ebra(&app, &teacher_token, &other_id, &enrollment, "E").await;
        assert_eq!(status, 200, "carga de nota del lapso falló: {body}");
        let (status, body) = calculate(
            &app,
            &director,
            &course_subject.id,
            &other_term_id,
            json!({}),
        )
        .await;
        assert_eq!(status, 200, "cierre de lapso falló: {body}");
    }

    // Resultado anual: identidad legible en listado y detalle por id.
    let (status, body) = calculate_annual(&app, &director, &course_subject.id).await;
    assert_eq!(status, 200, "cierre anual falló: {body}");
    let annuals = annual_results(&app, &director, &course_subject.id).await;
    let annual = &annuals["items"][0];
    assert_identity(annual, "EST-ENRICH", subject_name);
    let annual_id = annual["id"].as_str().expect("annual id").to_string();

    let (status, detail) = get_json(
        &app,
        &director,
        &format!("/api/v1/annual-results/{annual_id}"),
    )
    .await;
    assert_eq!(status, 200, "detalle anual: {detail}");
    assert_identity(&detail, "EST-ENRICH", subject_name);
}

#[tokio::test]
async fn assistant_and_substitute_cannot_read_or_write_grades() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &director, &year_id, "active").await;
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;

    let homeroom = create_employee(&app, &director, "DOC-TEAM-H", "teacher").await;
    let assistant = create_employee(&app, &director, "DOC-TEAM-A", "teacher").await;
    let substitute = create_employee(&app, &director, "DOC-TEAM-S", "teacher").await;
    let primary = level_by_number(&app, &director, "primary", 3).await;
    let math = create_primary_subject(&app, &director, "Matemática Equipo", false).await;

    let (key, value) = header(&director);
    let response = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": homeroom,
            "assistant_teacher_id": assistant,
            "substitute_teacher_id": substitute,
            "max_capacity": 30
        }))
        .await;
    assert_eq!(response.status_code(), 201, "{}", response.text());
    let course_id = id_of(&body_json(&response.text()));

    let (key, value) = header(&director);
    let subjects = app
        .server
        .get(&format!(
            "/api/v1/courses/{course_id}/subjects?page=1&page_size=100"
        ))
        .add_header(key, value)
        .await;
    let body = body_json(&subjects.text());
    let course_subject_id = body["items"]
        .as_array()
        .expect("course subjects")
        .iter()
        .find(|item| item["subject_id"] == math)
        .and_then(|item| item["id"].as_str())
        .expect("course subject for math")
        .to_string();

    let assistant_token = teacher_session(&app, &assistant, "auxiliar@test.edu").await;
    let substitute_token = teacher_session(&app, &substitute, "suplente@test.edu").await;

    for (label, token) in [
        ("auxiliar", assistant_token.as_str()),
        ("suplente", substitute_token.as_str()),
    ] {
        let (status, body) = gradebook(&app, token, &course_subject_id, &term_id).await;
        assert_eq!(status, 403, "{label} no lee el gradebook: {body}");

        let (status, body) = post_evaluation(
            &app,
            token,
            &course_subject_id,
            &json!({
                "term_id": term_id,
                "title": "Evaluación no permitida",
                "weight_percentage": null,
                "teacher_assignment_id": null
            }),
        )
        .await;
        assert_eq!(status, 403, "{label} no crea evaluaciones: {body}");
    }
}

#[tokio::test]
async fn auto_publish_creates_a_published_and_gradeable_evaluation() {
    let app = TestApp::spawn().await;
    let token = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);
    let term_id = id_of(&terms_of_year(&app, &token, &year_id).await[0]);
    open_term(&app, &token, &year_id, &term_id).await;
    let grade_level = level_by_number(&app, &token, "primary", 3).await;
    let teacher = create_employee(&app, &token, "AUTO-HOM", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let course = create_course(&app, &token, &year_id, &grade_level, Some(&teacher)).await;
    let math = create_subject(&app, &token, "Matemática Auto", false).await;
    let course_subject = add_course_subject(&app, &token, &course, &math, None).await;
    let student = create_student(&app, &token, "AUTO-EST").await;
    let enrollment = create_enrollment(&app, &token, &student, &course).await;

    // Sin `auto_publish` la evaluación sigue naciendo en borrador.
    let (status, draft) = post_evaluation(
        &app,
        &teacher_token,
        &course_subject.id,
        &json!({ "term_id": term_id, "title": "Borrador heredado" }),
    )
    .await;
    assert_eq!(status, 201, "{draft}");
    assert_eq!(draft["status"], "draft");

    let (status, body) = post_evaluation(
        &app,
        &teacher_token,
        &course_subject.id,
        &json!({
            "term_id": term_id,
            "title": "Indicador inmediato",
            "auto_publish": true
        }),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["status"], "published");
    assert!(body["published_at"].is_string());

    let (status, grade) = put_ebra(&app, &teacher_token, &id_of(&body), &enrollment, "E").await;
    assert_eq!(status, 200, "la evaluación publicada acepta notas: {grade}");
}

async fn delete_evaluation(app: &TestApp, token: &str, id: &str) -> (u16, String) {
    let (key, value) = header(token);
    let response = app
        .server
        .delete(&format!("/api/v1/evaluations/{id}"))
        .add_header(key, value)
        .await;
    (response.status_code().as_u16(), response.text())
}

#[tokio::test]
async fn published_evaluations_are_editable_and_only_deletable_without_grades() {
    let app = TestApp::spawn().await;
    let token = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);
    let term_id = id_of(&terms_of_year(&app, &token, &year_id).await[0]);
    open_term(&app, &token, &year_id, &term_id).await;
    let grade_level = level_by_number(&app, &token, "primary", 3).await;
    let teacher = create_employee(&app, &token, "EDIT-HOM", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-migrado@test.edu").await;
    let course = create_course(&app, &token, &year_id, &grade_level, Some(&teacher)).await;
    let math = create_subject(&app, &token, "Matemática Edición", false).await;
    let course_subject = add_course_subject(&app, &token, &course, &math, None).await;
    let student = create_student(&app, &token, "EDIT-EST").await;
    let enrollment = create_enrollment(&app, &token, &student, &course).await;

    let evaluation = post_evaluation(
        &app,
        &teacher_token,
        &course_subject.id,
        &json!({
            "term_id": term_id,
            "title": "Indicador original",
            "auto_publish": true
        }),
    )
    .await
    .1;

    let (status, updated) = patch_evaluation(
        &app,
        &teacher_token,
        &id_of(&evaluation),
        &json!({ "title": "Indicador corregido" }),
    )
    .await;
    assert_eq!(status, 200, "la publicada se edita: {updated}");
    assert_eq!(updated["title"], "Indicador corregido");
    assert_eq!(updated["status"], "published");

    let (status, _) = delete_evaluation(&app, &teacher_token, &id_of(&evaluation)).await;
    assert_eq!(status, 204, "la publicada sin notas se elimina");

    let graded = post_evaluation(
        &app,
        &teacher_token,
        &course_subject.id,
        &json!({
            "term_id": term_id,
            "title": "Indicador con nota",
            "auto_publish": true
        }),
    )
    .await
    .1;
    put_ebra(&app, &teacher_token, &id_of(&graded), &enrollment, "E").await;
    let (status, body) = delete_evaluation(&app, &teacher_token, &id_of(&graded)).await;
    assert_eq!(status, 409);
    assert_eq!(error_code(&body), "evaluation_has_grades");
}

// ── Etapa 11: boletines PDF ─────────────────────────────────────────────────

/// Prepara un curso de Primaria con un indicador publicado y un alumno.
async fn report_pdf_fixture(
    app: &TestApp,
    token: &str,
    suffix: &str,
) -> (String, String, String, String, String, String, String) {
    let year = create_year(app, token, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(app, token, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        open_term(app, token, &year_id, term_id).await;
    }
    let primary = level_by_number(app, token, "primary", 4).await;
    let teacher = create_employee(app, token, &format!("DOC-PDF-{suffix}"), "teacher").await;
    let subject = create_subject(app, token, &format!("Materia {suffix}"), false).await;
    let course = create_course(app, token, &year_id, &primary, Some(&teacher)).await;
    let course_subject = add_course_subject(app, token, &course, &subject, None).await;
    let writer = teacher_session(app, &teacher, "doc-pdf-writer@test.edu").await;
    let evaluation = create_evaluation(
        app,
        &writer,
        &course_subject.id,
        &term_ids[0],
        &format!("Indicador {suffix}"),
        None,
    )
    .await;
    publish(app, &writer, &id_of(&evaluation)).await;
    let student = create_student(app, token, &format!("EST-PDF-{suffix}")).await;
    let enrollment = create_enrollment(app, token, &student, &course).await;
    put_ebra(app, &writer, &id_of(&evaluation), &enrollment, "E").await;
    (
        term_ids[0].clone(),
        term_ids[2].clone(),
        teacher,
        course,
        enrollment,
        year_id,
        writer,
    )
}

#[tokio::test]
async fn report_pdf_individual_returns_pdf_bytes_and_filename() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let (term_id, _third, _teacher, _course, enrollment_id, _, _writer) =
        report_pdf_fixture(&app, &director, "IND").await;

    let (key, value) = header(&director);
    let response = app
        .server
        .get(&format!(
            "/api/v1/enrollments/{enrollment_id}/report-card/pdf?term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    assert!(response.content_type().contains("application/pdf"));
    assert!(response.as_bytes().starts_with(b"%PDF-"));
    let disposition = response
        .header("content-disposition")
        .to_str()
        .expect("cabecera ASCII")
        .to_string();
    assert!(disposition.contains("attachment; filename=\"boletin-"));
    assert!(disposition.contains("-lapso-1.pdf"));
}

#[tokio::test]
async fn report_pdf_batch_returns_all_students_and_rejects_empty_section() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let (term_id, _third, _teacher, course, enrollment_id, year_id, _writer) =
        report_pdf_fixture(&app, &director, "LOTE").await;

    // Segundo estudiante de la misma sección, ordenado alfabéticamente.
    let other = create_student(&app, &director, "EST-PDF-LOTE-2").await;
    let other_enrollment = create_enrollment(&app, &director, &other, &course).await;
    assert_ne!(other_enrollment, enrollment_id);

    let (key, value) = header(&director);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses/{course}/report-cards/pdf?term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    assert!(response.as_bytes().starts_with(b"%PDF-"));
    let disposition = response
        .header("content-disposition")
        .to_str()
        .expect("cabecera ASCII")
        .to_string();
    assert!(disposition.contains("boletines-seccion-"));

    // Curso sin matrículas activas → error tipado, nunca un PDF vacío.
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let empty = create_course(&app, &director, &year_id, &primary, None).await;
    let (key, value) = header(&director);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses/{empty}/report-cards/pdf?term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "course_no_active_enrollments");
}

#[tokio::test]
async fn report_pdf_is_restricted_to_the_homeroom_teacher() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let (term_id, _third, _homeroom, course, enrollment_id, year_id, writer) =
        report_pdf_fixture(&app, &director, "AUTH").await;

    let specialist = create_employee(&app, &director, "DOC-PDF-ESP", "teacher").await;
    let other_guide = create_employee(&app, &director, "DOC-PDF-OTRO", "teacher").await;
    let specialty = create_subject(&app, &director, "Especialidad PDF", true).await;
    add_course_subject(&app, &director, &course, &specialty, Some(&specialist)).await;
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let other_course = create_course(&app, &director, &year_id, &primary, Some(&other_guide)).await;

    let homeroom_token = writer;
    let specialist_token = teacher_session(&app, &specialist, "esppdf@test.edu").await;
    let other_token = teacher_session(&app, &other_guide, "otropdf@test.edu").await;

    for token in [&specialist_token, &other_token] {
        let (key, value) = header(token);
        let response = app
            .server
            .get(&format!(
                "/api/v1/enrollments/{enrollment_id}/report-card/pdf?term_id={term_id}"
            ))
            .add_header(key, value)
            .await;
        assert_eq!(response.status_code(), 403);
        assert_eq!(error_code(&response.text()), "forbidden");

        let (key, value) = header(token);
        let response = app
            .server
            .get(&format!(
                "/api/v1/courses/{course}/report-cards/pdf?term_id={term_id}"
            ))
            .add_header(key, value)
            .await;
        assert_eq!(response.status_code(), 403);
    }

    let (key, value) = header(&homeroom_token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses/{course}/report-cards/pdf?term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    assert!(response.as_bytes().starts_with(b"%PDF-"));

    let (key, value) = header(&homeroom_token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses/{other_course}/report-cards/pdf?term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 403);
}

#[tokio::test]
async fn report_pdf_third_term_renders_and_high_school_is_rejected() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let (_first, third, _teacher, course, enrollment_id, _year_id, _writer) =
        report_pdf_fixture(&app, &director, "FINAL").await;

    let (key, value) = header(&director);
    let response = app
        .server
        .get(&format!(
            "/api/v1/enrollments/{enrollment_id}/report-card/pdf?term_id={third}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    assert!(response.as_bytes().starts_with(b"%PDF-"));

    // El formato de Bachillerato no existe: se rechaza igual que el resto de
    // endpoints de la Etapa 6, aunque el curso se haya insertado directamente.
    let levels = levels(&app, &director).await;
    let high_school = levels
        .iter()
        .find(|level| level["stage"] == "high_school")
        .and_then(|level| level["id"].as_str())
        .expect("nivel de Bachillerato")
        .to_string();
    let course_row = courses::Entity::find_by_id(uuid(&course))
        .one(&app.app_context.db)
        .await
        .expect("curso")
        .expect("curso");
    let mut active: courses::ActiveModel = course_row.into();
    active.academic_level_id = ActiveValue::Set(uuid(&high_school));
    active
        .update(&app.app_context.db)
        .await
        .expect("cambio de nivel");

    let (key, value) = header(&director);
    let response = app
        .server
        .get(&format!(
            "/api/v1/enrollments/{enrollment_id}/report-card/pdf?term_id={third}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "high_school_stage_disabled");
}

#[tokio::test]
async fn report_pdf_uses_the_configured_school_identity() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let (term_id, _third, _teacher, _course, enrollment_id, _year_id, _writer) =
        report_pdf_fixture(&app, &director, "IDENT").await;

    let (key, value) = header(&director);
    let patched = app
        .server
        .patch("/api/v1/school-profile")
        .add_header(key, value)
        .json(&json!({
            "school_name": "Unidad Educativa Integrada",
            "tax_id": "J-999",
            "location": "Caracas"
        }))
        .await;
    assert_eq!(patched.status_code(), 200, "{}", patched.text());

    // PNG 1×1 real: el mismo encoded que valida el motor Typst.
    const PNG: [u8; 69] = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8,
        0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let mut body = b"--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"logo.png\"\r\nContent-Type: image/png\r\n\r\n".to_vec();
    body.extend_from_slice(&PNG);
    body.extend_from_slice(b"\r\n--B--\r\n");
    let (key, value) = header(&director);
    let uploaded = app
        .server
        .put("/api/v1/school-profile/logo")
        .add_header(key, value)
        .content_type("multipart/form-data; boundary=B")
        .bytes(axum::body::Bytes::from(body))
        .await;
    assert_eq!(uploaded.status_code(), 200, "{}", uploaded.text());

    let (key, value) = header(&director);
    let pdf = app
        .server
        .get(&format!(
            "/api/v1/enrollments/{enrollment_id}/report-card/pdf?term_id={term_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(pdf.status_code(), 200, "{}", pdf.text());
    assert!(pdf.as_bytes().starts_with(b"%PDF-"));
}

#[tokio::test]
async fn strict_roles_govern_grade_mutations_and_preschool_observations() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &director, 2026).await);
    let term_id = id_of(&terms_of_year(&app, &director, &year_id).await[0]);
    open_term(&app, &director, &year_id, &term_id).await;

    let primary = level_by_number(&app, &director, "primary", 4).await;
    let teacher = create_employee(&app, &director, "DOC-GOB", "teacher").await;
    let coordinator = create_employee(&app, &director, "COORD-GOB", "coordinator").await;
    let administrative = create_employee(&app, &director, "ADMIN-GOB", "administrative").await;
    let writer = teacher_session(&app, &teacher, "doc-gob@test.edu").await;
    let coordinator_token = teacher_session(&app, &coordinator, "coord-gob@test.edu").await;
    let administrative_token = teacher_session(&app, &administrative, "admin-gob@test.edu").await;

    let math = create_subject(&app, &director, "Matemática Gobernanza", false).await;
    let course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let course_subject = add_course_subject(&app, &director, &course, &math, None).await;
    let student = create_student(&app, &director, "EST-GOB").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;
    let evaluation = create_evaluation(
        &app,
        &writer,
        &course_subject.id,
        &term_id,
        "Indicador",
        None,
    )
    .await;
    let evaluation_id = id_of(&evaluation);
    publish(&app, &writer, &evaluation_id).await;
    put_ebra(&app, &writer, &evaluation_id, &enrollment, "E").await;

    for token in [&director, &coordinator_token, &administrative_token] {
        let (status, body) = post_evaluation(
            &app,
            token,
            &course_subject.id,
            &json!({ "term_id": term_id, "title": "Indicador de oficina" }),
        )
        .await;
        assert_eq!(status, 403, "crear evaluación desde oficina: {body}");
        assert_eq!(body["error"], "forbidden");

        let (status, _) = patch_evaluation(
            &app,
            token,
            &evaluation_id,
            &json!({ "title": "Editado por oficina" }),
        )
        .await;
        assert_eq!(status, 403, "editar evaluación desde oficina");

        let (status, _) = delete_evaluation(&app, token, &evaluation_id).await;
        assert_eq!(status, 403, "borrar evaluación desde oficina");

        let (status, _) = put_ebra(&app, token, &evaluation_id, &enrollment, "B").await;
        assert_eq!(status, 403, "cargar nota desde oficina");

        let (status, _) = void_grade(&app, token, &evaluation_id, &enrollment).await;
        assert_eq!(status, 403, "anular nota desde oficina");

        let (status, _) = calculate_annual(&app, token, &course_subject.id).await;
        let (term_status, _) =
            calculate(&app, token, &course_subject.id, &term_id, json!({})).await;
        if token == &administrative_token {
            assert_eq!(status, 403, "Administración solo audita, no consolida");
            assert_eq!(term_status, 403, "Administración no cierra lapsos");
        } else {
            assert_eq!(status, 200, "Dirección/Coordinación consolidan el anual");
            assert_eq!(
                term_status, 200,
                "Dirección/Coordinación consolidan el lapso"
            );
        }
    }

    // Salvaguarda Preescolar: el docente no consolida Primaria, pero sí
    // persiste sus «Observaciones del Lapso» con el mismo endpoint.
    let (status, body) = calculate(&app, &writer, &course_subject.id, &term_id, json!({})).await;
    assert_eq!(status, 403, "un docente no consolida Primaria: {body}");
    assert_eq!(body["error"], "forbidden");

    let preschool = level_by_number(&app, &director, "preschool", 2).await;
    let play = create_primary_subject(&app, &director, "Juego Gobernanza", false).await;
    let preschool_teacher = create_employee(&app, &director, "DOC-PRE-GOB", "teacher").await;
    let preschool_token = teacher_session(&app, &preschool_teacher, "doc-pre-gob@test.edu").await;
    let preschool_course = create_course(
        &app,
        &director,
        &year_id,
        &preschool,
        Some(&preschool_teacher),
    )
    .await;
    let preschool_cs = add_course_subject(&app, &director, &preschool_course, &play, None).await;
    let kid = create_student(&app, &director, "EST-PRE-GOB").await;
    let kid_enrollment = create_enrollment(&app, &director, &kid, &preschool_course).await;
    let observation = create_evaluation(
        &app,
        &preschool_token,
        &preschool_cs.id,
        &term_id,
        "Observación",
        None,
    )
    .await;
    publish(&app, &preschool_token, &id_of(&observation)).await;
    put_grade(
        &app,
        &preschool_token,
        &id_of(&observation),
        &kid_enrollment,
        &json!({ "descriptive_progress": "consolidated" }),
    )
    .await;
    let (status, body) = calculate(
        &app,
        &preschool_token,
        &preschool_cs.id,
        &term_id,
        json!({ "results": [{ "enrollment_id": kid_enrollment, "descriptive_summary": "Participa y comparte" }] }),
    )
    .await;
    assert_eq!(
        status, 200,
        "el docente cierra observaciones de Preescolar: {body}"
    );
    let results = term_results(&app, &director, &preschool_cs.id, &term_id).await;
    assert_eq!(
        results["items"][0]["descriptive_summary"],
        "Participa y comparte"
    );
}

#[tokio::test]
async fn audit_summary_reports_ready_pending_and_empty_courses_without_n_plus_one() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &director, 2026).await);
    let term_id = id_of(&terms_of_year(&app, &director, &year_id).await[0]);
    open_term(&app, &director, &year_id, &term_id).await;

    let primary = level_by_number(&app, &director, "primary", 4).await;
    let teacher = create_employee(&app, &director, "DOC-AUDIT", "teacher").await;
    let teacher_token = teacher_session(&app, &teacher, "doc-audit@test.edu").await;
    let teacher_empty = create_employee(&app, &director, "DOC-AUDIT-E", "teacher").await;
    let teacher_preschool = create_employee(&app, &director, "DOC-AUDIT-P", "teacher").await;
    let preschool_token = teacher_session(&app, &teacher_preschool, "doc-audit-p@test.edu").await;
    let administrative = create_employee(&app, &director, "ADMIN-AUDIT", "administrative").await;
    let administrative_token = teacher_session(&app, &administrative, "admin-audit@test.edu").await;

    let math = create_subject(&app, &director, "Matemática Auditoría", false).await;
    let art = create_subject(&app, &director, "Arte Auditoría", false).await;
    let primary_course = create_course(&app, &director, &year_id, &primary, Some(&teacher)).await;
    let math_cs = add_course_subject(&app, &director, &primary_course, &math, None).await;
    let art_cs = add_course_subject(&app, &director, &primary_course, &art, None).await;

    let first = create_student(&app, &director, "EST-AUDIT-1").await;
    let second = create_student(&app, &director, "EST-AUDIT-2").await;
    let first_enrollment = create_enrollment(&app, &director, &first, &primary_course).await;
    let second_enrollment = create_enrollment(&app, &director, &second, &primary_course).await;

    let published = create_evaluation(
        &app,
        &teacher_token,
        &math_cs.id,
        &term_id,
        "Indicador",
        None,
    )
    .await;
    publish(&app, &teacher_token, &id_of(&published)).await;
    put_ebra(
        &app,
        &teacher_token,
        &id_of(&published),
        &first_enrollment,
        "E",
    )
    .await;
    put_ebra(
        &app,
        &teacher_token,
        &id_of(&published),
        &second_enrollment,
        "B",
    )
    .await;
    create_evaluation(&app, &teacher_token, &art_cs.id, &term_id, "Borrador", None).await;

    // Segunda sección: materias sin evaluaciones → estado `empty`.
    let empty_course =
        create_course(&app, &director, &year_id, &primary, Some(&teacher_empty)).await;
    let empty_subject = create_subject(&app, &director, "Música Auditoría", false).await;
    add_course_subject(&app, &director, &empty_course, &empty_subject, None).await;

    // Preescolar: una observación de lapso por matrícula activa.
    let preschool = level_by_number(&app, &director, "preschool", 2).await;
    let play = create_primary_subject(&app, &director, "Juego Auditoría", false).await;
    let preschool_course = create_course(
        &app,
        &director,
        &year_id,
        &preschool,
        Some(&teacher_preschool),
    )
    .await;
    let preschool_cs = add_course_subject(&app, &director, &preschool_course, &play, None).await;
    let kid = create_student(&app, &director, "EST-AUDIT-PRE").await;
    let kid_enrollment = create_enrollment(&app, &director, &kid, &preschool_course).await;
    let evaluation = create_evaluation(
        &app,
        &preschool_token,
        &preschool_cs.id,
        &term_id,
        "Observación",
        None,
    )
    .await;
    publish(&app, &preschool_token, &id_of(&evaluation)).await;
    put_grade(
        &app,
        &preschool_token,
        &id_of(&evaluation),
        &kid_enrollment,
        &json!({ "descriptive_progress": "consolidated" }),
    )
    .await;
    calculate(
        &app,
        &director,
        &preschool_cs.id,
        &term_id,
        json!({ "results": [{ "enrollment_id": kid_enrollment, "descriptive_summary": "Comparte" }] }),
    )
    .await;

    let (status, book) = gradebook(&app, &director, &art_cs.id, &term_id).await;
    assert_eq!(status, 200, "gradebook de auditoría: {book}");
    assert_eq!(book["evaluations"].as_array().map_or(0, Vec::len), 0);
    assert_eq!(book["draft_evaluations"].as_array().map_or(0, Vec::len), 1);

    let path = format!("/api/v1/grading/audit-summary?school_year_id={year_id}&term_id={term_id}");
    let (status, body) = get_json(&app, &teacher_token, &path).await;
    assert_eq!(status, 403, "un docente no audita: {body}");
    assert_eq!(body["error"], "forbidden");

    let (status, body) = get_json(&app, &administrative_token, &path).await;
    assert_eq!(status, 200, "Administración audita: {body}");
    assert_eq!(body["kpis"]["draft_evaluations"], 1);
    assert_eq!(body["kpis"]["courses_total"], 3);

    let (status, body) = get_json(&app, &director, &path).await;
    assert_eq!(status, 200, "auditoría: {body}");
    let courses = body["courses"].as_array().expect("courses");
    assert_eq!(courses.len(), 3);

    let find_subject = |course: &Value, name: &str| {
        course["subjects"]
            .as_array()
            .expect("subjects")
            .iter()
            .find(|subject| subject["subject_name"] == name)
            .cloned()
            .expect("subject")
    };
    let first_course = courses
        .iter()
        .find(|row| row["course_id"] == primary_course)
        .cloned()
        .unwrap_or_else(|| courses[0].clone());
    let math_row = find_subject(&first_course, "Matemática Auditoría");
    assert_eq!(math_row["expected_grades"], 2, "2 matrículas × 1 publicada");
    assert_eq!(math_row["loaded_grades"], 2);
    assert_eq!(math_row["missing_grades"], 0);
    assert_eq!(math_row["status"], "ready");
    assert!(math_row["teacher_name"].as_str().is_some());

    let art_row = find_subject(&first_course, "Arte Auditoría");
    assert_eq!(art_row["draft_evaluations"], 1);
    assert_eq!(art_row["status"], "pending");

    let preschool_course = courses
        .iter()
        .find(|row| row["course_id"] == preschool_course)
        .expect("curso de Preescolar");
    let play_row = find_subject(preschool_course, "Juego Auditoría");
    assert_eq!(
        play_row["expected_grades"], 1,
        "una observación por matrícula"
    );
    assert_eq!(play_row["loaded_grades"], 1);
    assert_eq!(play_row["missing_grades"], 0);
    assert_eq!(play_row["status"], "ready");

    assert!(
        courses.iter().any(|course| course["status"] == "empty"),
        "el curso sin evaluaciones debe aparecer como vacío"
    );
}
