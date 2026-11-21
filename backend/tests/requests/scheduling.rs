//! Tests HTTP de horarios (Fase 5): aulas, bloques semanales, anti-solape
//! transaccional y `TeacherScope`.
//!
//! Cubre explícitamente los 14 escenarios de integración acordados para la
//! fase, además de los unit tests puros de `TeacherScope` (en
//! `src/services/teaching/teacher_scope.rs`).

use axum::http::{HeaderName, HeaderValue};
use sea_orm::{ActiveModelTrait, ActiveValue};
use serde_json::{Value, json};
use stellaria_core::{
    models::users::{self, RegisterParams},
    services::teaching::teacher_scope,
};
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

async fn scope_of(app: &TestApp, employee_id: &str) -> teacher_scope::TeacherScope {
    teacher_scope::resolve(&app.app_context, uuid(employee_id))
        .await
        .expect("teacher scope should resolve")
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

fn slot_ids(body: &Value) -> Vec<String> {
    sorted(
        body["items"]
            .as_array()
            .expect("items should be an array")
            .iter()
            .filter_map(|item| item["id"].as_str().map(ToString::to_string))
            .collect(),
    )
}

async fn listed_slot_ids(app: &TestApp, token: &str) -> Vec<String> {
    let (key, value) = header(token);
    let response = app
        .server
        .get("/api/v1/schedule-slots?page=1&page_size=100")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    slot_ids(&body_json(&response.text()))
}

// ── Fixtures ───────────────────────────────────────────────────────────────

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

/// Devuelve el id del nivel activo de una etapa y número (p. ej. 3.┬║ Año).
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
        // Alcance Preescolar: los cursos de estos tests son de Primaria, así
        // que la auto-propagación de materias no altera los fixtures.
        .json(&json!({ "name": name, "is_specialty": is_specialty, "applies_to_preschool": true, "applies_to_primary": false }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create subject failed ({status}): {body}");
    id_of(&body_json(&body))
}

async fn create_course(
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

struct AssignedSubject {
    course_subject_id: String,
    teacher_assignment_id: String,
}

async fn add_assigned_subject(
    app: &TestApp,
    token: &str,
    course_id: &str,
    subject_id: &str,
    teacher_employee_id: Option<&str>,
) -> AssignedSubject {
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
    let course_subject_id = id_of(&body_json(&body));
    let teacher_assignment_id = active_assignment_id(app, token, &course_subject_id).await;
    AssignedSubject {
        course_subject_id,
        teacher_assignment_id,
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

// ── 1. Aislamiento Docente de Aula / especialista en Primaria ─────────────

#[tokio::test]
async fn teacher_scope_primary_homeroom_and_specialist_isolation() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let fourth = level_by_number(&app, &director, "primary", 4).await;

    let homeroom_three = create_employee(&app, &director, "DOC-H3", "teacher").await;
    let homeroom_four = create_employee(&app, &director, "DOC-H4", "teacher").await;
    let specialist = create_employee(&app, &director, "DOC-ING", "teacher").await;

    let math = create_subject(&app, &director, "Matemática", false).await;
    let english = create_subject(&app, &director, "Inglés", true).await;

    // 3.er Grado A: materia regular auto-asignada al Docente de Aula + Inglés.
    let course_three =
        create_course(&app, &director, &year_id, &third, Some(&homeroom_three)).await;
    let regular_three = add_assigned_subject(&app, &director, &course_three, &math, None).await;
    let english_three =
        add_assigned_subject(&app, &director, &course_three, &english, Some(&specialist)).await;

    // 4.to Grado A: el mismo especialista dicta Inglés.
    let course_four = create_course(&app, &director, &year_id, &fourth, Some(&homeroom_four)).await;
    let english_four =
        add_assigned_subject(&app, &director, &course_four, &english, Some(&specialist)).await;

    let regular_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_three,
            &regular_three.course_subject_id,
            &regular_three.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let english_three_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_three,
            &english_three.course_subject_id,
            &english_three.teacher_assignment_id,
            None,
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
    let english_four_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_four,
            &english_four.course_subject_id,
            &english_four.teacher_assignment_id,
            None,
            1,
            "10:00",
            "11:00",
        ),
    )
    .await;

    // El Docente de Aula ve su materia regular y el horario completo de su
    // sección (incluido el especialista), pero no el de 4.to.
    let homeroom_token = teacher_session(&app, &homeroom_three, "h3@test.edu").await;
    assert_eq!(
        listed_slot_ids(&app, &homeroom_token).await,
        sorted(vec![id_of(&regular_slot), id_of(&english_three_slot),])
    );

    // El especialista ve sus bloques en ambos grados.
    let specialist_token = teacher_session(&app, &specialist, "ingles@test.edu").await;
    assert_eq!(
        listed_slot_ids(&app, &specialist_token).await,
        sorted(vec![id_of(&english_three_slot), id_of(&english_four_slot),])
    );
}

// ── 2. Especialista en Primaria sin falso conflicto docente ────────────────

#[tokio::test]
async fn primary_specialist_slot_does_not_conflict_with_homeroom_teacher() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let homeroom = create_employee(&app, &director, "DOC-HOM", "teacher").await;
    let specialist = create_employee(&app, &director, "DOC-ESP", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let music = create_subject(&app, &director, "Música", true).await;

    // 3.er Grado A: el Docente de Aula dicta Matemática.
    let course_a = create_course(&app, &director, &year_id, &third, Some(&homeroom)).await;
    let regular = add_assigned_subject(&app, &director, &course_a, &math, None).await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_a,
            &regular.course_subject_id,
            &regular.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    // 3.er Grado B: el especialista dicta Música en la misma franja.
    let course_b = create_course(&app, &director, &year_id, &third, None).await;
    let specialty =
        add_assigned_subject(&app, &director, &course_b, &music, Some(&specialist)).await;
    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            &course_b,
            &specialty.course_subject_id,
            &specialty.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(
        status, 201,
        "el especialista no debe chocar con el Docente de Aula: {body}"
    );
}

// ── 3. Profesor multidisciplinario en Primaria ─────────────────────────────

#[tokio::test]
async fn teacher_scope_multidisciplinary_across_levels() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let fifth = level_by_number(&app, &director, "primary", 5).await;

    let multi = create_employee(&app, &director, "DOC-MULTI", "teacher").await;
    let other = create_employee(&app, &director, "DOC-OTHER", "teacher").await;
    let castellano = create_subject(&app, &director, "Castellano", false).await;
    let biologia = create_subject(&app, &director, "Biología", false).await;
    let historia = create_subject(&app, &director, "Historia", false).await;
    let quimica = create_subject(&app, &director, "Química", false).await;

    let course_third = create_course(&app, &director, &year_id, &third, None).await;
    let castellano_cs =
        add_assigned_subject(&app, &director, &course_third, &castellano, Some(&multi)).await;
    let historia_cs =
        add_assigned_subject(&app, &director, &course_third, &historia, Some(&other)).await;

    let course_fifth = create_course(&app, &director, &year_id, &fifth, None).await;
    let biologia_cs =
        add_assigned_subject(&app, &director, &course_fifth, &biologia, Some(&multi)).await;
    let quimica_cs =
        add_assigned_subject(&app, &director, &course_fifth, &quimica, Some(&other)).await;

    let castellano_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_third,
            &castellano_cs.course_subject_id,
            &castellano_cs.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_third,
            &historia_cs.course_subject_id,
            &historia_cs.teacher_assignment_id,
            None,
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
    let biologia_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_fifth,
            &biologia_cs.course_subject_id,
            &biologia_cs.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_fifth,
            &quimica_cs.course_subject_id,
            &quimica_cs.teacher_assignment_id,
            None,
            2,
            "09:00",
            "10:00",
        ),
    )
    .await;

    let token = teacher_session(&app, &multi, "multi@test.edu").await;
    assert_eq!(
        listed_slot_ids(&app, &token).await,
        sorted(vec![id_of(&castellano_slot), id_of(&biologia_slot)])
    );

    // Escritura solo en sus dos materias, nunca en las de otro docente.
    let scope = scope_of(&app, &multi).await;
    assert!(scope.can_write_course_subject(uuid(&castellano_cs.course_subject_id)));
    assert!(scope.can_write_course_subject(uuid(&biologia_cs.course_subject_id)));
    assert!(!scope.can_write_course_subject(uuid(&historia_cs.course_subject_id)));
    assert!(!scope.can_write_course_subject(uuid(&quimica_cs.course_subject_id)));
}

