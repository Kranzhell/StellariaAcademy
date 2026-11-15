//! Tests HTTP de horarios: aulas y bloques semanales.
//!
//! Cubren el CRUD de aulas, la derivación de año/docente en los bloques, la
//! validación transaccional anti-solape (curso, docente y aula; anual vs
//! lapso), el alcance docente y el bloqueo por año cerrado.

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

// ── Fixtures de bloques horarios ───────────────────────────────────────────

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

/// Devuelve el id del primer nivel activo de una etapa.
async fn level_id(app: &TestApp, token: &str, stage: &str) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .get("/api/v1/academic-levels")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    body.as_array()
        .expect("levels should be an array")
        .iter()
        .find(|level| level["stage"] == stage && level["is_active"] == true)
        .and_then(|level| level["id"].as_str())
        .expect("active level for stage")
        .to_string()
}

async fn create_subject(app: &TestApp, token: &str, name: &str, is_specialty: bool) -> Value {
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
    body_json(&body)
}

async fn create_course(
    app: &TestApp,
    token: &str,
    year_id: &str,
    level_id: &str,
    section: &str,
    homeroom_teacher_id: Option<&str>,
) -> Value {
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
    body_json(&body)
}

async fn add_course_subject(
    app: &TestApp,
    token: &str,
    course_id: &str,
    subject_id: &str,
    teacher_employee_id: Option<&str>,
) -> Value {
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
    body_json(&body)
}

async fn create_employee(app: &TestApp, token: &str, code: &str, employee_type: &str) -> Value {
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
    body_json(&body)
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

struct CourseFixture {
    course_id: String,
    course_subject_id: String,
    teacher_assignment_id: String,
    teacher_id: String,
}

#[allow(clippy::too_many_arguments)]
async fn course_with_teacher(
    app: &TestApp,
    token: &str,
    year_id: &str,
    level_id: &str,
    section: &str,
    subject_name: &str,
    is_specialty: bool,
    teacher_code: &str,
    homeroom_teacher_id: Option<&str>,
) -> CourseFixture {
    let course = create_course(app, token, year_id, level_id, section, homeroom_teacher_id).await;
    let subject = create_subject(app, token, subject_name, is_specialty).await;
    let teacher = create_employee(app, token, teacher_code, "teacher").await;
    let course_subject = add_course_subject(
        app,
        token,
        &id_of(&course),
        &id_of(&subject),
        Some(&id_of(&teacher)),
    )
    .await;
    let course_subject_id = id_of(&course_subject);
    let teacher_assignment_id = active_assignment_id(app, token, &course_subject_id).await;
    CourseFixture {
        course_id: id_of(&course),
        course_subject_id,
        teacher_assignment_id,
        teacher_id: id_of(&teacher),
    }
}

#[allow(clippy::too_many_arguments)]
fn slot_payload(
    term_id: Option<&str>,
    course_id: &str,
    course_subject_id: &str,
    teacher_assignment_id: &str,
    classroom_id: Option<&str>,
    day_of_week: i16,
    starts_at: &str,
    ends_at: &str,
) -> Value {
    json!({
        "term_id": term_id,
        "course_id": course_id,
        "course_subject_id": course_subject_id,
        "teacher_assignment_id": teacher_assignment_id,
        "classroom_id": classroom_id,
        "day_of_week": day_of_week,
        "starts_at": starts_at,
        "ends_at": ends_at,
    })
}

async fn post_slot(app: &TestApp, token: &str, payload: &Value) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/schedule-slots")
        .add_header(key, value)
        .json(payload)
        .await;
    let status = response.status_code().as_u16();
    (status, body_json(&response.text()))
}

async fn create_slot_ok(app: &TestApp, token: &str, payload: &Value) -> Value {
    let (status, body) = post_slot(app, token, payload).await;
    assert_eq!(status, 201, "create slot failed ({status}): {body}");
    body
}

// ── Bloques horarios: creación y derivación ────────────────────────────────

