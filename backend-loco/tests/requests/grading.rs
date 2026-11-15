//! Tests HTTP de calificaciones (Fase 6a): evaluaciones, notas por régimen,
//! anulación, cierre de lapso y `TeacherScope` completo.
//!
//! Cubre los 7 escenarios de integración acordados para la fase.

use axum::http::{HeaderName, HeaderValue};
use sea_orm::{ActiveModelTrait, ActiveValue};
use serde_json::{Value, json};
use stellaria_core::models::users::{self, RegisterParams};
use uuid::Uuid;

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

fn uuid(raw: &str) -> Uuid {
    Uuid::parse_str(raw).expect("valid uuid")
}

fn header(token: &str) -> (HeaderName, HeaderValue) {
    prepare_data::auth_header(token)
}

async fn director_session(app: &TestApp) -> String {
    prepare_data::init_user_login(app).await.token
}

/// Crea un usuario vinculado a un empleado y devuelve su token.
async fn teacher_session(app: &TestApp, employee_id: &str, email: &str) -> String {
    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: format!("u_{}", email.split('@').next().unwrap_or("docente")),
            email: email.to_string(),
            password: prepare_data::USER_PASSWORD.to_string(),
        },
    )
    .await
    .expect("teacher user should be created");
    let mut active: users::ActiveModel = user.into();
    active.employee_id = ActiveValue::Set(Some(uuid(employee_id)));
    active
        .update(&app.app_context.db)
        .await
        .expect("user should be linked to the employee");
    prepare_data::login(app, email, prepare_data::USER_PASSWORD)
        .await
        .token
}

// ── Fixtures de calendario y estructura ────────────────────────────────────