// ── 4. Profesor Guía que además dicta materias ─────────────────────────────

#[tokio::test]
async fn teacher_scope_homeroom_plus_subject() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let fourth = level_by_number(&app, &director, "primary", 4).await;
    let second = level_by_number(&app, &director, "primary", 2).await;

    let guide = create_employee(&app, &director, "DOC-GUIA", "teacher").await;
    let history_teacher = create_employee(&app, &director, "DOC-HIST", "teacher").await;
    let physics_teacher = create_employee(&app, &director, "DOC-FIS", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let history = create_subject(&app, &director, "Historia", false).await;
    let physics = create_subject(&app, &director, "Física", false).await;

    // 4.to Grado A: guía y docente de Matemática; Historia la dicta otro.
    let course_fourth = create_course(&app, &director, &year_id, &fourth, Some(&guide)).await;
    let math_fourth =
        add_assigned_subject(&app, &director, &course_fourth, &math, Some(&guide)).await;
    let history_fourth = add_assigned_subject(
        &app,
        &director,
        &course_fourth,
        &history,
        Some(&history_teacher),
    )
    .await;

    // 2.do Grado B: dicta Matemática; Física la dicta otro.
    let course_second = create_course(&app, &director, &year_id, &second, None).await;
    let math_second =
        add_assigned_subject(&app, &director, &course_second, &math, Some(&guide)).await;
    let physics_second = add_assigned_subject(
        &app,
        &director,
        &course_second,
        &physics,
        Some(&physics_teacher),
    )
    .await;

    let math_fourth_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_fourth,
            &math_fourth.course_subject_id,
            &math_fourth.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let history_fourth_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_fourth,
            &history_fourth.course_subject_id,
            &history_fourth.teacher_assignment_id,
            None,
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;
    let math_second_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_second,
            &math_second.course_subject_id,
            &math_second.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_second,
            &physics_second.course_subject_id,
            &physics_second.teacher_assignment_id,
            None,
            2,
            "09:00",
            "10:00",
        ),
    )
    .await;

    let token = teacher_session(&app, &guide, "guia4@test.edu").await;
    assert_eq!(
        listed_slot_ids(&app, &token).await,
        sorted(vec![
            id_of(&math_fourth_slot),
            id_of(&history_fourth_slot),
            id_of(&math_second_slot),
        ])
    );

    let scope = scope_of(&app, &guide).await;
    assert!(scope.can_write_course_subject(uuid(&math_fourth.course_subject_id)));
    assert!(scope.can_write_course_subject(uuid(&math_second.course_subject_id)));
    assert!(!scope.can_write_course_subject(uuid(&history_fourth.course_subject_id)));
    assert!(!scope.can_write_course_subject(uuid(&physics_second.course_subject_id)));
}