#[tokio::test]
async fn create_schedule_slot_derives_year_and_teacher() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let classroom = create_classroom(&app, &token, "A-101", None, None).await;

    let payload = slot_payload(
        None,
        &fixture.course_id,
        &fixture.course_subject_id,
        &fixture.teacher_assignment_id,
        Some(&id_of(&classroom)),
        1,
        "08:00",
        "09:00",
    );
    let slot = create_slot_ok(&app, &token, &payload).await;

    assert_eq!(slot["school_year_id"], year_id);
    assert_eq!(slot["teacher_employee_id"], fixture.teacher_id);
    assert!(slot["term_id"].is_null());
    assert_eq!(slot["day_of_week"], 1);
    assert_eq!(slot["starts_at"], "08:00:00");
    assert_eq!(slot["ends_at"], "09:00:00");
    assert_eq!(slot["school_year"]["id"], year_id);
    assert_eq!(slot["course"]["id"], fixture.course_id);
    assert_eq!(slot["course_subject"]["id"], fixture.course_subject_id);
    assert_eq!(
        slot["teacher_assignment"]["id"],
        fixture.teacher_assignment_id
    );
    assert_eq!(slot["classroom"]["code"], "A-101");
}

#[tokio::test]
async fn create_schedule_slot_rejects_invalid_shape() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &id_of(&year),
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;

    for (day, starts, ends) in [
        (0, "08:00", "09:00"),
        (8, "08:00", "09:00"),
        (1, "09:00", "08:00"),
    ] {
        let payload = slot_payload(
            None,
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            None,
            day,
            starts,
            ends,
        );
        let (status, body) = post_slot(&app, &token, &payload).await;
        assert_eq!(status, 400, "payload {payload} -> {body}");
        assert_eq!(body["error"], "validation_error");
    }
}