async fn create_year(app: &TestApp, token: &str, year_start: i32) -> Value {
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

async fn patch_year_status(app: &TestApp, token: &str, year_id: &str, status: &str) {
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

async fn terms_of_year(app: &TestApp, token: &str, year_id: &str) -> Vec<Value> {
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

async fn patch_term(app: &TestApp, token: &str, year_id: &str, term_id: &str, payload: Value) {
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

async fn open_term(app: &TestApp, token: &str, year_id: &str, term_id: &str) {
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

async fn level_by_number(app: &TestApp, token: &str, stage: &str, level_number: i64) -> String {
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

async fn create_subject(app: &TestApp, token: &str, name: &str, is_specialty: bool) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        .json(&json!({ "name": name, "is_specialty": is_specialty }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create subject failed ({status}): {body}");
    id_of(&body_json(&body))
}

#[allow(clippy::too_many_arguments)]
async fn create_course(
    app: &TestApp,
    token: &str,
    year_id: &str,
    level_id: &str,
    section: &str,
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
            "section": section,
            "homeroom_teacher_id": homeroom_teacher_id,
            "max_capacity": 30
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create course failed ({status}): {body}");
    id_of(&body_json(&body))
}

async fn create_employee(app: &TestApp, token: &str, code: &str, employee_type: &str) -> String {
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

async fn create_student(app: &TestApp, token: &str, code: &str) -> String {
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

async fn create_enrollment(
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

async fn active_assignment_id(app: &TestApp, token: &str, course_subject_id: &str) -> String {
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

struct CourseSubject {
    id: String,
    _assignment_id: String,
}

async fn add_course_subject(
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

async fn create_evaluation(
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

async fn publish(app: &TestApp, token: &str, evaluation_id: &str) {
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

async fn put_quantitative(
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

async fn put_ebra(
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

async fn calculate(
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
    let course = create_course(&app, &director, &year_id, &third, "A", None).await;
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
    let second_term = term[1]["id"].as_str().expect("term id").to_string();
    open_term(&app, &director, &year_id, &term_id).await;
    open_term(&app, &director, &year_id, &second_term).await;

    let teacher = create_employee(&app, &director, "DOC-REG", "teacher").await;

    // ── Primaria: EBRA ────────────────────────────────────────────────────
    let primary = level_by_number(&app, &director, "primary", 3).await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let primary_course =
        create_course(&app, &director, &year_id, &primary, "A", Some(&teacher)).await;
    let primary_cs = add_course_subject(&app, &director, &primary_course, &math, None).await;
    let primary_eval = create_evaluation(
        &app,
        &director,
        &primary_cs.id,
        &term_id,
        "Indicador 1",
        None,
    )
    .await;
    publish(&app, &director, &id_of(&primary_eval)).await;
    let student = create_student(&app, &director, "EST-REG-1").await;
    let primary_enrollment = create_enrollment(&app, &director, &student, &primary_course).await;

    let (status, body) = put_quantitative(
        &app,
        &director,
        &id_of(&primary_eval),
        &primary_enrollment,
        15.0,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "grade_regime_mismatch");

    let (status, body) = put_ebra(
        &app,
        &director,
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
        &director,
        &id_of(&primary_eval),
        &primary_enrollment,
        "F",
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    // ── Preescolar: descriptivo ───────────────────────────────────────────
    let preschool = level_by_number(&app, &director, "preschool", 2).await;
    let play = create_subject(&app, &director, "Juego", false).await;
    let preschool_course =
        create_course(&app, &director, &year_id, &preschool, "A", Some(&teacher)).await;
    let preschool_cs = add_course_subject(&app, &director, &preschool_course, &play, None).await;
    let preschool_eval = create_evaluation(
        &app,
        &director,
        &preschool_cs.id,
        &term_id,
        "Observación",
        None,
    )
    .await;
    publish(&app, &director, &id_of(&preschool_eval)).await;
    let kid = create_student(&app, &director, "EST-REG-2").await;
    let preschool_enrollment = create_enrollment(&app, &director, &kid, &preschool_course).await;

    let (status, body) = put_quantitative(
        &app,
        &director,
        &id_of(&preschool_eval),
        &preschool_enrollment,
        15.0,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "grade_regime_mismatch");

    let (status, body) = put_grade(
        &app,
        &director,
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
        &director,
        &id_of(&preschool_eval),
        &preschool_enrollment,
        &json!({ "descriptive_progress": "excellent" }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    // ── Bachillerato: 1.00–20.00 ──────────────────────────────────────────
    let high_school = level_by_number(&app, &director, "high_school", 3).await;
    let physics = create_subject(&app, &director, "Física", false).await;
    let hs_course = create_course(&app, &director, &year_id, &high_school, "A", None).await;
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
    let course = create_course(&app, &director, &year_id, &third, "A", None).await;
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
    let course = create_course(&app, &director, &year_id, &third, "A", None).await;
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

    // ── Primaria: moda EBRA ──────────────────────────────────────────────
    let primary = level_by_number(&app, &director, "primary", 4).await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let primary_course =
        create_course(&app, &director, &year_id, &primary, "A", Some(&teacher)).await;
    let primary_cs = add_course_subject(&app, &director, &primary_course, &math, None).await;
    let student = create_student(&app, &director, "EST-PRIM").await;
    let enrollment = create_enrollment(&app, &director, &student, &primary_course).await;

    for (title, letter) in [
        ("Indicador 1", "E"),
        ("Indicador 2", "B"),
        ("Indicador 3", "E"),
    ] {
        let evaluation =
            create_evaluation(&app, &director, &primary_cs.id, &term_id, title, None).await;
        publish(&app, &director, &id_of(&evaluation)).await;
        put_ebra(&app, &director, &id_of(&evaluation), &enrollment, letter).await;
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
    let play = create_subject(&app, &director, "Juego", false).await;
    let preschool_course =
        create_course(&app, &director, &year_id, &preschool, "A", Some(&teacher)).await;
    let preschool_cs = add_course_subject(&app, &director, &preschool_course, &play, None).await;
    let evaluation = create_evaluation(
        &app,
        &director,
        &preschool_cs.id,
        &term_id,
        "Observación",
        None,
    )
    .await;
    publish(&app, &director, &id_of(&evaluation)).await;
    let kid = create_student(&app, &director, "EST-PRE").await;
    let kid_enrollment = create_enrollment(&app, &director, &kid, &preschool_course).await;
    put_grade(
        &app,
        &director,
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
    let third = level_by_number(&app, &director, "high_school", 3).await;
    let teacher = create_employee(&app, &director, "DOC-WIN", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, "A", None).await;
    let cs = add_course_subject(&app, &director, &course, &math, Some(&teacher)).await;
    let evaluation =
        create_evaluation(&app, &director, &cs.id, &term_id, "Examen", Some(100.0)).await;
    publish(&app, &director, &id_of(&evaluation)).await;
    let student = create_student(&app, &director, "EST-WIN").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;
    put_quantitative(&app, &director, &id_of(&evaluation), &enrollment, 15.0).await;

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
        &director,
        &cs.id,
        &json!({
            "term_id": term_id,
            "title": "Nueva",
            "weight_percentage": 1.0
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "academic_term_closed");

    let (status, body) =
        put_quantitative(&app, &director, &id_of(&evaluation), &enrollment, 16.0).await;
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
        put_quantitative(&app, &director, &id_of(&evaluation), &enrollment, 16.0).await;
    assert_eq!(status, 200, "force_open re-habilita: {body}");

    // Año cerrado: todo se bloquea con school_year_closed.
    close_year(&app, &director, &year_id).await;

    let (status, body) = post_evaluation(
        &app,
        &director,
        &cs.id,
        &json!({
            "term_id": term_id,
            "title": "Nueva",
            "weight_percentage": 1.0
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");

    let (status, body) =
        put_quantitative(&app, &director, &id_of(&evaluation), &enrollment, 17.0).await;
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
    let course = create_course(&app, &director, &year_id, &primary, "A", Some(&homeroom)).await;
    let math_cs = add_course_subject(&app, &director, &course, &math, None).await;
    let english_cs =
        add_course_subject(&app, &director, &course, &english, Some(&specialist)).await;
    let math_eval =
        create_evaluation(&app, &director, &math_cs.id, &term_id, "Indicador", None).await;
    let english_eval =
        create_evaluation(&app, &director, &english_cs.id, &term_id, "Oral", None).await;
    publish(&app, &director, &id_of(&math_eval)).await;
    publish(&app, &director, &id_of(&english_eval)).await;
    let student = create_student(&app, &director, "EST-SCOPE").await;
    let enrollment = create_enrollment(&app, &director, &student, &course).await;

    let homeroom_token = teacher_session(&app, &homeroom, "homeroom3@test.edu").await;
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
    let specialist_token = teacher_session(&app, &specialist, "english3@test.edu").await;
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

    // ── Bachillerato: Profesor Guía + otra materia ───────────────────────
    let guide = create_employee(&app, &director, "DOC-GUIA", "teacher").await;
    let history_teacher = create_employee(&app, &director, "DOC-HIST", "teacher").await;
    let high_school = level_by_number(&app, &director, "high_school", 4).await;
    let guide_math = create_subject(&app, &director, "Matemática Avanzada", false).await;
    let history = create_subject(&app, &director, "Historia", false).await;
    let hs_course = create_course(&app, &director, &year_id, &high_school, "A", Some(&guide)).await;
    let guide_cs = add_course_subject(&app, &director, &hs_course, &guide_math, Some(&guide)).await;
    let history_cs = add_course_subject(
        &app,
        &director,
        &hs_course,
        &history,
        Some(&history_teacher),
    )
    .await;
    let guide_eval = create_evaluation(
        &app,
        &director,
        &guide_cs.id,
        &term_id,
        "Examen",
        Some(90.0),
    )
    .await;
    let history_eval = create_evaluation(
        &app,
        &director,
        &history_cs.id,
        &term_id,
        "Ensayo",
        Some(100.0),
    )
    .await;
    publish(&app, &director, &id_of(&guide_eval)).await;
    publish(&app, &director, &id_of(&history_eval)).await;
    let hs_student = create_student(&app, &director, "EST-GUIA").await;
    let hs_enrollment = create_enrollment(&app, &director, &hs_student, &hs_course).await;

    let guide_token = teacher_session(&app, &guide, "guia4@test.edu").await;
    let (status, body) = post_evaluation(
        &app,
        &guide_token,
        &guide_cs.id,
        &json!({ "term_id": term_id, "title": "Examen propio", "weight_percentage": 10.0 }),
    )
    .await;
    assert_eq!(status, 201, "el guía califica su materia: {body}");
    put_quantitative(
        &app,
        &guide_token,
        &id_of(&guide_eval),
        &hs_enrollment,
        15.0,
    )
    .await;

    let (status, body) = list_evaluations(&app, &guide_token, &history_cs.id).await;
    assert_eq!(status, 200, "el guía lee la sección guiada: {body}");
    assert_eq!(body["via_homeroom_view"], true);

    let (status, body) = post_evaluation(
        &app,
        &guide_token,
        &history_cs.id,
        &json!({ "term_id": term_id, "title": "Intento ajeno", "weight_percentage": 1.0 }),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(body["error"], "forbidden");

    let (status, _body) = put_quantitative(
        &app,
        &guide_token,
        &id_of(&history_eval),
        &hs_enrollment,
        18.0,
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
    let history_token = teacher_session(&app, &history_teacher, "history4@test.edu").await;
    let (status, body) = list_evaluations(&app, &history_token, &guide_cs.id).await;
    assert_eq!(status, 403);
    assert_eq!(body["error"], "forbidden");
}