// ── 5. Un docente no puede saltarse el alcance ni mutar ───────────────────

#[tokio::test]
async fn teacher_cannot_bypass_scope_with_query_params_nor_mutate() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-OWN", "teacher").await;
    let other = create_employee(&app, &director, "DOC-AJENO", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let physics = create_subject(&app, &director, "Física", false).await;
    let classroom = create_classroom(&app, &director, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);

    let my_course = create_course(&app, &director, &year_id, &third, None).await;
    let mine = add_assigned_subject(&app, &director, &my_course, &math, Some(&teacher)).await;
    let my_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &my_course,
            &mine.course_subject_id,
            &mine.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let other_course = create_course(&app, &director, &year_id, &third, None).await;
    let foreign =
        add_assigned_subject(&app, &director, &other_course, &physics, Some(&other)).await;
    let foreign_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &other_course,
            &foreign.course_subject_id,
            &foreign.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let token = teacher_session(&app, &teacher, "own@test.edu").await;

    // El parámetro `teacher_employee_id` de otro docente se ignora.
    let (key, value) = header(&token);
    let bypass = app
        .server
        .get(&format!(
            "/api/v1/schedule-slots?teacher_employee_id={other}&page=1&page_size=50"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(bypass.status_code(), 200);
    let body = body_json(&bypass.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["id"], id_of(&my_slot));

    // Un bloque ajeno por id responde 404 (no filtra existencia).
    let (key, value) = header(&token);
    let foreign_get = app
        .server
        .get(&format!("/api/v1/schedule-slots/{}", id_of(&foreign_slot)))
        .add_header(key, value)
        .await;
    assert_eq!(foreign_get.status_code(), 404);

    // Mutaciones: aulas y horarios son solo para director/coordinator.
    let cases = [
        app.server
            .post("/api/v1/classrooms")
            .add_header(header(&token).0, header(&token).1)
            .json(&json!({ "code": "T-101" }))
            .await,
        app.server
            .post("/api/v1/schedule-slots")
            .add_header(header(&token).0, header(&token).1)
            .json(&slot_payload(
                None,
                &my_course,
                &mine.course_subject_id,
                &mine.teacher_assignment_id,
                None,
                3,
                "08:00",
                "09:00",
            ))
            .await,
        app.server
            .patch(&format!("/api/v1/schedule-slots/{}", id_of(&my_slot)))
            .add_header(header(&token).0, header(&token).1)
            .json(&json!({ "starts_at": "10:00", "ends_at": "11:00" }))
            .await,
        app.server
            .delete(&format!("/api/v1/schedule-slots/{}", id_of(&my_slot)))
            .add_header(header(&token).0, header(&token).1)
            .await,
        app.server
            .patch(&format!("/api/v1/classrooms/{classroom_id}"))
            .add_header(header(&token).0, header(&token).1)
            .json(&json!({ "capacity": 40 }))
            .await,
        app.server
            .delete(&format!("/api/v1/classrooms/{classroom_id}"))
            .add_header(header(&token).0, header(&token).1)
            .await,
    ];
    for response in cases {
        assert_eq!(response.status_code(), 403);
        assert_eq!(error_code(&response.text()), "forbidden");
    }
}

// ── 6. Choque de profesor multidisciplinario entre años ───────────────────

#[tokio::test]
async fn slot_conflict_multidisciplinary_teacher_across_years() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let fifth = level_by_number(&app, &director, "primary", 5).await;
    let multi = create_employee(&app, &director, "DOC-MULTI", "teacher").await;
    let castellano = create_subject(&app, &director, "Castellano", false).await;
    let biologia = create_subject(&app, &director, "Biología", false).await;

    let course_third = create_course(&app, &director, &year_id, &third, None).await;
    let castellano_cs =
        add_assigned_subject(&app, &director, &course_third, &castellano, Some(&multi)).await;
    let course_fifth = create_course(&app, &director, &year_id, &fifth, None).await;
    let biologia_cs =
        add_assigned_subject(&app, &director, &course_fifth, &biologia, Some(&multi)).await;

    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course_third,
            &castellano_cs.course_subject_id,
            &castellano_cs.teacher_assignment_id,
            None,
            2,
            "09:00",
            "10:30",
        ),
    )
    .await;

    let overlapping = slot_payload(
        None,
        &course_fifth,
        &biologia_cs.course_subject_id,
        &biologia_cs.teacher_assignment_id,
        None,
        2,
        "10:00",
        "11:00",
    );
    let (status, body) = post_slot(&app, &director, &overlapping).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_schedule_conflict");

    let contiguous = slot_payload(
        None,
        &course_fifth,
        &biologia_cs.course_subject_id,
        &biologia_cs.teacher_assignment_id,
        None,
        2,
        "10:30",
        "12:00",
    );
    create_slot_ok(&app, &director, &contiguous).await;
}