#[tokio::test]
async fn create_schedule_slot_rejects_inconsistent_references() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let first = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let second = course_with_teacher(
        &app, &token, &year_id, &level, "B", "Física", false, "DOC-002", None,
    )
    .await;
    let other_year = create_year(&app, &token, 2027).await;
    let other_terms = terms_of_year(&app, &token, &id_of(&other_year)).await;
    let other_term_id = other_terms[0]["id"].as_str().expect("term id");

    // La materia pertenece a otro curso.
    let payload = slot_payload(
        None,
        &first.course_id,
        &second.course_subject_id,
        &first.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let (status, body) = post_slot(&app, &token, &payload).await;
    assert_eq!(status, 404, "course_subject from another course: {body}");

    // El lapso pertenece a otro año.
    let payload = slot_payload(
        Some(other_term_id),
        &first.course_id,
        &first.course_subject_id,
        &first.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let (status, body) = post_slot(&app, &token, &payload).await;
    assert_eq!(status, 400, "term from another year: {body}");
    assert_eq!(body["error"], "validation_error");

    // La asignación pertenece a otra materia de curso.
    let payload = slot_payload(
        None,
        &first.course_id,
        &first.course_subject_id,
        &second.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let (status, body) = post_slot(&app, &token, &payload).await;
    assert_eq!(status, 400, "assignment from another subject: {body}");
    assert_eq!(body["error"], "validation_error");

    // El aula no existe.
    let payload = slot_payload(
        None,
        &first.course_id,
        &first.course_subject_id,
        &first.teacher_assignment_id,
        Some("00000000-0000-0000-0000-00000000dead"),
        1,
        "08:00",
        "09:00",
    );
    let (status, body) = post_slot(&app, &token, &payload).await;
    assert_eq!(status, 404, "unknown classroom: {body}");
}

#[tokio::test]
async fn create_schedule_slot_rejects_an_inactive_assignment() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &id_of(&year),
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!(
            "/api/v1/teacher-assignments/{}",
            fixture.teacher_assignment_id
        ))
        .add_header(key, value)
        .json(&json!({ "status": "inactive" }))
        .await;
    assert_eq!(patched.status_code(), 200);

    let payload = slot_payload(
        None,
        &fixture.course_id,
        &fixture.course_subject_id,
        &fixture.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let (status, body) = post_slot(&app, &token, &payload).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_assignment_not_active");
}

// ── Anti-solape ────────────────────────────────────────────────────────────

#[tokio::test]
async fn rejects_course_teacher_and_classroom_overlaps() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let classroom = create_classroom(&app, &token, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);

    // Curso A: dos materias con docentes distintos.
    let math = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let physics = add_course_subject(
        &app,
        &token,
        &math.course_id,
        &id_of(&create_subject(&app, &token, "Física", false).await),
        Some(&id_of(
            &create_employee(&app, &token, "DOC-002", "teacher").await,
        )),
    )
    .await;
    let physics_assignment = active_assignment_id(&app, &token, &id_of(&physics)).await;

    let base = create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &math.course_id,
            &math.course_subject_id,
            &math.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(base["course_id"], math.course_id);

    // Mismo curso, otra materia y otro docente: choque por curso.
    let (status, body) = post_slot(
        &app,
        &token,
        &slot_payload(
            None,
            &math.course_id,
            &id_of(&physics),
            &physics_assignment,
            Some(&classroom_id),
            1,
            "08:30",
            "09:30",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "course_schedule_conflict");

    // Mismo docente en otro curso: choque por docente.
    let other_course = create_course(&app, &token, &year_id, &level, "B", None).await;
    let other_cs = add_course_subject(
        &app,
        &token,
        &id_of(&other_course),
        &id_of(&create_subject(&app, &token, "Química", false).await),
        Some(&math.teacher_id),
    )
    .await;
    let other_cs_id = id_of(&other_cs);
    let other_assignment = active_assignment_id(&app, &token, &other_cs_id).await;
    let (status, body) = post_slot(
        &app,
        &token,
        &slot_payload(
            None,
            &id_of(&other_course),
            &other_cs_id,
            &other_assignment,
            None,
            1,
            "08:15",
            "09:15",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_schedule_conflict");

    // Mismo aula, curso y docente distintos: choque por aula.
    let third = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "C",
        "Biología",
        false,
        "DOC-003",
        None,
    )
    .await;
    let (status, body) = post_slot(
        &app,
        &token,
        &slot_payload(
            None,
            &third.course_id,
            &third.course_subject_id,
            &third.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:45",
            "09:45",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "classroom_schedule_conflict");

    // Franja contigua sin intersección: permitida.
    let (status, body) = post_slot(
        &app,
        &token,
        &slot_payload(
            None,
            &third.course_id,
            &third.course_subject_id,
            &third.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
    assert_eq!(status, 201, "contiguous slot should be allowed: {body}");
}

#[tokio::test]
async fn annual_slot_overlaps_any_term_but_terms_do_not_overlap_each_other() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let terms = terms_of_year(&app, &token, &year_id).await;
    let term1 = terms[0]["id"].as_str().expect("term 1");
    let term2 = terms[1]["id"].as_str().expect("term 2");

    // Bloque anual (sin lapso).
    create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    // Un lapso solapa con el anual.
    let (status, body) = post_slot(
        &app,
        &token,
        &slot_payload(
            Some(term1),
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            None,
            1,
            "08:30",
            "09:30",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "course_schedule_conflict");

    // Distintos lapsos en la misma franja: no se solapan entre sí.
    create_slot_ok(
        &app,
        &token,
        &slot_payload(
            Some(term1),
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            None,
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
    create_slot_ok(
        &app,
        &token,
        &slot_payload(
            Some(term2),
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            None,
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
}

#[tokio::test]
async fn specialist_in_primary_does_not_conflict_with_the_homeroom_teacher() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-HOM", "teacher").await;
    let homeroom_id = id_of(&homeroom);

    // Curso A: el Docente de Aula dicta la materia regular (auto-asignación).
    let section_a = create_course(&app, &token, &year_id, &level, "A", Some(&homeroom_id)).await;
    let regular = add_course_subject(
        &app,
        &token,
        &id_of(&section_a),
        &id_of(&create_subject(&app, &token, "Matemática", false).await),
        None,
    )
    .await;
    let regular_id = id_of(&regular);
    let regular_assignment = active_assignment_id(&app, &token, &regular_id).await;
    create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &id_of(&section_a),
            &regular_id,
            &regular_assignment,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    // Curso B: especialista en la misma franja; el Docente de Aula queda libre.
    let specialist = create_employee(&app, &token, "DOC-ESP", "teacher").await;
    let section_b = create_course(&app, &token, &year_id, &level, "B", None).await;
    let specialty = add_course_subject(
        &app,
        &token,
        &id_of(&section_b),
        &id_of(&create_subject(&app, &token, "Música", true).await),
        Some(&id_of(&specialist)),
    )
    .await;
    let specialty_id = id_of(&specialty);
    let specialty_assignment = active_assignment_id(&app, &token, &specialty_id).await;

    let (status, body) = post_slot(
        &app,
        &token,
        &slot_payload(
            None,
            &id_of(&section_b),
            &specialty_id,
            &specialty_assignment,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(
        status, 201,
        "specialist should not collide with homeroom: {body}"
    );
}

// ── Año cerrado, edición, borrado y listado ────────────────────────────────

#[tokio::test]
async fn closed_school_year_blocks_slot_writes() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let payload = slot_payload(
        None,
        &fixture.course_id,
        &fixture.course_subject_id,
        &fixture.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let slot = create_slot_ok(&app, &token, &payload).await;
    let slot_id = id_of(&slot);

    close_year(&app, &token, &year_id).await;

    let (status, body) = post_slot(&app, &token, &payload).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .json(&json!({ "starts_at": "10:00", "ends_at": "11:00" }))
        .await;
    assert_eq!(patched.status_code(), 409);
    assert_eq!(error_code(&patched.text()), "school_year_closed");

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 409);
    assert_eq!(error_code(&deleted.text()), "school_year_closed");
}

#[tokio::test]
async fn update_schedule_slot_excludes_itself_and_detects_conflicts() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let classroom = create_classroom(&app, &token, "A-101", None, None).await;

    let first = create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            Some(&id_of(&classroom)),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let first_id = id_of(&first);

    // Editar sin mover la franja no choca consigo mismo.
    let (key, value) = header(&token);
    let same = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{first_id}"))
        .add_header(key, value)
        .json(&json!({ "starts_at": "08:00", "ends_at": "09:00", "day_of_week": 1 }))
        .await;
    assert_eq!(same.status_code(), 200);

    // Segundo bloque contiguo y edición que invade el franco del primero.
    let second = create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            Some(&id_of(&classroom)),
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
    let second_id = id_of(&second);

    let (key, value) = header(&token);
    let overlap = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{second_id}"))
        .add_header(key, value)
        .json(&json!({ "starts_at": "08:30", "ends_at": "09:30" }))
        .await;
    assert_eq!(overlap.status_code(), 409);
    assert_eq!(error_code(&overlap.text()), "course_schedule_conflict");

    // Cambiar a un lapso distinto no choca aunque coincida la franja.
    let terms = terms_of_year(&app, &token, &year_id).await;
    let term1 = terms[0]["id"].as_str().expect("term 1");
    let term2 = terms[1]["id"].as_str().expect("term 2");
    let (key, value) = header(&token);
    let term1_patch = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{first_id}"))
        .add_header(key, value)
        .json(&json!({ "term_id": term1 }))
        .await;
    assert_eq!(term1_patch.status_code(), 200);
    let (key, value) = header(&token);
    let term2_patch = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{second_id}"))
        .add_header(key, value)
        .json(&json!({ "term_id": term2 }))
        .await;
    assert_eq!(term2_patch.status_code(), 200);
}

#[tokio::test]
async fn delete_schedule_slot_is_soft_and_frees_the_time() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let payload = slot_payload(
        None,
        &fixture.course_id,
        &fixture.course_subject_id,
        &fixture.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let slot = create_slot_ok(&app, &token, &payload).await;
    let slot_id = id_of(&slot);

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let get = app
        .server
        .get(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);

    create_slot_ok(&app, &token, &payload).await;
}

#[tokio::test]
async fn list_schedule_slots_filters_and_paginates() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let classroom = create_classroom(&app, &token, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);

    for (day, start) in [(1, "08:00"), (2, "08:00"), (2, "10:00")] {
        let end = if start == "08:00" { "09:00" } else { "11:00" };
        create_slot_ok(
            &app,
            &token,
            &slot_payload(
                None,
                &fixture.course_id,
                &fixture.course_subject_id,
                &fixture.teacher_assignment_id,
                Some(&classroom_id),
                day,
                start,
                end,
            ),
        )
        .await;
    }

    let (key, value) = header(&token);
    let day_two = app
        .server
        .get(&format!(
            "/api/v1/schedule-slots?school_year_id={year_id}&day_of_week=2&page=1&page_size=1"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(day_two.status_code(), 200);
    let body = body_json(&day_two.text());
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 2);
    assert_eq!(body["total_pages"], 2);
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 1);

    let (key, value) = header(&token);
    let by_classroom = app
        .server
        .get(&format!(
            "/api/v1/schedule-slots?classroom_id={classroom_id}&page=1&page_size=10"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&by_classroom.text())["total_items"], 3);
}

#[tokio::test]
async fn deleting_a_course_soft_deletes_its_slots() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &token, "high_school").await;
    let classroom = create_classroom(&app, &token, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);
    let first = course_with_teacher(
        &app,
        &token,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;

    let slot = create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &first.course_id,
            &first.course_subject_id,
            &first.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let slot_id = id_of(&slot);

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/courses/{}", first.course_id))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let get = app
        .server
        .get(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);

    let (key, value) = header(&token);
    let list = app
        .server
        .get(&format!("/api/v1/schedule-slots?school_year_id={year_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&list.text())["total_items"], 0);

    // El aula y la franja quedan libres para otro curso.
    let second = course_with_teacher(
        &app, &token, &year_id, &level, "B", "Física", false, "DOC-002", None,
    )
    .await;
    create_slot_ok(
        &app,
        &token,
        &slot_payload(
            None,
            &second.course_id,
            &second.course_subject_id,
            &second.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
}

// ── TeacherScope ───────────────────────────────────────────────────────────

fn uuid(raw: &str) -> Uuid {
    Uuid::parse_str(raw).expect("valid uuid")
}

/// Crea un usuario vinculado a un empleado y devuelve su token.
async fn teacher_session(app: &TestApp, employee_id: &str, email: &str) -> String {
    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: email.split('@').next().unwrap_or("docente").to_string(),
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

#[tokio::test]
async fn teacher_lists_only_their_scope_and_cannot_manage() {
    let app = TestApp::spawn().await;
    let (director, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &director, "high_school").await;
    let mine = course_with_teacher(
        &app,
        &director,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    let other = course_with_teacher(
        &app, &director, &year_id, &level, "B", "Física", false, "DOC-002", None,
    )
    .await;
    let my_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &mine.course_id,
            &mine.course_subject_id,
            &mine.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let other_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &other.course_id,
            &other.course_subject_id,
            &other.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let teacher_token = teacher_session(&app, &mine.teacher_id, "docente1@test.edu").await;

    let (key, value) = header(&teacher_token);
    let list = app
        .server
        .get("/api/v1/schedule-slots?page=1&page_size=50")
        .add_header(key, value)
        .await;
    assert_eq!(list.status_code(), 200);
    let body = body_json(&list.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["id"], id_of(&my_slot));

    let (key, value) = header(&teacher_token);
    let foreign = app
        .server
        .get(&format!("/api/v1/schedule-slots/{}", id_of(&other_slot)))
        .add_header(key, value)
        .await;
    assert_eq!(foreign.status_code(), 404);

    // El docente no puede escribir horarios ni aulas.
    let (key, value) = header(&teacher_token);
    let create = app
        .server
        .post("/api/v1/schedule-slots")
        .add_header(key, value)
        .json(&slot_payload(
            None,
            &mine.course_id,
            &mine.course_subject_id,
            &mine.teacher_assignment_id,
            None,
            3,
            "08:00",
            "09:00",
        ))
        .await;
    assert_eq!(create.status_code(), 403);
    assert_eq!(error_code(&create.text()), "forbidden");

    let (key, value) = header(&teacher_token);
    let classroom = app
        .server
        .post("/api/v1/classrooms")
        .add_header(key, value)
        .json(&json!({ "code": "T-101" }))
        .await;
    assert_eq!(classroom.status_code(), 403);
}

#[tokio::test]
async fn homeroom_teacher_reads_section_slots_but_cannot_write() {
    let app = TestApp::spawn().await;
    let (director, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &director, "primary").await;
    let homeroom = create_employee(&app, &director, "DOC-HOM", "teacher").await;
    let homeroom_id = id_of(&homeroom);
    let course = create_course(&app, &director, &year_id, &level, "A", Some(&homeroom_id)).await;
    let course_id = id_of(&course);

    // La materia de especialidad no se auto-asigna al Docente de Aula.
    let specialist = create_employee(&app, &director, "DOC-ESP", "teacher").await;
    let specialty = add_course_subject(
        &app,
        &director,
        &course_id,
        &id_of(&create_subject(&app, &director, "Música", true).await),
        Some(&id_of(&specialist)),
    )
    .await;
    let specialty_id = id_of(&specialty);
    let assignment = active_assignment_id(&app, &director, &specialty_id).await;
    let slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_id,
            &specialty_id,
            &assignment,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let homeroom_token = teacher_session(&app, &homeroom_id, "guia@test.edu").await;

    // El guía ve el horario completo de su sección, aunque no dicte la materia.
    let (key, value) = header(&homeroom_token);
    let list = app
        .server
        .get("/api/v1/schedule-slots?page=1&page_size=50")
        .add_header(key, value)
        .await;
    assert_eq!(list.status_code(), 200);
    let body = body_json(&list.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["id"], id_of(&slot));

    let (key, value) = header(&homeroom_token);
    let get = app
        .server
        .get(&format!("/api/v1/schedule-slots/{}", id_of(&slot)))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 200);

    let (key, value) = header(&homeroom_token);
    let create = app
        .server
        .post("/api/v1/schedule-slots")
        .add_header(key, value)
        .json(&slot_payload(
            None,
            &course_id,
            &specialty_id,
            &assignment,
            None,
            2,
            "08:00",
            "09:00",
        ))
        .await;
    assert_eq!(create.status_code(), 403);
}

#[tokio::test]
async fn teacher_without_assignments_sees_nothing() {
    let app = TestApp::spawn().await;
    let (director, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let level = level_id(&app, &director, "high_school").await;
    let fixture = course_with_teacher(
        &app,
        &director,
        &year_id,
        &level,
        "A",
        "Matemática",
        false,
        "DOC-001",
        None,
    )
    .await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &fixture.course_id,
            &fixture.course_subject_id,
            &fixture.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let outsider = create_employee(&app, &director, "DOC-OUT", "teacher").await;
    let token = teacher_session(&app, &id_of(&outsider), "outsider@test.edu").await;

    let (key, value) = header(&token);
    let list = app
        .server
        .get("/api/v1/schedule-slots")
        .add_header(key, value)
        .await;
    assert_eq!(list.status_code(), 200);
    assert_eq!(body_json(&list.text())["total_items"], 0);
}