// ── 7. Choque en el mismo curso con materias distintas ────────────────────

#[tokio::test]
async fn slot_conflict_same_course_different_subjects() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let first = create_employee(&app, &director, "DOC-C1", "teacher").await;
    let second = create_employee(&app, &director, "DOC-C2", "teacher").await;
    let castellano = create_subject(&app, &director, "Castellano", false).await;
    let biologia = create_subject(&app, &director, "Biología", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let first_cs = add_assigned_subject(&app, &director, &course, &castellano, Some(&first)).await;
    let second_cs = add_assigned_subject(&app, &director, &course, &biologia, Some(&second)).await;

    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &first_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &second_cs.course_subject_id,
            &second_cs.teacher_assignment_id,
            None,
            1,
            "08:30",
            "09:30",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "course_schedule_conflict");
}

// ── 8. Choque de aula y aula nula permitida ────────────────────────────────

#[tokio::test]
async fn slot_conflict_same_classroom_and_null_classroom_allowed() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let classroom = create_classroom(&app, &director, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);

    let mut fixtures = Vec::new();
    for code in ["DOC-1", "DOC-2", "DOC-3", "DOC-4"] {
        let teacher = create_employee(&app, &director, code, "teacher").await;
        let subject = create_subject(&app, &director, &format!("Materia {code}"), false).await;
        let course = create_course(&app, &director, &year_id, &third, None).await;
        let assigned =
            add_assigned_subject(&app, &director, &course, &subject, Some(&teacher)).await;
        fixtures.push((course, assigned));
    }
    let (course_a, subject_a) = &fixtures[0];
    let (course_b, subject_b) = &fixtures[1];
    let (course_c, subject_c) = &fixtures[2];
    let (course_d, subject_d) = &fixtures[3];

    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            course_a,
            &subject_a.course_subject_id,
            &subject_a.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            course_b,
            &subject_b.course_subject_id,
            &subject_b.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:30",
            "09:30",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "classroom_schedule_conflict");

    // Dos bloques sin aula a la misma hora no compiten por un recurso físico.
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            course_c,
            &subject_c.course_subject_id,
            &subject_c.teacher_assignment_id,
            None,
            1,
            "10:00",
            "11:00",
        ),
    )
    .await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            course_d,
            &subject_d.course_subject_id,
            &subject_d.teacher_assignment_id,
            None,
            1,
            "10:00",
            "11:00",
        ),
    )
    .await;
}

// ── 9. Semántica anual vs lapso ────────────────────────────────────────────

#[tokio::test]
async fn slot_conflict_annual_vs_term_semantics() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-TERM", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_assigned_subject(&app, &director, &course, &math, Some(&teacher)).await;
    let terms = terms_of_year(&app, &director, &year_id).await;
    let term_ids: Vec<&str> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id"))
        .collect();
    assert_eq!(term_ids.len(), 3);

    // Lapso 1, 2 y 3 a la misma hora no se solapan entre sí.
    for term_id in &term_ids {
        create_slot_ok(
            &app,
            &director,
            &slot_payload(
                Some(term_id),
                &course,
                &assigned.course_subject_id,
                &assigned.teacher_assignment_id,
                None,
                1,
                "09:00",
                "10:00",
            ),
        )
        .await;
    }

    // Un bloque anual ocupa toda la franja y choca con cualquier lapso.
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &assigned.course_subject_id,
            &assigned.teacher_assignment_id,
            None,
            1,
            "10:00",
            "11:00",
        ),
    )
    .await;
    for term_id in &term_ids {
        let (status, body) = post_slot(
            &app,
            &director,
            &slot_payload(
                Some(term_id),
                &course,
                &assigned.course_subject_id,
                &assigned.teacher_assignment_id,
                None,
                1,
                "10:00",
                "11:00",
            ),
        )
        .await;
        assert_eq!(status, 409, "el anual debe chocar con {term_id}: {body}");
        assert_eq!(body["error"], "course_schedule_conflict");
    }
}

// ── 10. Edición: detecta choques y se excluye a sí misma ──────────────────

#[tokio::test]
async fn slot_update_triggers_overlap_and_allows_self() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let first = create_employee(&app, &director, "DOC-U1", "teacher").await;
    let second = create_employee(&app, &director, "DOC-U2", "teacher").await;
    let castellano = create_subject(&app, &director, "Castellano", false).await;
    let biologia = create_subject(&app, &director, "Biología", false).await;
    let classroom = create_classroom(&app, &director, "B-201", None, None).await;
    let classroom_id = id_of(&classroom);
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let first_cs = add_assigned_subject(&app, &director, &course, &castellano, Some(&first)).await;
    let second_cs = add_assigned_subject(&app, &director, &course, &biologia, Some(&second)).await;

    let first_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &first_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let second_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &second_cs.course_subject_id,
            &second_cs.teacher_assignment_id,
            None,
            1,
            "09:00",
            "10:00",
        ),
    )
    .await;

    // Editar sin mover la franja no choca consigo mismo.
    let (key, value) = header(&director);
    let same = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{}", id_of(&first_slot)))
        .add_header(key, value)
        .json(&json!({ "starts_at": "08:00", "ends_at": "09:00", "day_of_week": 1 }))
        .await;
    assert_eq!(same.status_code(), 200);

    // Editar el segundo para invadir el franco del primero: choque de curso.
    let (key, value) = header(&director);
    let overlap = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{}", id_of(&second_slot)))
        .add_header(key, value)
        .json(&json!({ "starts_at": "08:30", "ends_at": "09:30" }))
        .await;
    assert_eq!(overlap.status_code(), 409);
    assert_eq!(error_code(&overlap.text()), "course_schedule_conflict");

    // Mover ambos a un aula y día ya ocupados por otro curso: choque de aula.
    let third_teacher = create_employee(&app, &director, "DOC-U3", "teacher").await;
    let quimica = create_subject(&app, &director, "Química", false).await;
    let other_course = create_course(&app, &director, &year_id, &third, None).await;
    let other_cs = add_assigned_subject(
        &app,
        &director,
        &other_course,
        &quimica,
        Some(&third_teacher),
    )
    .await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &other_course,
            &other_cs.course_subject_id,
            &other_cs.teacher_assignment_id,
            Some(&classroom_id),
            3,
            "10:00",
            "11:00",
        ),
    )
    .await;
    let (key, value) = header(&director);
    let classroom_overlap = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{}", id_of(&first_slot)))
        .add_header(key, value)
        .json(&json!({
            "classroom_id": classroom_id,
            "day_of_week": 3,
            "starts_at": "10:30",
            "ends_at": "11:30",
        }))
        .await;
    assert_eq!(classroom_overlap.status_code(), 409);
    assert_eq!(
        error_code(&classroom_overlap.text()),
        "classroom_schedule_conflict"
    );
}

// ── 11. Derivación y validación de FKs ─────────────────────────────────────

#[tokio::test]
async fn slot_derives_school_year_and_teacher_and_validates_fks() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-FK", "teacher").await;
    let other_teacher = create_employee(&app, &director, "DOC-FK2", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let physics = create_subject(&app, &director, "Física", false).await;
    let classroom = create_classroom(&app, &director, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);
    let first_course = create_course(&app, &director, &year_id, &third, None).await;
    let second_course = create_course(&app, &director, &year_id, &third, None).await;
    let first_cs =
        add_assigned_subject(&app, &director, &first_course, &math, Some(&teacher)).await;
    let second_cs = add_assigned_subject(
        &app,
        &director,
        &second_course,
        &physics,
        Some(&other_teacher),
    )
    .await;
    let other_year = create_year(&app, &director, 2027).await;
    let other_terms = terms_of_year(&app, &director, &id_of(&other_year)).await;
    let other_term = other_terms[0]["id"].as_str().expect("term id");

    // Derivación correcta.
    let slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &first_course,
            &first_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(slot["school_year_id"], year_id);
    assert_eq!(slot["teacher_employee_id"], teacher);
    assert_eq!(slot["school_year"]["id"], year_id);
    assert_eq!(slot["classroom"]["code"], "A-101");
    // Materia, curso y docente viajan con nombres legibles para la grilla.
    assert_eq!(slot["course_subject"]["subject_name"], "Matemática");
    assert_eq!(slot["course"]["section"], "A");
    assert!(slot["course"]["academic_level_name"].is_string());
    assert_eq!(slot["course"]["school_year_name"], "Año Escolar 2026-2027");
    assert_eq!(slot["teacher_assignment"]["first_names"], "Empleado DOC-FK");
    assert_eq!(slot["teacher_assignment"]["last_names"], "Prueba");

    // La materia de curso pertenece a otro curso.
    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            &first_course,
            &second_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(status, 404, "course_subject de otro curso: {body}");

    // El lapso pertenece a otro año.
    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            Some(other_term),
            &first_course,
            &first_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(status, 400, "lapso de otro año: {body}");
    assert_eq!(body["error"], "validation_error");

    // La asignación pertenece a otra materia de curso.
    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            &first_course,
            &first_cs.course_subject_id,
            &second_cs.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(status, 400, "asignación de otra materia: {body}");
    assert_eq!(body["error"], "validation_error");

    // Asignación inactiva.
    let (key, value) = header(&director);
    let patched = app
        .server
        .patch(&format!(
            "/api/v1/teacher-assignments/{}",
            first_cs.teacher_assignment_id
        ))
        .add_header(key, value)
        .json(&json!({ "status": "inactive" }))
        .await;
    assert_eq!(patched.status_code(), 200);
    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            &first_course,
            &first_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            None,
            3,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_assignment_not_active");

    // Aula inexistente.
    let (status, body) = post_slot(
        &app,
        &director,
        &slot_payload(
            None,
            &second_course,
            &second_cs.course_subject_id,
            &second_cs.teacher_assignment_id,
            Some("00000000-0000-0000-0000-00000000dead"),
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;
    assert_eq!(status, 404, "aula inexistente: {body}");
}

// ── 12. Forma inválida y año cerrado ───────────────────────────────────────

#[tokio::test]
async fn slot_rejects_invalid_time_range_and_closed_school_year() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-CLOSED", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_assigned_subject(&app, &director, &course, &math, Some(&teacher)).await;

    for (day, starts, ends) in [
        (0, "08:00", "09:00"),
        (8, "08:00", "09:00"),
        (1, "09:00", "08:00"),
        (1, "09:00", "09:00"),
    ] {
        let (status, body) = post_slot(
            &app,
            &director,
            &slot_payload(
                None,
                &course,
                &assigned.course_subject_id,
                &assigned.teacher_assignment_id,
                None,
                day,
                starts,
                ends,
            ),
        )
        .await;
        assert_eq!(
            status, 400,
            "payload inválido ({day}, {starts}, {ends}): {body}"
        );
        assert_eq!(body["error"], "validation_error");
    }

    let payload = slot_payload(
        None,
        &course,
        &assigned.course_subject_id,
        &assigned.teacher_assignment_id,
        None,
        1,
        "08:00",
        "09:00",
    );
    let slot = create_slot_ok(&app, &director, &payload).await;
    let slot_id = id_of(&slot);

    close_year(&app, &director, &year_id).await;

    let (status, body) = post_slot(&app, &director, &payload).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");

    let (key, value) = header(&director);
    let patched = app
        .server
        .patch(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .json(&json!({ "starts_at": "10:00", "ends_at": "11:00" }))
        .await;
    assert_eq!(patched.status_code(), 409);
    assert_eq!(error_code(&patched.text()), "school_year_closed");

    let (key, value) = header(&director);
    let deleted = app
        .server
        .delete(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 409);
    assert_eq!(error_code(&deleted.text()), "school_year_closed");
}

// ── 13. Cascada de curso a horarios y liberación de recursos ───────────────

#[tokio::test]
async fn course_soft_delete_cascades_to_schedule_slots_freeing_resources() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-CAS", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let physics = create_subject(&app, &director, "Física", false).await;
    let classroom = create_classroom(&app, &director, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);
    let first_course = create_course(&app, &director, &year_id, &third, None).await;
    let first_cs =
        add_assigned_subject(&app, &director, &first_course, &math, Some(&teacher)).await;
    let slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &first_course,
            &first_cs.course_subject_id,
            &first_cs.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let slot_id = id_of(&slot);

    let (key, value) = header(&director);
    let deleted = app
        .server
        .delete(&format!("/api/v1/courses/{first_course}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&director);
    let get = app
        .server
        .get(&format!("/api/v1/schedule-slots/{slot_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);

    let (key, value) = header(&director);
    let list = app
        .server
        .get(&format!("/api/v1/schedule-slots?school_year_id={year_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&list.text())["total_items"], 0);

    // El docente y el aula quedan libres en esa franja para otro curso.
    let second_course = create_course(&app, &director, &year_id, &third, None).await;
    let second_cs =
        add_assigned_subject(&app, &director, &second_course, &physics, Some(&teacher)).await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &second_course,
            &second_cs.course_subject_id,
            &second_cs.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
}

// ── 14. CRUD de aulas: capacidad, unicidad y soft-delete ───────────────────

#[tokio::test]
async fn classrooms_crud_unique_code_and_soft_delete() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;

    // Capacidad por defecto 30 y capacidad explícita.
    let default_capacity = create_classroom(&app, &director, "A-101", None, None).await;
    assert_eq!(default_capacity["capacity"], 30);
    assert!(default_capacity["name"].is_null());
    let custom = create_classroom(&app, &director, "A-102", Some("Laboratorio"), Some(25)).await;
    assert_eq!(custom["capacity"], 25);

    // Capacidad inválida y código vacío.
    for payload in [
        json!({ "code": "A-103", "capacity": 0 }),
        json!({ "code": "A-103", "capacity": -1 }),
        json!({ "code": "" }),
    ] {
        let (key, value) = header(&director);
        let response = app
            .server
            .post("/api/v1/classrooms")
            .add_header(key, value)
            .json(&payload)
            .await;
        assert_eq!(response.status_code(), 400, "payload: {payload}");
        assert_eq!(error_code(&response.text()), "validation_error");
    }

    // Código duplicado.
    let (key, value) = header(&director);
    let duplicate = app
        .server
        .post("/api/v1/classrooms")
        .add_header(key, value)
        .json(&json!({ "code": "A-101" }))
        .await;
    assert_eq!(duplicate.status_code(), 409);
    assert_eq!(error_code(&duplicate.text()), "classroom_code_taken");

    // Listado paginado.
    let (key, value) = header(&director);
    let page = app
        .server
        .get("/api/v1/classrooms?page=1&page_size=1")
        .add_header(key, value)
        .await;
    let body = body_json(&page.text());
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 2);
    assert_eq!(body["total_pages"], 2);

    // Edición: código, nombre nulo y capacidad.
    let first_id = id_of(&default_capacity);
    let (key, value) = header(&director);
    let updated = app
        .server
        .patch(&format!("/api/v1/classrooms/{first_id}"))
        .add_header(key, value)
        .json(&json!({ "code": "A-201", "name": null, "capacity": 40 }))
        .await;
    assert_eq!(updated.status_code(), 200);
    let body = body_json(&updated.text());
    assert_eq!(body["code"], "A-201");
    assert!(body["name"].is_null());
    assert_eq!(body["capacity"], 40);

    // Soft-delete: desaparece, pero el código sigue reservado por el UNIQUE.
    let (key, value) = header(&director);
    let deleted = app
        .server
        .delete(&format!("/api/v1/classrooms/{first_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&director);
    let get = app
        .server
        .get(&format!("/api/v1/classrooms/{first_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);

    let (key, value) = header(&director);
    let list = app
        .server
        .get("/api/v1/classrooms")
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&list.text())["total_items"], 1);

    let (key, value) = header(&director);
    let reuse = app
        .server
        .post("/api/v1/classrooms")
        .add_header(key, value)
        .json(&json!({ "code": "A-201" }))
        .await;
    assert_eq!(reuse.status_code(), 409);
    assert_eq!(error_code(&reuse.text()), "classroom_code_taken");
}

// ── Extras: filtros/paginación y docente sin alcance ──────────────────────

#[tokio::test]
async fn list_schedule_slots_filters_and_paginates() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-LIST", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let classroom = create_classroom(&app, &director, "A-101", None, None).await;
    let classroom_id = id_of(&classroom);
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_assigned_subject(&app, &director, &course, &math, Some(&teacher)).await;

    for (day, start, end) in [
        (1, "08:00", "09:00"),
        (2, "08:00", "09:00"),
        (2, "10:00", "11:00"),
    ] {
        create_slot_ok(
            &app,
            &director,
            &slot_payload(
                None,
                &course,
                &assigned.course_subject_id,
                &assigned.teacher_assignment_id,
                Some(&classroom_id),
                day,
                start,
                end,
            ),
        )
        .await;
    }

    let (key, value) = header(&director);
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

    let (key, value) = header(&director);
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
async fn teacher_without_assignments_sees_nothing() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "DOC-OWNER", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_assigned_subject(&app, &director, &course, &math, Some(&teacher)).await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &assigned.course_subject_id,
            &assigned.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let outsider = create_employee(&app, &director, "DOC-OUT", "teacher").await;
    let token = teacher_session(&app, &outsider, "outsider@test.edu").await;
    assert!(listed_slot_ids(&app, &token).await.is_empty());
}

// =============================================================================
// Bloque 4B — búsqueda `q` en aulas y bloques horarios
// =============================================================================

async fn get_json(app: &TestApp, token: &str, path: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app.server.get(path).add_header(key, value).await;
    (response.status_code().as_u16(), body_json(&response.text()))
}

#[tokio::test]
async fn list_classrooms_q_matches_code_and_name_case_insensitively() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let lab = create_classroom(&app, &director, "A-101", Some("Laboratorio"), None).await;
    create_classroom(&app, &director, "B-202", None, None).await;

    let (status, body) = get_json(&app, &director, "/api/v1/classrooms?q=a-101").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], lab["id"]);

    let (status, body) = get_json(&app, &director, "/api/v1/classrooms?q=LAB").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["code"], "A-101");

    let (status, body) = get_json(&app, &director, "/api/v1/classrooms?q=zzz-no-existe").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    let (status, body) = get_json(
        &app,
        &director,
        "/api/v1/classrooms?q=a-101&page=1&page_size=1",
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["total_pages"], 1);
}

#[tokio::test]
async fn list_schedule_slots_q_matches_subject_level_classroom_and_teacher() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "MARIA", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let classroom = create_classroom(&app, &director, "A-101", Some("Laboratorio"), None).await;
    let classroom_id = id_of(&classroom);

    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_assigned_subject(&app, &director, &course, &math, Some(&teacher)).await;
    let slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &assigned.course_subject_id,
            &assigned.teacher_assignment_id,
            Some(&classroom_id),
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let slot_id = id_of(&slot);

    // Materia (nombre y código autogenerado "MAT"), nivel, aula (código y
    // nombre) y docente: todos coinciden y son case-insensitive.
    for q in ["MAT", "mat", "grado", "a-101", "laboratorio", "mar"] {
        let (status, body) = get_json(
            &app,
            &director,
            &format!("/api/v1/schedule-slots?q={q}&page=1&page_size=20"),
        )
        .await;
        assert_eq!(status, 200, "q={q}");
        assert_eq!(body["total_items"], 1, "q={q}: {body}");
        assert_eq!(body["items"][0]["id"], slot_id, "q={q}");
    }

    let (status, body) = get_json(&app, &director, "/api/v1/schedule-slots?q=zzz-no-existe").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    let (status, body) = get_json(
        &app,
        &director,
        "/api/v1/schedule-slots?q=MAT&page=1&page_size=1",
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["total_pages"], 1);
}

#[tokio::test]
async fn list_schedule_slots_q_includes_slot_without_classroom() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let teacher = create_employee(&app, &director, "PEDRO", "teacher").await;
    let biology = create_subject(&app, &director, "Biología", false).await;
    // Existe un aula en la base, pero el bloque NO la usa: classroom_id = null.
    create_classroom(&app, &director, "Z-999", None, None).await;

    let course = create_course(&app, &director, &year_id, &third, None).await;
    let assigned = add_assigned_subject(&app, &director, &course, &biology, Some(&teacher)).await;
    let slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &course,
            &assigned.course_subject_id,
            &assigned.teacher_assignment_id,
            None, // sin aula
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;
    let slot_id = id_of(&slot);

    //Si el join a classrooms fuera INNER, este bloque desaparecería al buscar.
    let (status, body) = get_json(&app, &director, "/api/v1/schedule-slots?q=bio").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], slot_id);

    let (status, body) = get_json(&app, &director, "/api/v1/schedule-slots?q=pedro").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], slot_id);
}

#[tokio::test]
async fn list_schedule_slots_with_q_respects_teacher_scope() {
    let app = TestApp::spawn().await;
    let director = director_session(&app).await;
    let year = create_year(&app, &director, 2026).await;
    let year_id = id_of(&year);
    let third = level_by_number(&app, &director, "primary", 3).await;
    let mine = create_employee(&app, &director, "DOC-MINE", "teacher").await;
    let other = create_employee(&app, &director, "DOC-OTHER", "teacher").await;
    let math = create_subject(&app, &director, "Matemática", false).await;
    let physics = create_subject(&app, &director, "Física", false).await;

    let my_course = create_course(&app, &director, &year_id, &third, None).await;
    let my_assignment = add_assigned_subject(&app, &director, &my_course, &math, Some(&mine)).await;
    let my_slot = create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &my_course,
            &my_assignment.course_subject_id,
            &my_assignment.teacher_assignment_id,
            None,
            1,
            "08:00",
            "09:00",
        ),
    )
    .await;

    let other_course = create_course(&app, &director, &year_id, &third, None).await;
    let foreign =
        add_assigned_subject(&app, &director, &other_course, &physics, Some(&other)).await;
    create_slot_ok(
        &app,
        &director,
        &slot_payload(
            None,
            &other_course,
            &foreign.course_subject_id,
            &foreign.teacher_assignment_id,
            None,
            2,
            "08:00",
            "09:00",
        ),
    )
    .await;

    // El rol global sí ve el bloque ajeno con `q` ("SICA" coincide con
    // "Física" sin depender de la tilde).
    let (status, body) = get_json(&app, &director, "/api/v1/schedule-slots?q=SICA").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);

    let token = teacher_session(&app, &mine, "qscope.mine@test.edu").await;
    // Un `q` que coincide solo con el bloque fuera de alcance no lo revela.
    for q in ["SICA", "DOC-OTHER"] {
        let (status, body) = get_json(&app, &token, &format!("/api/v1/schedule-slots?q={q}")).await;
        assert_eq!(status, 200, "q={q}");
        assert_eq!(body["items"].as_array().map(Vec::len), Some(0), "q={q}");
        assert_eq!(body["total_items"], 0, "q={q}");
    }

    // Con un `q` que coincide con su propio bloque, solo ve ese.
    for q in ["MAT", "DOC-MINE"] {
        let (status, body) = get_json(&app, &token, &format!("/api/v1/schedule-slots?q={q}")).await;
        assert_eq!(status, 200, "q={q}");
        assert_eq!(body["total_items"], 1, "q={q}");
        assert_eq!(body["items"][0]["id"], id_of(&my_slot), "q={q}");
    }
}
