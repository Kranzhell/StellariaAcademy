//! Tests HTTP de matrículas: materias, cursos, materias de curso, asignaciones
//! docentes y matrículas.
//!
//! Cubren el modelo pedagógico por etapa (auto-asignación del Docente de Aula
//! en Preescolar/Primaria, reemplazo A→B, no auto-asignación en Bachillerato y
//! especialistas), el régimen derivado, año cerrado, cupos y máquina de estados
//! de las matrículas.

use axum::http::{HeaderName, HeaderValue};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::{
        course_subjects as course_subject_entity, courses as course_entity,
        enrollments as enrollment_entity,
        sea_orm_active_enums::{
            AcademicStage, EnrollmentStatus, TeacherAssignmentRole, TeacherAssignmentStatus,
        },
        teacher_assignments,
    },
    academic_levels, schedule_slots,
    users::{self, RegisterParams},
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

async fn director_session(app: &TestApp) -> (String, HeaderName, HeaderValue) {
    let login = prepare_data::init_user_login(app).await;
    let (key, value) = header(&login.token);
    (login.token, key, value)
}

/// Crea un usuario vinculado a un empleado docente y devuelve su token.
async fn teacher_session(app: &TestApp, employee_id: &str, email: &str) -> String {
    let local = email.split('@').next().unwrap_or("docente");
    let alias: String = local
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: format!("u_{alias}"),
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
    let levels = body.as_array().expect("levels should be an array");
    levels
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
        // Etapa Preescolar: los cursos de estos tests son de Primaria, así
        // que la auto-propagación de materias no altera los fixtures.
        .json(&json!({
            "name": name,
            "is_specialty": is_specialty,
            "applies_to_preschool": true,
            "applies_to_primary": false
        }))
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
    homeroom_teacher_id: Option<&str>,
    max_capacity: i32,
) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": level_id,
            "homeroom_teacher_id": homeroom_teacher_id,
            "max_capacity": max_capacity
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create course failed ({status}): {body}");
    body_json(&body)
}

/// Lee un JSON por `GET` y devuelve el código HTTP junto con el cuerpo.
async fn get_json(app: &TestApp, token: &str, path: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app.server.get(path).add_header(key, value).await;
    (response.status_code().as_u16(), body_json(&response.text()))
}

/// Busca el id de la materia de curso cuyo `subject_id` coincide.
fn course_subject_id_for(subjects: &Value, subject_id: &str) -> String {
    subjects["items"]
        .as_array()
        .expect("course subjects items")
        .iter()
        .find(|item| item["subject_id"] == subject_id)
        .and_then(|item| item["id"].as_str())
        .expect("course subject for subject")
        .to_string()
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

async fn create_student(app: &TestApp, token: &str, code: &str) -> Value {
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
    body_json(&body)
}

async fn create_enrollment(app: &TestApp, token: &str, student_id: &str, course_id: &str) -> Value {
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
    body_json(&body)
}

async fn assignments_for_course_subject(
    app: &TestApp,
    course_subject_id: &str,
) -> Vec<teacher_assignments::Model> {
    teacher_assignments::Entity::find()
        .filter(teacher_assignments::Column::CourseSubjectId.eq(uuid(course_subject_id)))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .all(&app.app_context.db)
        .await
        .expect("teacher assignments query")
}

fn active_primary(assignments: &[teacher_assignments::Model]) -> Vec<&teacher_assignments::Model> {
    assignments
        .iter()
        .filter(|assignment| {
            assignment.role == TeacherAssignmentRole::Primary
                && assignment.status == TeacherAssignmentStatus::Active
        })
        .collect()
}

/// POST JSON que devuelve el status y el cuerpo parseado.
async fn post_json(app: &TestApp, token: &str, path: &str, payload: &Value) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(path)
        .add_header(key, value)
        .json(payload)
        .await;
    (response.status_code().as_u16(), body_json(&response.text()))
}

/// Crea una materia con etapas explícitas (sin `code` manual).
async fn create_subject_with_stages(
    app: &TestApp,
    token: &str,
    name: &str,
    is_specialty: bool,
    preschool: bool,
    primary: bool,
) -> Value {
    let (status, body) = post_json(
        app,
        token,
        "/api/v1/subjects",
        &json!({
            "name": name,
            "is_specialty": is_specialty,
            "applies_to_preschool": preschool,
            "applies_to_primary": primary
        }),
    )
    .await;
    assert_eq!(status, 201, "create subject failed ({status}): {body}");
    body
}

// ── Materias ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn create_subject_returns_201_without_grading_scale() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let (key, value) = header(&token);
    let response = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        .json(&json!({
            "code": "MAT-01",
            "name": "Matemática",
            "is_specialty": false,
            "report_card_order": 1
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body = body_json(&response.text());
    assert_eq!(body["code"], "MAT-01");
    assert_eq!(body["name"], "Matemática");
    assert_eq!(body["is_specialty"], false);
    assert_eq!(body["report_card_order"], 1);
    assert!(
        body.get("grading_scale").is_none() && body.get("default_grading_scale").is_none(),
        "la escala no es un campo de la materia"
    );
}

#[tokio::test]
async fn create_subject_rejects_duplicate_code_and_name() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    create_subject(&app, &token, "Matemática", false).await;

    let (key, value) = header(&token);
    let duplicate_name = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        .json(&json!({ "name": "Matemática" }))
        .await;
    assert_eq!(duplicate_name.status_code(), 409);
    assert_eq!(error_code(&duplicate_name.text()), "subject_name_taken");

    let (key, value) = header(&token);
    let first_with_code = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        .json(&json!({ "code": "ING-01", "name": "Inglés" }))
        .await;
    assert_eq!(first_with_code.status_code(), 201);

    let (key, value) = header(&token);
    let duplicate_code = app
        .server
        .post("/api/v1/subjects")
        .add_header(key, value)
        .json(&json!({ "code": "ING-01", "name": "Inglés II" }))
        .await;
    assert_eq!(duplicate_code.status_code(), 409);
    assert_eq!(error_code(&duplicate_code.text()), "subject_code_taken");
}

#[tokio::test]
async fn list_subjects_paginates_and_filters_by_specialty() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    create_subject(&app, &token, "Matemática", false).await;
    create_subject(&app, &token, "Música", true).await;
    create_subject(&app, &token, "Ciencias", false).await;

    let (key, value) = header(&token);
    let response = app
        .server
        .get("/api/v1/subjects?page=1&page_size=2&is_specialty=false")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(body["total_items"], 2);
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 2);
}

// ── Etapas de materia en columnas ──────────────────────────────────────────

#[tokio::test]
async fn subject_stage_flags_are_persisted() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let both =
        create_subject_with_stages(&app, &token, "Lengua y Literatura", false, true, true).await;
    assert_eq!(both["code"], "LYL");
    assert_eq!(both["applies_to_preschool"], true);
    assert_eq!(both["applies_to_primary"], true);
    assert!(
        both.get("scope").is_none(),
        "el alcance ya no se deriva del código"
    );

    let primary_only =
        create_subject_with_stages(&app, &token, "Matemática", false, false, true).await;
    assert_eq!(primary_only["code"], "MAT");
    assert_eq!(primary_only["applies_to_preschool"], false);
    assert_eq!(primary_only["applies_to_primary"], true);

    let preschool_only =
        create_subject_with_stages(&app, &token, "Ciencias Naturales", false, true, false).await;
    assert_eq!(preschool_only["code"], "CN");
    assert_eq!(preschool_only["applies_to_preschool"], true);
    assert_eq!(preschool_only["applies_to_primary"], false);

    // El código manual sigue aceptándose si es un mnemónico limpio.
    let (status, custom) = post_json(
        &app,
        &token,
        "/api/v1/subjects",
        &json!({ "code": "MUS", "name": "Música", "applies_to_preschool": true, "applies_to_primary": false }),
    )
    .await;
    assert_eq!(status, 201, "{custom}");
    assert_eq!(custom["code"], "MUS");
}

#[tokio::test]
async fn list_subjects_filters_by_stage_in_sql() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    create_subject_with_stages(&app, &token, "Lengua y Literatura", false, true, true).await;
    create_subject_with_stages(&app, &token, "Matemática", false, false, true).await;
    create_subject_with_stages(&app, &token, "Ciencias Naturales", false, true, false).await;

    let (_, primary) = get_json(
        &app,
        &token,
        "/api/v1/subjects?stage=primary&page=1&page_size=10",
    )
    .await;
    let names: Vec<&str> = primary["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    assert!(
        names.contains(&"Lengua y Literatura"),
        "ambas etapas: {names:?}"
    );
    assert!(names.contains(&"Matemática"), "solo Primaria: {names:?}");
    assert!(
        !names.contains(&"Ciencias Naturales"),
        "solo Preescolar: {names:?}"
    );

    let (_, preschool) = get_json(
        &app,
        &token,
        "/api/v1/subjects?stage=preschool&page=1&page_size=10",
    )
    .await;
    let names: Vec<&str> = preschool["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    assert!(names.contains(&"Lengua y Literatura"));
    assert!(names.contains(&"Ciencias Naturales"));
    assert!(!names.contains(&"Matemática"));

    // Bachillerato está apagado: el filtro se rechaza en vez de devolver vacío.
    let (status, _) = get_json(
        &app,
        &token,
        "/api/v1/subjects?stage=high_school&page=1&page_size=10",
    )
    .await;
    assert_eq!(status, 400);

    let (status, _) = get_json(
        &app,
        &token,
        "/api/v1/subjects?stage=bogus&page=1&page_size=10",
    )
    .await;
    assert_eq!(status, 400, "la etapa debe ser oficial");
}

#[tokio::test]
async fn subject_code_rejects_stage_tokens() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    for (code, name) in [
        ("MAT.PRI", "Matemática Primaria"),
        ("LEN.PRE.PRI", "Lengua"),
        ("MAT.BAC3", "Bachillerato"),
        ("MAT.", "Segmento vacío"),
    ] {
        let (key, value) = header(&token);
        let response = app
            .server
            .post("/api/v1/subjects")
            .add_header(key, value)
            .json(&json!({ "code": code, "name": name }))
            .await;
        assert_eq!(response.status_code(), 400, "code {code}");
        assert_eq!(error_code(&response.text()), "validation_error");
    }
}

#[tokio::test]
async fn update_and_soft_delete_subject() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let subject = create_subject(&app, &token, "Matemática", false).await;
    let id = id_of(&subject);

    let (key, value) = header(&token);
    let updated = app
        .server
        .patch(&format!("/api/v1/subjects/{id}"))
        .add_header(key, value)
        .json(&json!({ "name": "Matemática Aplicada", "is_specialty": true }))
        .await;
    assert_eq!(updated.status_code(), 200);
    let body = body_json(&updated.text());
    assert_eq!(body["name"], "Matemática Aplicada");
    assert_eq!(body["is_specialty"], true);

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/subjects/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let list = app
        .server
        .get("/api/v1/subjects")
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&list.text())["total_items"], 0);

    let (key, value) = header(&token);
    let get = app
        .server
        .get(&format!("/api/v1/subjects/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);
}

// ── Cursos y régimen derivado ──────────────────────────────────────────────

#[tokio::test]
async fn course_derives_grading_regime_from_stage() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let preschool = level_id(&app, &token, "preschool").await;
    let primary = level_id(&app, &token, "primary").await;

    let preschool_course = create_course(&app, &token, &year_id, &preschool, None, 30).await;
    assert_eq!(preschool_course["grading_regime"], "descriptive");
    assert_eq!(preschool_course["academic_level"]["stage"], "preschool");
    assert_eq!(
        preschool_course["school_year"]["code"],
        format!("{}-{}", 2026, 2027)
    );
    assert!(
        preschool_course.get("grading_scale").is_none(),
        "el curso no recibe escala manual"
    );

    let primary_course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(primary_course["grading_regime"], "qualitative_primary");
}

#[tokio::test]
async fn course_creation_is_blocked_on_high_school_levels() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    // Fuera del alcance ya no se lista: se toma el id de la fila sembrada.
    let high_school = academic_levels::Entity::find()
        .filter(academic_levels::Column::Stage.eq(AcademicStage::HighSchool))
        .one(&app.app_context.db)
        .await
        .expect("high school level query")
        .expect("high school level")
        .id
        .to_string();

    let (key, value) = header(&token);
    let response = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": high_school,
            "max_capacity": 30
        }))
        .await;
    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "academic_level_inactive");
}

#[tokio::test]
async fn course_creation_is_blocked_on_inactive_levels() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/academic-levels/{primary}"))
        .add_header(key, value)
        .json(&json!({ "is_active": false }))
        .await;
    assert_eq!(patched.status_code(), 200);

    let (key, value) = header(&token);
    let response = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "max_capacity": 30
        }))
        .await;
    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "academic_level_inactive");
}

#[tokio::test]
async fn create_course_auto_assigns_unique_then_promotes_to_a_and_b() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    let first = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(first["section"], "U", "la primera sección es única");
    let first_id = id_of(&first);

    let second = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(second["section"], "B", "la segunda sección es B");

    let (status, promoted) = get_json(&app, &token, &format!("/api/v1/courses/{first_id}")).await;
    assert_eq!(status, 200);
    assert_eq!(promoted["section"], "A", "la sección única se promueve a A");
    assert_eq!(promoted["id"], first_id, "la promoción conserva el id");

    let third = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(
        third["section"], "C",
        "la tercera sección toma la letra libre"
    );
}

#[tokio::test]
async fn promoting_a_unique_section_preserves_its_content() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;

    let course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let course_id = id_of(&course);
    let subject = create_subject(&app, &token, "Matemática", false).await;
    let course_subject = add_course_subject(
        &app,
        &token,
        &course_id,
        &id_of(&subject),
        Some(&id_of(&teacher)),
    )
    .await;
    let student = create_student(&app, &token, "EST-001").await;
    create_enrollment(&app, &token, &id_of(&student), &course_id).await;

    let second = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(second["section"], "B");

    let (status, promoted) = get_json(&app, &token, &format!("/api/v1/courses/{course_id}")).await;
    assert_eq!(status, 200);
    assert_eq!(promoted["section"], "A");

    let (status, subjects) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=10"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(subjects["total_items"], 1, "la materia sigue en el curso");
    assert_eq!(subjects["items"][0]["id"], id_of(&course_subject));

    let (status, enrollments) = get_json(
        &app,
        &token,
        &format!("/api/v1/enrollments?course_id={course_id}&page=1&page_size=10"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        enrollments["total_items"], 1,
        "la matrícula sigue en el curso"
    );
}

#[tokio::test]
async fn create_course_normalizes_legacy_unique_sections() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    // Estado legado: una sección `U` conviviendo con una `A`.
    let legacy_unique = insert_legacy_course(&app, &year_id, &primary, "U").await;
    insert_legacy_course(&app, &year_id, &primary, "A").await;

    let created = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(created["section"], "C", "la nueva toma la letra libre");

    let (status, normalized) =
        get_json(&app, &token, &format!("/api/v1/courses/{legacy_unique}")).await;
    assert_eq!(status, 200);
    assert_eq!(
        normalized["section"], "B",
        "la U legada se normaliza a la primera letra libre"
    );
}

/// Inserta un curso directamente en la base para reproducir datos legados.
async fn insert_legacy_course(
    app: &TestApp,
    year_id: &str,
    level_id: &str,
    section: &str,
) -> String {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let id = Uuid::new_v4();
    course_entity::ActiveModel {
        id: ActiveValue::Set(id),
        school_year_id: ActiveValue::Set(uuid(year_id)),
        academic_level_id: ActiveValue::Set(uuid(level_id)),
        section: ActiveValue::Set(section.to_string()),
        homeroom_teacher_id: ActiveValue::Set(None),
        max_capacity: ActiveValue::Set(30),
        assistant_teacher_id: ActiveValue::Set(None),
        substitute_teacher_id: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&app.app_context.db)
    .await
    .expect("legacy course should be inserted");
    id.to_string()
}

#[tokio::test]
async fn create_course_rejects_when_letters_are_exhausted() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    // 1 sección única + 25 letras (A..T y V..Z; la U está reservada).
    for _ in 0..25 {
        create_course(&app, &token, &year_id, &primary, None, 30).await;
    }

    let (key, value) = header(&token);
    let overflow = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary
        }))
        .await;
    assert_eq!(overflow.status_code(), 409);
    assert_eq!(error_code(&overflow.text()), "course_max_sections_reached");
}

#[tokio::test]
async fn create_course_rejects_invalid_capacity() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    let (key, value) = header(&token);
    let invalid_capacity = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "max_capacity": 0
        }))
        .await;
    assert_eq!(invalid_capacity.status_code(), 400);
    assert_eq!(error_code(&invalid_capacity.text()), "validation_error");
}

#[tokio::test]
async fn deleting_a_section_renumbers_the_last_one_to_unique() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    let first = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let second = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let third = create_course(&app, &token, &year_id, &primary, None, 30).await;

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/courses/{}", id_of(&third)))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    // Quedan A y B: nadie se renumera.
    let (_, first_course) =
        get_json(&app, &token, &format!("/api/v1/courses/{}", id_of(&first))).await;
    let (_, second_course) =
        get_json(&app, &token, &format!("/api/v1/courses/{}", id_of(&second))).await;
    assert_eq!(first_course["section"], "A");
    assert_eq!(second_course["section"], "B");

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/courses/{}", id_of(&second)))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    // Queda una sola sección: recupera la letra única.
    let (_, last_course) =
        get_json(&app, &token, &format!("/api/v1/courses/{}", id_of(&first))).await;
    assert_eq!(last_course["section"], "U");
}

// ── Pensum heredado por sección ────────────────────────────────────────────

#[tokio::test]
async fn new_section_inherits_the_sibling_pensum() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;

    let first = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let subject = create_subject(&app, &token, "Matemática", false).await;
    add_course_subject(&app, &token, &id_of(&first), &id_of(&subject), None).await;

    let second = create_course(&app, &token, &year_id, &primary, None, 30).await;
    assert_eq!(second["section"], "B");
    assert_eq!(second["copied_from_course_id"], id_of(&first));
    assert_eq!(second["copied_course_subjects"], 1);

    let (status, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&second)
        ),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(subjects["total_items"], 1);
    assert_eq!(subjects["items"][0]["subject_id"], id_of(&subject));
    assert_eq!(subjects["items"][0]["weekly_hours"], 4);
}

#[tokio::test]
async fn new_section_inherits_from_the_previous_school_year_when_needed() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let first_year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;

    let previous = create_course(&app, &token, &id_of(&first_year), &primary, None, 30).await;
    let subject = create_subject(&app, &token, "Ciencias Naturales", false).await;
    add_course_subject(&app, &token, &id_of(&previous), &id_of(&subject), None).await;

    let second_year = create_year(&app, &token, 2027).await;
    let next = create_course(&app, &token, &id_of(&second_year), &primary, None, 30).await;
    assert_eq!(next["section"], "U");
    assert_eq!(next["copied_from_course_id"], id_of(&previous));
    assert_eq!(next["copied_course_subjects"], 1);

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&next)
        ),
    )
    .await;
    assert_eq!(subjects["items"][0]["subject_id"], id_of(&subject));
}

#[tokio::test]
async fn inherited_regular_subjects_get_the_new_homeroom_assignment() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let previous_teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let new_teacher = create_employee(&app, &token, "DOC-002", "teacher").await;

    let first = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&previous_teacher)),
        30,
    )
    .await;
    let regular = create_subject(&app, &token, "Matemática", false).await;
    let specialty = create_subject(&app, &token, "Música", true).await;
    add_course_subject(&app, &token, &id_of(&first), &id_of(&regular), None).await;
    add_course_subject(&app, &token, &id_of(&first), &id_of(&specialty), None).await;

    let second = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&new_teacher)),
        30,
    )
    .await;
    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&second)
        ),
    )
    .await;

    let inherited_regular = course_subject_id_for(&subjects, &id_of(&regular));
    let inherited_specialty = course_subject_id_for(&subjects, &id_of(&specialty));

    let regular_assignments = assignments_for_course_subject(&app, &inherited_regular).await;
    let primaries = active_primary(&regular_assignments);
    assert_eq!(primaries.len(), 1);
    assert_eq!(primaries[0].employee_id, uuid(&id_of(&new_teacher)));

    assert!(
        assignments_for_course_subject(&app, &inherited_specialty)
            .await
            .is_empty(),
        "las especialidades heredadas no se auto-asignan"
    );
}

#[tokio::test]
async fn new_section_without_a_pensum_source_uses_the_catalog() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let math = create_subject_with_stages(&app, &token, "Matemática", false, false, true).await;

    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    assert_eq!(course["copied_course_subjects"], 0);
    assert!(course["copied_from_course_id"].is_null());
    assert_eq!(course["populated_course_subjects"], 1);
    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&course)
        ),
    )
    .await;
    assert_eq!(subjects["total_items"], 1);
    let _ = course_subject_id_for(&subjects, &id_of(&math));
}

#[tokio::test]
async fn course_homeroom_must_be_an_active_teaching_employee() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let administrative = create_employee(&app, &token, "ADM-001", "administrative").await;

    let (key, value) = header(&token);
    let not_eligible = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": id_of(&administrative)
        }))
        .await;
    assert_eq!(not_eligible.status_code(), 409);
    assert_eq!(
        error_code(&not_eligible.text()),
        "employee_not_eligible_for_teaching"
    );

    let (key, value) = header(&token);
    let missing = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": Uuid::new_v4()
        }))
        .await;
    assert_eq!(missing.status_code(), 404);

    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/employees/{}", id_of(&teacher)))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let inactive = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": id_of(&teacher)
        }))
        .await;
    assert_eq!(inactive.status_code(), 409);
    assert_eq!(error_code(&inactive.text()), "employee_not_active");
}

#[tokio::test]
async fn list_courses_filters_by_year_level_and_homeroom() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    create_course(&app, &token, &year_id, &primary, Some(&id_of(&teacher)), 30).await;
    create_course(&app, &token, &year_id, &primary, None, 30).await;

    let (key, value) = header(&token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses?school_year_id={year_id}&homeroom_teacher_id={}",
            id_of(&teacher)
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["section"], "A");
    // El summary incluye el nombre legible del docente de aula, no solo su id.
    assert_eq!(
        body["items"][0]["homeroom_teacher"]["first_names"],
        "Empleado DOC-001"
    );
    assert_eq!(body["items"][0]["homeroom_teacher"]["last_names"], "Prueba");
}

/// Fixture de alcance docente: un curso de equipo de aula, un curso donde el
/// especialista solo tiene una asignación directa y un curso totalmente ajeno.
struct ScopeFixture {
    year_id: String,
    team_course: String,
    specialty_course: String,
    foreign_course: String,
    guide: String,
    assistant: String,
    substitute: String,
    specialist: String,
}

async fn setup_teacher_scope_fixture(app: &TestApp, token: &str) -> ScopeFixture {
    let year_id = id_of(&create_year(app, token, 2026).await);
    let primary = level_id(app, token, "primary").await;
    let guide = id_of(&create_employee(app, token, "SCOPE-G", "teacher").await);
    let assistant = id_of(&create_employee(app, token, "SCOPE-A", "teacher").await);
    let substitute = id_of(&create_employee(app, token, "SCOPE-S", "teacher").await);
    let specialist = id_of(&create_employee(app, token, "SCOPE-ESP", "teacher").await);
    let outsider_a = id_of(&create_employee(app, token, "SCOPE-OA", "teacher").await);
    let outsider_b = id_of(&create_employee(app, token, "SCOPE-OB", "teacher").await);

    let (status, body) = create_course_with_team(
        app,
        token,
        &year_id,
        &primary,
        Some(&guide),
        Some(&assistant),
        Some(&substitute),
    )
    .await;
    assert_eq!(status, 201, "team course: {body}");
    let team_course = id_of(&body);

    let (status, body) = create_course_with_team(
        app,
        token,
        &year_id,
        &primary,
        Some(&outsider_a),
        None,
        None,
    )
    .await;
    assert_eq!(status, 201, "specialty course: {body}");
    let specialty_course = id_of(&body);

    let (status, body) = create_course_with_team(
        app,
        token,
        &year_id,
        &primary,
        Some(&outsider_b),
        None,
        None,
    )
    .await;
    assert_eq!(status, 201, "foreign course: {body}");
    let foreign_course = id_of(&body);

    let music = create_subject(app, token, "Música de alcance", true).await;
    add_course_subject(
        app,
        token,
        &specialty_course,
        &id_of(&music),
        Some(&specialist),
    )
    .await;

    ScopeFixture {
        year_id,
        team_course,
        specialty_course,
        foreign_course,
        guide,
        assistant,
        substitute,
        specialist,
    }
}

#[tokio::test]
async fn list_courses_limits_teacher_to_own_team_and_assigned_courses() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let fixture = setup_teacher_scope_fixture(&app, &token).await;
    let path = format!(
        "/api/v1/courses?school_year_id={}&page=1&page_size=50",
        fixture.year_id
    );

    let (status, body) = get_json(&app, &token, &path).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 3, "el rol global no se recorta");

    for (employee, email, expected) in [
        (
            fixture.guide.as_str(),
            "scope-guide@test.edu",
            vec![fixture.team_course.as_str()],
        ),
        (
            fixture.assistant.as_str(),
            "scope-assistant@test.edu",
            vec![fixture.team_course.as_str()],
        ),
        (
            fixture.substitute.as_str(),
            "scope-substitute@test.edu",
            vec![fixture.team_course.as_str()],
        ),
        (
            fixture.specialist.as_str(),
            "scope-specialist@test.edu",
            vec![fixture.specialty_course.as_str()],
        ),
    ] {
        let teacher_token = teacher_session(&app, employee, email).await;
        let (status, body) = get_json(&app, &teacher_token, &path).await;
        assert_eq!(status, 200, "{email}");
        let mut ids: Vec<String> = body["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(id_of)
            .collect();
        ids.sort();
        let mut expected: Vec<String> = expected.into_iter().map(str::to_string).collect();
        expected.sort();
        assert_eq!(ids, expected, "alcance de cursos incorrecto para {email}");
        assert!(!ids.contains(&fixture.foreign_course));
    }
}

#[tokio::test]
async fn list_enrollments_limits_teacher_to_visible_courses() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let fixture = setup_teacher_scope_fixture(&app, &token).await;

    let team_student = create_student(&app, &token, "SCOPE-E1").await;
    let specialty_student = create_student(&app, &token, "SCOPE-E2").await;
    let foreign_student = create_student(&app, &token, "SCOPE-E3").await;
    let team_enrollment =
        id_of(&create_enrollment(&app, &token, &id_of(&team_student), &fixture.team_course).await);
    let specialty_enrollment = id_of(
        &create_enrollment(
            &app,
            &token,
            &id_of(&specialty_student),
            &fixture.specialty_course,
        )
        .await,
    );
    let foreign_enrollment = id_of(
        &create_enrollment(
            &app,
            &token,
            &id_of(&foreign_student),
            &fixture.foreign_course,
        )
        .await,
    );

    let path = format!(
        "/api/v1/enrollments?school_year_id={}&page=1&page_size=50",
        fixture.year_id
    );
    let (status, body) = get_json(&app, &token, &path).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 3, "el rol global no se recorta");

    for (employee, email, expected) in [
        (
            fixture.guide.as_str(),
            "enroll-guide@test.edu",
            vec![team_enrollment.as_str()],
        ),
        (
            fixture.assistant.as_str(),
            "enroll-assistant@test.edu",
            vec![team_enrollment.as_str()],
        ),
        (
            fixture.substitute.as_str(),
            "enroll-substitute@test.edu",
            vec![team_enrollment.as_str()],
        ),
        (
            fixture.specialist.as_str(),
            "enroll-specialist@test.edu",
            vec![specialty_enrollment.as_str()],
        ),
    ] {
        let teacher_token = teacher_session(&app, employee, email).await;
        let (status, body) = get_json(&app, &teacher_token, &path).await;
        assert_eq!(status, 200, "{email}");
        let mut ids: Vec<String> = body["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(id_of)
            .collect();
        ids.sort();
        let mut expected: Vec<String> = expected.into_iter().map(str::to_string).collect();
        expected.sort();
        assert_eq!(
            ids, expected,
            "alcance de matrículas incorrecto para {email}"
        );
        assert!(!ids.contains(&foreign_enrollment));
    }
}

// ── Auto-asignación por etapa ──────────────────────────────────────────────

#[tokio::test]
async fn primary_course_auto_assigns_homeroom_to_regular_subjects_only() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let teacher_id = id_of(&teacher);
    let course = create_course(&app, &token, &id_of(&year), &primary, Some(&teacher_id), 30).await;
    let course_id = id_of(&course);
    let regular = create_subject(&app, &token, "Matemática", false).await;
    let specialty = create_subject(&app, &token, "Música", true).await;

    let regular_cs = add_course_subject(&app, &token, &course_id, &id_of(&regular), None).await;
    let specialty_cs = add_course_subject(&app, &token, &course_id, &id_of(&specialty), None).await;

    let regular_assignments = assignments_for_course_subject(&app, &id_of(&regular_cs)).await;
    let primary_assignments = active_primary(&regular_assignments);
    assert_eq!(primary_assignments.len(), 1);
    assert_eq!(primary_assignments[0].employee_id, uuid(&teacher_id));
    assert_eq!(
        primary_assignments[0].valid_from,
        Some(chrono::Local::now().date_naive())
    );

    let specialty_assignments = assignments_for_course_subject(&app, &id_of(&specialty_cs)).await;
    assert!(
        specialty_assignments.is_empty(),
        "las especialidades nunca se auto-asignan"
    );

    // La respuesta HTTP de la asignación trae docente, materia y curso legibles.
    let (key, value) = header(&token);
    let listed = app
        .server
        .get(&format!(
            "/api/v1/teacher-assignments?course_subject_id={}&page=1&page_size=10",
            id_of(&regular_cs)
        ))
        .add_header(key, value)
        .await;
    assert_eq!(listed.status_code(), 200);
    let body = body_json(&listed.text());
    assert_eq!(
        body["items"][0]["employee"]["first_names"],
        "Empleado DOC-001"
    );
    assert_eq!(body["items"][0]["employee"]["last_names"], "Prueba");
    assert_eq!(
        body["items"][0]["course_subject"]["subject_name"],
        "Matemática"
    );
    assert_eq!(body["items"][0]["course_subject"]["course"]["section"], "U");
}

#[tokio::test]
async fn setting_homeroom_later_fills_existing_regular_subjects() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let course_id = id_of(&course);
    let regular = create_subject(&app, &token, "Ciencias", false).await;
    let specialty = create_subject(&app, &token, "Educación Física", true).await;
    let regular_cs = add_course_subject(&app, &token, &course_id, &id_of(&regular), None).await;
    let specialty_cs = add_course_subject(&app, &token, &course_id, &id_of(&specialty), None).await;

    assert!(
        assignments_for_course_subject(&app, &id_of(&regular_cs))
            .await
            .is_empty()
    );

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/courses/{course_id}"))
        .add_header(key, value)
        .json(&json!({ "homeroom_teacher_id": id_of(&teacher) }))
        .await;
    assert_eq!(patched.status_code(), 200);

    let regular_assignments = assignments_for_course_subject(&app, &id_of(&regular_cs)).await;
    assert_eq!(active_primary(&regular_assignments).len(), 1);
    assert!(
        assignments_for_course_subject(&app, &id_of(&specialty_cs))
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn explicit_teacher_wins_over_homeroom_auto_assignment() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-001", "teacher").await;
    let explicit = create_employee(&app, &token, "DOC-002", "teacher").await;
    let course = create_course(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&homeroom)),
        30,
    )
    .await;
    let subject = create_subject(&app, &token, "Ciencias", false).await;

    let course_subject = add_course_subject(
        &app,
        &token,
        &id_of(&course),
        &id_of(&subject),
        Some(&id_of(&explicit)),
    )
    .await;

    let assignments = assignments_for_course_subject(&app, &id_of(&course_subject)).await;
    let primary_assignments = active_primary(&assignments);
    assert_eq!(primary_assignments.len(), 1);
    assert_eq!(primary_assignments[0].employee_id, uuid(&id_of(&explicit)));
}

#[tokio::test]
async fn replacing_homeroom_inactivates_previous_primary_and_keeps_specialists() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let previous = create_employee(&app, &token, "DOC-001", "teacher").await;
    let replacement = create_employee(&app, &token, "DOC-002", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-003", "teacher").await;

    let course = create_course(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&previous)),
        30,
    )
    .await;
    let course_id = id_of(&course);

    let math = create_subject(&app, &token, "Matemática", false).await;
    let science = create_subject(&app, &token, "Ciencias", false).await;
    let music = create_subject(&app, &token, "Música", true).await;

    let math_cs = add_course_subject(&app, &token, &course_id, &id_of(&math), None).await;
    let science_cs = add_course_subject(&app, &token, &course_id, &id_of(&science), None).await;
    let music_cs = add_course_subject(
        &app,
        &token,
        &course_id,
        &id_of(&music),
        Some(&id_of(&specialist)),
    )
    .await;

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/courses/{course_id}"))
        .add_header(key, value)
        .json(&json!({ "homeroom_teacher_id": id_of(&replacement) }))
        .await;
    assert_eq!(patched.status_code(), 200);

    let today = chrono::Local::now().date_naive();
    let previous_id = uuid(&id_of(&previous));
    for (label, course_subject_id) in [("math", id_of(&math_cs)), ("science", id_of(&science_cs))] {
        let assignments = assignments_for_course_subject(&app, &course_subject_id).await;
        let primary = active_primary(&assignments);
        assert_eq!(primary.len(), 1, "{label}: un solo primary activo");
        assert_eq!(primary[0].employee_id, uuid(&id_of(&replacement)));

        let previous_rows: Vec<_> = assignments
            .iter()
            .filter(|assignment| assignment.employee_id == previous_id)
            .collect();
        assert_eq!(previous_rows.len(), 1);
        assert_eq!(previous_rows[0].status, TeacherAssignmentStatus::Inactive);
        assert_eq!(previous_rows[0].valid_until, Some(today));
    }

    let music_assignments = assignments_for_course_subject(&app, &id_of(&music_cs)).await;
    let music_primary = active_primary(&music_assignments);
    assert_eq!(music_primary.len(), 1);
    assert_eq!(
        music_primary[0].employee_id,
        uuid(&id_of(&specialist)),
        "el especialista queda intacto"
    );
}

// ── Materias de curso ──────────────────────────────────────────────────────

#[tokio::test]
async fn course_subject_routes_use_course_subject_id() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let course_id = id_of(&course);
    let subject = create_subject(&app, &token, "Química", false).await;
    let course_subject = add_course_subject(&app, &token, &course_id, &id_of(&subject), None).await;
    let course_subject_id = id_of(&course_subject);
    assert_ne!(course_subject_id, id_of(&subject));

    let (key, value) = header(&token);
    let get = app
        .server
        .get(&format!(
            "/api/v1/courses/{course_id}/subjects/{course_subject_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 200);
    assert_eq!(body_json(&get.text())["subject"]["name"], "Química");

    let (key, value) = header(&token);
    let by_subject_id = app
        .server
        .get(&format!(
            "/api/v1/courses/{course_id}/subjects/{}",
            id_of(&subject)
        ))
        .add_header(key, value)
        .await;
    assert_eq!(by_subject_id.status_code(), 404);

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!(
            "/api/v1/courses/{course_id}/subjects/{course_subject_id}"
        ))
        .add_header(key, value)
        .json(&json!({ "weekly_hours": 6 }))
        .await;
    assert_eq!(patched.status_code(), 200);
    assert_eq!(body_json(&patched.text())["weekly_hours"], 6);

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!(
            "/api/v1/courses/{course_id}/subjects/{course_subject_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let list = app
        .server
        .get(&format!("/api/v1/courses/{course_id}/subjects"))
        .add_header(key, value)
        .await;
    assert_eq!(body_json(&list.text())["total_items"], 0);
}

#[tokio::test]
async fn course_subject_rejects_duplicate_subject() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let subject = create_subject(&app, &token, "Química", false).await;
    add_course_subject(&app, &token, &id_of(&course), &id_of(&subject), None).await;

    let (key, value) = header(&token);
    let duplicate = app
        .server
        .post(&format!("/api/v1/courses/{}/subjects", id_of(&course)))
        .add_header(key, value)
        .json(&json!({ "subject_id": id_of(&subject) }))
        .await;
    assert_eq!(duplicate.status_code(), 409);
    assert_eq!(
        error_code(&duplicate.text()),
        "course_subject_already_in_course"
    );
}

// ── Asignaciones docentes ──────────────────────────────────────────────────

#[tokio::test]
async fn teacher_assignment_unique_primary_and_duplicate_rules() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let subject = create_subject(&app, &token, "Física", false).await;
    let course_subject =
        add_course_subject(&app, &token, &id_of(&course), &id_of(&subject), None).await;
    let course_subject_id = id_of(&course_subject);
    let first = create_employee(&app, &token, "DOC-001", "teacher").await;
    let second = create_employee(&app, &token, "DOC-002", "teacher").await;

    let (key, value) = header(&token);
    let created = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": course_subject_id,
            "employee_id": id_of(&first),
            "role": "primary"
        }))
        .await;
    assert_eq!(created.status_code(), 201);
    let created_body = body_json(&created.text());
    assert_eq!(created_body["role"], "primary");
    assert_eq!(created_body["status"], "active");
    assert_eq!(created_body["workload_percentage"], "100.00");

    let (key, value) = header(&token);
    let second_primary = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": course_subject_id,
            "employee_id": id_of(&second)
        }))
        .await;
    assert_eq!(second_primary.status_code(), 409);
    assert_eq!(
        error_code(&second_primary.text()),
        "teacher_assignment_multiple_primary"
    );

    let (key, value) = header(&token);
    let co_teacher = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": course_subject_id,
            "employee_id": id_of(&first),
            "role": "co_teacher"
        }))
        .await;
    assert_eq!(co_teacher.status_code(), 201);

    let (key, value) = header(&token);
    let duplicate = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": course_subject_id,
            "employee_id": id_of(&first),
            "role": "co_teacher"
        }))
        .await;
    assert_eq!(duplicate.status_code(), 409);
    assert_eq!(
        error_code(&duplicate.text()),
        "teacher_assignment_duplicate"
    );
}

#[tokio::test]
async fn inactivating_teacher_assignment_sets_valid_until_today() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let subject = create_subject(&app, &token, "Física", false).await;
    let course_subject =
        add_course_subject(&app, &token, &id_of(&course), &id_of(&subject), None).await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;

    let (key, value) = header(&token);
    let created = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": id_of(&course_subject),
            "employee_id": id_of(&teacher)
        }))
        .await;
    assert_eq!(created.status_code(), 201);
    let assignment_id = id_of(&body_json(&created.text()));

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/teacher-assignments/{assignment_id}"))
        .add_header(key, value)
        .json(&json!({ "status": "inactive" }))
        .await;
    assert_eq!(patched.status_code(), 200);
    let body = body_json(&patched.text());
    assert_eq!(body["status"], "inactive");
    assert_eq!(
        body["valid_until"],
        chrono::Local::now().date_naive().to_string()
    );
}

#[tokio::test]
async fn teacher_assignment_rejects_non_teaching_employee_and_invalid_workload() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let subject = create_subject(&app, &token, "Física", false).await;
    let course_subject =
        add_course_subject(&app, &token, &id_of(&course), &id_of(&subject), None).await;
    let administrative = create_employee(&app, &token, "ADM-001", "administrative").await;

    let (key, value) = header(&token);
    let not_eligible = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": id_of(&course_subject),
            "employee_id": id_of(&administrative)
        }))
        .await;
    assert_eq!(not_eligible.status_code(), 409);
    assert_eq!(
        error_code(&not_eligible.text()),
        "employee_not_eligible_for_teaching"
    );

    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let (key, value) = header(&token);
    let invalid_workload = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": id_of(&course_subject),
            "employee_id": id_of(&teacher),
            "workload_percentage": 150
        }))
        .await;
    assert_eq!(invalid_workload.status_code(), 400);
    assert_eq!(error_code(&invalid_workload.text()), "validation_error");
}

#[tokio::test]
async fn teacher_assignment_list_filters_and_soft_delete() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let physics = create_subject(&app, &token, "Física", false).await;
    let chemistry = create_subject(&app, &token, "Química", false).await;
    let physics_cs =
        add_course_subject(&app, &token, &id_of(&course), &id_of(&physics), None).await;
    let chemistry_cs =
        add_course_subject(&app, &token, &id_of(&course), &id_of(&chemistry), None).await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;

    let (key, value) = header(&token);
    let created = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": id_of(&physics_cs),
            "employee_id": id_of(&teacher)
        }))
        .await;
    assert_eq!(created.status_code(), 201);
    let assignment_id = id_of(&body_json(&created.text()));

    let (key, value) = header(&token);
    let filtered = app
        .server
        .get(&format!(
            "/api/v1/teacher-assignments?course_subject_id={}",
            id_of(&physics_cs)
        ))
        .add_header(key, value)
        .await;
    assert_eq!(filtered.status_code(), 200);
    assert_eq!(body_json(&filtered.text())["total_items"], 1);
    assert!(body_json(&filtered.text())["items"][0]["course_subject"]["subject_name"] == "Física");
    assert!(id_of(&chemistry_cs) != assignment_id);

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/teacher-assignments/{assignment_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (key, value) = header(&token);
    let get = app
        .server
        .get(&format!("/api/v1/teacher-assignments/{assignment_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(get.status_code(), 404);
}

// ── Matrículas ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn enroll_in_planned_year_is_created_active() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let student = create_student(&app, &token, "EST-001").await;

    let enrollment = create_enrollment(&app, &token, &id_of(&student), &id_of(&course)).await;
    assert_eq!(enrollment["status"], "active");
    assert_eq!(enrollment["student_id"], id_of(&student));
    assert_eq!(enrollment["course_id"], id_of(&course));
    assert_eq!(enrollment["school_year_id"], id_of(&year));
    assert_eq!(enrollment["student"]["student_code"], "EST-001");
    assert_eq!(enrollment["course"]["section"], "U");
    assert_eq!(
        enrollment["enrollment_date"],
        chrono::Local::now().date_naive().to_string()
    );
}

#[tokio::test]
async fn enrollment_validates_capacity_and_year_uniqueness() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &year_id, &primary, None, 1).await;
    let other_course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let first = create_student(&app, &token, "EST-001").await;
    let second = create_student(&app, &token, "EST-002").await;

    create_enrollment(&app, &token, &id_of(&first), &id_of(&course)).await;

    let (key, value) = header(&token);
    let over_capacity = app
        .server
        .post("/api/v1/enrollments")
        .add_header(key, value)
        .json(&json!({ "student_id": id_of(&second), "course_id": id_of(&course) }))
        .await;
    assert_eq!(over_capacity.status_code(), 409);
    assert_eq!(
        error_code(&over_capacity.text()),
        "course_capacity_exceeded"
    );

    let (key, value) = header(&token);
    let same_year = app
        .server
        .post("/api/v1/enrollments")
        .add_header(key, value)
        .json(&json!({
            "student_id": id_of(&first),
            "course_id": id_of(&other_course)
        }))
        .await;
    assert_eq!(same_year.status_code(), 409);
    assert_eq!(
        error_code(&same_year.text()),
        "student_already_enrolled_in_year"
    );
}

#[tokio::test]
async fn enrollment_rejects_a_mismatched_school_year() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let first_year = create_year(&app, &token, 2026).await;
    let second_year = create_year(&app, &token, 2027).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&first_year), &primary, None, 30).await;
    let student = create_student(&app, &token, "EST-001").await;

    let (key, value) = header(&token);
    let response = app
        .server
        .post("/api/v1/enrollments")
        .add_header(key, value)
        .json(&json!({
            "student_id": id_of(&student),
            "course_id": id_of(&course),
            "school_year_id": id_of(&second_year)
        }))
        .await;
    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn withdrawn_enrollment_fixes_withdrawal_date_and_is_terminal() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let student = create_student(&app, &token, "EST-001").await;
    let enrollment = create_enrollment(&app, &token, &id_of(&student), &id_of(&course)).await;
    let enrollment_id = id_of(&enrollment);

    let (key, value) = header(&token);
    let withdrawn = app
        .server
        .patch(&format!("/api/v1/enrollments/{enrollment_id}"))
        .add_header(key, value)
        .json(&json!({ "status": "withdrawn" }))
        .await;
    assert_eq!(withdrawn.status_code(), 200);
    assert_eq!(
        body_json(&withdrawn.text())["withdrawal_date"],
        chrono::Local::now().date_naive().to_string()
    );

    let (key, value) = header(&token);
    let reopen = app
        .server
        .patch(&format!("/api/v1/enrollments/{enrollment_id}"))
        .add_header(key, value)
        .json(&json!({ "status": "active" }))
        .await;
    assert_eq!(reopen.status_code(), 409);
    assert_eq!(
        error_code(&reopen.text()),
        "enrollment_invalid_status_transition"
    );
}

#[tokio::test]
async fn deleting_an_enrollment_frees_capacity() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 1).await;
    let first = create_student(&app, &token, "EST-001").await;
    let second = create_student(&app, &token, "EST-002").await;
    let enrollment = create_enrollment(&app, &token, &id_of(&first), &id_of(&course)).await;

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/enrollments/{}", id_of(&enrollment)))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    create_enrollment(&app, &token, &id_of(&second), &id_of(&course)).await;
}

#[tokio::test]
async fn closed_year_blocks_course_and_enrollment_writes() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let student = create_student(&app, &token, "EST-001").await;

    patch_year_status(&app, &token, &year_id, "active").await;
    patch_year_status(&app, &token, &year_id, "closed").await;

    let (key, value) = header(&token);
    let new_course = app
        .server
        .post("/api/v1/courses")
        .add_header(key, value)
        .json(&json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
        }))
        .await;
    assert_eq!(new_course.status_code(), 409);
    assert_eq!(error_code(&new_course.text()), "school_year_closed");

    let (key, value) = header(&token);
    let patched_course = app
        .server
        .patch(&format!("/api/v1/courses/{}", id_of(&course)))
        .add_header(key, value)
        .json(&json!({ "max_capacity": 40 }))
        .await;
    assert_eq!(patched_course.status_code(), 409);
    assert_eq!(error_code(&patched_course.text()), "school_year_closed");

    let subject = create_subject(&app, &token, "Matemática", false).await;
    let (key, value) = header(&token);
    let new_course_subject = app
        .server
        .post(&format!("/api/v1/courses/{}/subjects", id_of(&course)))
        .add_header(key, value)
        .json(&json!({ "subject_id": id_of(&subject) }))
        .await;
    assert_eq!(new_course_subject.status_code(), 409);
    assert_eq!(error_code(&new_course_subject.text()), "school_year_closed");

    let (key, value) = header(&token);
    let new_enrollment = app
        .server
        .post("/api/v1/enrollments")
        .add_header(key, value)
        .json(&json!({
            "student_id": id_of(&student),
            "course_id": id_of(&course)
        }))
        .await;
    assert_eq!(new_enrollment.status_code(), 409);
    assert_eq!(error_code(&new_enrollment.text()), "school_year_closed");
}

#[tokio::test]
async fn enrollment_list_filters_by_course_and_status() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let first_course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let second_course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let first = create_student(&app, &token, "EST-001").await;
    let second = create_student(&app, &token, "EST-002").await;
    create_enrollment(&app, &token, &id_of(&first), &id_of(&first_course)).await;
    let to_withdraw =
        create_enrollment(&app, &token, &id_of(&second), &id_of(&second_course)).await;

    let (key, value) = header(&token);
    let withdrawn = app
        .server
        .patch(&format!("/api/v1/enrollments/{}", id_of(&to_withdraw)))
        .add_header(key, value)
        .json(&json!({ "status": "withdrawn" }))
        .await;
    assert_eq!(withdrawn.status_code(), 200);

    let (key, value) = header(&token);
    let filtered = app
        .server
        .get(&format!(
            "/api/v1/enrollments?course_id={}&status=active&page=1&page_size=10",
            id_of(&first_course)
        ))
        .add_header(key, value)
        .await;
    assert_eq!(filtered.status_code(), 200);
    let body = body_json(&filtered.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["course_id"], id_of(&first_course));
    // Estudiante, curso y año viajan con nombre legible, no solo con UUIDs.
    assert_eq!(
        body["items"][0]["student"]["first_names"],
        "Estudiante EST-001"
    );
    assert_eq!(body["items"][0]["student"]["last_names"], "Prueba");
    assert!(body["items"][0]["course"]["academic_level_name"].is_string());
    assert_eq!(
        body["items"][0]["course"]["school_year_name"],
        "Año Escolar 2026-2027"
    );
}

/// El filtro `status` separa vigentes de retiradas incluso cuando ambas
/// pertenecen al mismo curso (solo el estado las distingue).
#[tokio::test]
async fn enrollment_list_filters_by_status_active_and_withdrawn() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &year_id, &primary, None, 30).await;
    let course_id = id_of(&course);

    let active_student = create_student(&app, &token, "EST-ACT").await;
    let withdrawn_student = create_student(&app, &token, "EST-RET").await;
    let active = create_enrollment(&app, &token, &id_of(&active_student), &course_id).await;
    let to_withdraw = create_enrollment(&app, &token, &id_of(&withdrawn_student), &course_id).await;

    let (key, value) = header(&token);
    let response = app
        .server
        .patch(&format!("/api/v1/enrollments/{}", id_of(&to_withdraw)))
        .add_header(key, value)
        .json(&json!({ "status": "withdrawn" }))
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());

    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/enrollments?course_id={course_id}&status=active&page=1&page_size=10"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], id_of(&active));
    assert_eq!(body["items"][0]["status"], "active");

    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/enrollments?course_id={course_id}&status=withdrawn&page=1&page_size=10"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], id_of(&to_withdraw));
    assert_eq!(body["items"][0]["status"], "withdrawn");
}

#[tokio::test]
async fn enrollment_endpoints_require_authentication() {
    let app = TestApp::spawn().await;

    for path in [
        "/api/v1/subjects",
        "/api/v1/courses",
        "/api/v1/enrollments",
        "/api/v1/teacher-assignments",
        "/api/v1/specialist-assignments",
    ] {
        let response = app.server.get(path).await;
        assert_eq!(response.status_code(), 401, "GET {path}");
    }
}

// ── Etapa 7: pensum automático, especialistas y exclusividad ───────────────

#[tokio::test]
async fn create_subject_generates_the_code_from_name_and_stages() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let created =
        create_subject_with_stages(&app, &token, "Ciencias Naturales", false, false, true).await;
    assert_eq!(created["code"], "CN");
    assert_eq!(created["applies_to_preschool"], false);
    assert_eq!(created["applies_to_primary"], true);

    // El formulario simplificado exige al menos una etapa.
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/subjects",
        &json!({
            "name": "Sin etapa",
            "applies_to_preschool": false,
            "applies_to_primary": false
        }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");

    // El nombre sigue siendo único.
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/subjects",
        &json!({ "name": "Ciencias Naturales", "applies_to_primary": true }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "subject_name_taken");
}

#[tokio::test]
async fn creating_a_subject_propagates_to_open_year_courses() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let teacher_a = create_employee(&app, &token, "DOC-001", "teacher").await;
    let teacher_b = create_employee(&app, &token, "DOC-002", "teacher").await;
    let course_a = create_course(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&teacher_a)),
        30,
    )
    .await;
    let course_b = create_course(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&teacher_b)),
        30,
    )
    .await;

    let science =
        create_subject_with_stages(&app, &token, "Ciencias Naturales", false, false, true).await;

    for (course, teacher) in [(&course_a, &teacher_a), (&course_b, &teacher_b)] {
        let (status, subjects) = get_json(
            &app,
            &token,
            &format!(
                "/api/v1/courses/{}/subjects?page=1&page_size=10",
                id_of(course)
            ),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(subjects["total_items"], 1, "la materia se propaga al curso");
        let course_subject = course_subject_id_for(&subjects, &id_of(&science));
        let assignments = assignments_for_course_subject(&app, &course_subject).await;
        let primaries = active_primary(&assignments);
        assert_eq!(primaries.len(), 1);
        assert_eq!(primaries[0].employee_id, uuid(&id_of(teacher)));
    }
}

#[tokio::test]
async fn creating_a_course_pops_the_catalog_subjects_of_its_stage() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;

    let math = create_subject_with_stages(&app, &token, "Matemática", false, false, true).await;
    let music = create_subject_with_stages(&app, &token, "Música", true, false, true).await;
    let play = create_subject_with_stages(&app, &token, "Juego", false, true, false).await;

    let course = create_course(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&teacher)),
        30,
    )
    .await;
    assert_eq!(
        course["populated_course_subjects"], 2,
        "solo las materias de Primaria"
    );

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&course)
        ),
    )
    .await;
    assert_eq!(subjects["total_items"], 2);
    let math_cs = course_subject_id_for(&subjects, &id_of(&math));
    let music_cs = course_subject_id_for(&subjects, &id_of(&music));
    let names: Vec<&str> = subjects["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["subject"]["name"].as_str())
        .collect();
    assert!(!names.contains(&"Juego"), "la etapa filtra el catálogo");

    let math_assignments = assignments_for_course_subject(&app, &math_cs).await;
    assert_eq!(active_primary(&math_assignments).len(), 1);
    assert!(
        assignments_for_course_subject(&app, &music_cs)
            .await
            .is_empty(),
        "la especialidad espera a su especialista del año"
    );
    let _ = play;
}

#[tokio::test]
async fn specialist_assignment_covers_every_course_of_the_year() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let teacher_a = create_employee(&app, &token, "DOC-001", "teacher").await;
    let teacher_b = create_employee(&app, &token, "DOC-002", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-003", "teacher").await;
    let course_a = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&teacher_a)),
        30,
    )
    .await;
    let course_b = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&teacher_b)),
        30,
    )
    .await;
    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;

    let (status, created) = post_json(
        &app,
        &token,
        "/api/v1/specialist-assignments",
        &json!({
            "school_year_id": year_id,
            "subject_id": id_of(&english),
            "employee_id": id_of(&specialist)
        }),
    )
    .await;
    assert_eq!(status, 201, "{created}");
    assert_eq!(created["course_subjects"], 2);
    assert_eq!(created["subject"]["name"], "Inglés");

    let (status, listed) = get_json(
        &app,
        &token,
        &format!("/api/v1/specialist-assignments?school_year_id={year_id}&page=1&page_size=10"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(listed["total_items"], 1);
    assert_eq!(listed["items"][0]["course_subjects"], 2);
    assert_eq!(listed["items"][0]["employee"]["employee_code"], "DOC-003");

    for course in [&course_a, &course_b] {
        let (_, subjects) = get_json(
            &app,
            &token,
            &format!(
                "/api/v1/courses/{}/subjects?page=1&page_size=10",
                id_of(course)
            ),
        )
        .await;
        let course_subject = course_subject_id_for(&subjects, &id_of(&english));
        let assignments = assignments_for_course_subject(&app, &course_subject).await;
        let primaries = active_primary(&assignments);
        assert_eq!(primaries.len(), 1);
        assert_eq!(primaries[0].employee_id, uuid(&id_of(&specialist)));
    }

    let (key, value) = header(&token);
    let deleted = app
        .server
        .delete(&format!(
            "/api/v1/specialist-assignments?school_year_id={year_id}&subject_id={}&employee_id={}",
            id_of(&english),
            id_of(&specialist)
        ))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let (_, listed) = get_json(
        &app,
        &token,
        &format!("/api/v1/specialist-assignments?school_year_id={year_id}&page=1&page_size=10"),
    )
    .await;
    assert_eq!(listed["total_items"], 0);
}

#[tokio::test]
async fn specialist_exclusivity_rules() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-001", "teacher").await;
    let other_homeroom = create_employee(&app, &token, "DOC-002", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-003", "teacher").await;
    let second_specialist = create_employee(&app, &token, "DOC-004", "teacher").await;
    let course = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&homeroom)),
        30,
    )
    .await;
    let _other = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&other_homeroom)),
        30,
    )
    .await;
    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;
    let music = create_subject_with_stages(&app, &token, "Música", true, false, true).await;
    let math = create_subject_with_stages(&app, &token, "Matemática", false, false, true).await;

    let assign = |subject: &Value, employee: &Value| {
        json!({
            "school_year_id": year_id,
            "subject_id": id_of(subject),
            "employee_id": id_of(employee)
        })
    };
    let assign_path = "/api/v1/specialist-assignments";

    // El Docente Guía no puede ser especialista en el mismo año.
    let (status, body) = post_json(&app, &token, assign_path, &assign(&english, &homeroom)).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    let (status, body) = post_json(&app, &token, assign_path, &assign(&english, &specialist)).await;
    assert_eq!(status, 201, "{body}");

    // Regla B: un especialista imparte una sola materia de especialidad.
    let (status, body) = post_json(&app, &token, assign_path, &assign(&music, &specialist)).await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    // Regla C: una materia de especialidad admite un único especialista.
    let (status, body) = post_json(
        &app,
        &token,
        assign_path,
        &assign(&english, &second_specialist),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "specialty_already_assigned_in_year");

    // Una materia regular no se asigna por el flujo de especialistas.
    let (status, body) = post_json(
        &app,
        &token,
        assign_path,
        &assign(&math, &second_specialist),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "subject_not_specialty");

    // Regla A: un especialista no puede ser Docente Guía en el mismo año.
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/courses",
        &json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": id_of(&specialist),
            "max_capacity": 30
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    // Tampoco puede convertirse en guía de un curso existente.
    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/courses/{}", id_of(&course)))
        .add_header(key, value)
        .json(&json!({ "homeroom_teacher_id": id_of(&specialist) }))
        .await;
    assert_eq!(patched.status_code(), 409);
    assert_eq!(
        error_code(&patched.text()),
        "teacher_already_assigned_in_year"
    );
}

#[tokio::test]
async fn homeroom_teacher_is_exclusive_per_year() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let other = create_employee(&app, &token, "DOC-002", "teacher").await;
    let first = create_course(&app, &token, &year_id, &primary, Some(&id_of(&teacher)), 30).await;

    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/courses",
        &json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": id_of(&teacher),
            "max_capacity": 30
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    let second = create_course(&app, &token, &year_id, &primary, Some(&id_of(&other)), 30).await;

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/courses/{}", id_of(&second)))
        .add_header(key, value)
        .json(&json!({ "homeroom_teacher_id": id_of(&teacher) }))
        .await;
    assert_eq!(patched.status_code(), 409);
    assert_eq!(
        error_code(&patched.text()),
        "teacher_already_assigned_in_year"
    );

    // Reenviar el mismo guía del propio curso es válido.
    let (key, value) = header(&token);
    let same = app
        .server
        .patch(&format!("/api/v1/courses/{}", id_of(&first)))
        .add_header(key, value)
        .json(&json!({ "homeroom_teacher_id": id_of(&teacher) }))
        .await;
    assert_eq!(same.status_code(), 200);
}

#[tokio::test]
async fn available_teachers_excludes_busy_teachers_of_the_year() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-001", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-002", "teacher").await;
    let free = create_employee(&app, &token, "DOC-003", "teacher").await;
    let course = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&homeroom)),
        30,
    )
    .await;
    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;
    let (status, _) = post_json(
        &app,
        &token,
        "/api/v1/specialist-assignments",
        &json!({
            "school_year_id": year_id,
            "subject_id": id_of(&english),
            "employee_id": id_of(&specialist)
        }),
    )
    .await;
    assert_eq!(status, 201);

    let homeroom_id = id_of(&homeroom);
    let specialist_id = id_of(&specialist);
    let free_id = id_of(&free);
    let course_id = id_of(&course);

    let (status, available) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/specialist-assignments/available-teachers?school_year_id={year_id}&for=specialist"
        ),
    )
    .await;
    assert_eq!(status, 200);
    let ids: Vec<&str> = available
        .as_array()
        .expect("array")
        .iter()
        .filter_map(|employee| employee["id"].as_str())
        .collect();
    assert!(ids.contains(&free_id.as_str()));
    assert!(!ids.contains(&homeroom_id.as_str()));
    assert!(!ids.contains(&specialist_id.as_str()));

    // Al editar el curso, su guía actual sigue disponible.
    let (status, editable) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/specialist-assignments/available-teachers?school_year_id={year_id}&for=homeroom&exclude_course_id={course_id}"
        ),
    )
    .await;
    assert_eq!(status, 200);
    let ids: Vec<&str> = editable
        .as_array()
        .expect("array")
        .iter()
        .filter_map(|employee| employee["id"].as_str())
        .collect();
    assert!(ids.contains(&homeroom_id.as_str()));
    assert!(ids.contains(&free_id.as_str()));
    assert!(!ids.contains(&specialist_id.as_str()));
}

#[tokio::test]
async fn new_course_inherits_the_year_specialists() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let teacher_a = create_employee(&app, &token, "DOC-001", "teacher").await;
    let teacher_b = create_employee(&app, &token, "DOC-002", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-003", "teacher").await;
    let _first = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&teacher_a)),
        30,
    )
    .await;
    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;
    let (status, _) = post_json(
        &app,
        &token,
        "/api/v1/specialist-assignments",
        &json!({
            "school_year_id": year_id,
            "subject_id": id_of(&english),
            "employee_id": id_of(&specialist)
        }),
    )
    .await;
    assert_eq!(status, 201);

    let second = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&teacher_b)),
        30,
    )
    .await;
    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&second)
        ),
    )
    .await;
    let course_subject = course_subject_id_for(&subjects, &id_of(&english));
    let assignments = assignments_for_course_subject(&app, &course_subject).await;
    let primaries = active_primary(&assignments);
    assert_eq!(primaries.len(), 1);
    assert_eq!(primaries[0].employee_id, uuid(&id_of(&specialist)));
}

#[tokio::test]
async fn re_adding_a_specialty_subject_restores_the_year_specialist() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let teacher = create_employee(&app, &token, "DOC-001", "teacher").await;
    let other_teacher = create_employee(&app, &token, "DOC-002", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-003", "teacher").await;
    let course = create_course(&app, &token, &year_id, &primary, Some(&id_of(&teacher)), 30).await;
    let course_id = id_of(&course);
    let _sibling = create_course(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&other_teacher)),
        30,
    )
    .await;
    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;
    let (status, _) = post_json(
        &app,
        &token,
        "/api/v1/specialist-assignments",
        &json!({
            "school_year_id": year_id,
            "subject_id": id_of(&english),
            "employee_id": id_of(&specialist)
        }),
    )
    .await;
    assert_eq!(status, 201);

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=10"),
    )
    .await;
    let course_subject = course_subject_id_for(&subjects, &id_of(&english));
    let (key, value) = header(&token);
    let removed = app
        .server
        .delete(&format!(
            "/api/v1/courses/{course_id}/subjects/{course_subject}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(removed.status_code(), 204);

    let (status, _) = post_json(
        &app,
        &token,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &json!({ "subject_id": id_of(&english) }),
    )
    .await;
    assert_eq!(status, 201);

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=10"),
    )
    .await;
    let restored = course_subject_id_for(&subjects, &id_of(&english));
    let assignments = assignments_for_course_subject(&app, &restored).await;
    let primaries = active_primary(&assignments);
    assert_eq!(primaries.len(), 1);
    assert_eq!(primaries[0].employee_id, uuid(&id_of(&specialist)));
}

#[tokio::test]
async fn updating_subject_stages_links_new_courses() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &id_of(&year), &primary, None, 30).await;
    let course_id = id_of(&course);
    let play = create_subject_with_stages(&app, &token, "Juego", false, true, false).await;

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=10"),
    )
    .await;
    assert_eq!(subjects["total_items"], 0, "Preescolar no matchea Primaria");

    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!("/api/v1/subjects/{}", id_of(&play)))
        .add_header(key, value)
        .json(&json!({ "applies_to_primary": true }))
        .await;
    assert_eq!(patched.status_code(), 200);
    assert_eq!(body_json(&patched.text())["code"], "JUE");

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=10"),
    )
    .await;
    assert_eq!(subjects["total_items"], 1, "la etapa nueva se propaga");
}

// ── Equipo de aula: auxiliar y suplente ────────────────────────────────────

async fn create_course_with_team(
    app: &TestApp,
    token: &str,
    year_id: &str,
    level_id: &str,
    homeroom: Option<&str>,
    assistant: Option<&str>,
    substitute: Option<&str>,
) -> (u16, Value) {
    post_json(
        app,
        token,
        "/api/v1/courses",
        &json!({
            "school_year_id": year_id,
            "academic_level_id": level_id,
            "homeroom_teacher_id": homeroom,
            "assistant_teacher_id": assistant,
            "substitute_teacher_id": substitute,
            "max_capacity": 30
        }),
    )
    .await
}

async fn patch_course(
    app: &TestApp,
    token: &str,
    course_id: &str,
    payload: &Value,
) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(&format!("/api/v1/courses/{course_id}"))
        .add_header(key, value)
        .json(payload)
        .await;
    (response.status_code().as_u16(), body_json(&response.text()))
}

#[tokio::test]
async fn course_team_is_returned_and_patch_is_tri_state() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-H1", "teacher").await;
    let assistant = create_employee(&app, &token, "DOC-A1", "teacher").await;
    let substitute = create_employee(&app, &token, "DOC-S1", "teacher").await;

    let (status, course) = create_course_with_team(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&homeroom)),
        Some(&id_of(&assistant)),
        Some(&id_of(&substitute)),
    )
    .await;
    assert_eq!(status, 201, "{course}");
    assert_eq!(course["assistant_teacher_id"], id_of(&assistant));
    assert_eq!(course["substitute_teacher_id"], id_of(&substitute));
    assert_eq!(course["assistant_teacher"]["employee_code"], "DOC-A1");
    assert_eq!(course["substitute_teacher"]["employee_code"], "DOC-S1");
    let course_id = id_of(&course);

    // `null` desvincula al auxiliar.
    let (status, updated) = patch_course(
        &app,
        &token,
        &course_id,
        &json!({ "assistant_teacher_id": null }),
    )
    .await;
    assert_eq!(status, 200, "{updated}");
    assert!(updated["assistant_teacher_id"].is_null());
    assert!(updated["assistant_teacher"].is_null());

    // Ausente conserva el resto del equipo.
    let (status, updated) =
        patch_course(&app, &token, &course_id, &json!({ "max_capacity": 27 })).await;
    assert_eq!(status, 200, "{updated}");
    assert_eq!(updated["substitute_teacher_id"], id_of(&substitute));
    assert_eq!(updated["homeroom_teacher_id"], id_of(&homeroom));

    // Reasignar el auxiliar previamente liberado es válido.
    let (status, updated) = patch_course(
        &app,
        &token,
        &course_id,
        &json!({ "assistant_teacher_id": id_of(&assistant) }),
    )
    .await;
    assert_eq!(status, 200, "{updated}");
    assert_eq!(updated["assistant_teacher_id"], id_of(&assistant));

    // El suplente se desvincula con `null`.
    let (status, updated) = patch_course(
        &app,
        &token,
        &course_id,
        &json!({ "substitute_teacher_id": null }),
    )
    .await;
    assert_eq!(status, 200, "{updated}");
    assert!(updated["substitute_teacher_id"].is_null());
}

#[tokio::test]
async fn course_team_roles_are_mutually_exclusive_in_the_year() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-H1", "teacher").await;
    let assistant = create_employee(&app, &token, "DOC-A1", "teacher").await;
    let substitute = create_employee(&app, &token, "DOC-S1", "teacher").await;
    let specialist = create_employee(&app, &token, "DOC-E1", "teacher").await;

    // Dos cargos para el mismo docente en el mismo payload.
    let (status, body) = create_course_with_team(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&homeroom)),
        Some(&id_of(&homeroom)),
        None,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    let (status, first) = create_course_with_team(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&homeroom)),
        Some(&id_of(&assistant)),
        Some(&id_of(&substitute)),
    )
    .await;
    assert_eq!(status, 201, "{first}");
    let first_id = id_of(&first);

    // El guía de un curso no puede ser auxiliar de otro.
    let (status, body) = create_course_with_team(
        &app,
        &token,
        &year_id,
        &primary,
        None,
        Some(&id_of(&homeroom)),
        None,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    // El auxiliar de un curso no puede ser guía de otro.
    let (status, body) = create_course_with_team(
        &app,
        &token,
        &year_id,
        &primary,
        Some(&id_of(&assistant)),
        None,
        None,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    // El suplente de un curso no puede ser auxiliar de otro.
    let (status, body) = create_course_with_team(
        &app,
        &token,
        &year_id,
        &primary,
        None,
        Some(&id_of(&substitute)),
        None,
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    // Dentro del mismo curso, guía y auxiliar también se excluyen.
    let (status, body) = patch_course(
        &app,
        &token,
        &first_id,
        &json!({ "assistant_teacher_id": id_of(&homeroom) }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");

    // Un especialista del año no puede ocupar un cargo de aula.
    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/specialist-assignments",
        &json!({
            "school_year_id": year_id,
            "subject_id": id_of(&english),
            "employee_id": id_of(&specialist)
        }),
    )
    .await;
    assert_eq!(status, 201, "{body}");

    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/courses",
        &json!({
            "school_year_id": year_id,
            "academic_level_id": primary,
            "homeroom_teacher_id": null,
            "assistant_teacher_id": id_of(&specialist),
            "substitute_teacher_id": null,
            "max_capacity": 30
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "teacher_already_assigned_in_year");
}

#[tokio::test]
async fn assistant_and_substitute_do_not_get_teaching_assignments() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = create_employee(&app, &token, "DOC-H1", "teacher").await;
    let assistant = create_employee(&app, &token, "DOC-A1", "teacher").await;
    let substitute = create_employee(&app, &token, "DOC-S1", "teacher").await;
    let math = create_subject_with_stages(&app, &token, "Matemática", false, false, true).await;

    let (status, course) = create_course_with_team(
        &app,
        &token,
        &id_of(&year),
        &primary,
        Some(&id_of(&homeroom)),
        Some(&id_of(&assistant)),
        Some(&id_of(&substitute)),
    )
    .await;
    assert_eq!(status, 201, "{course}");

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&course)
        ),
    )
    .await;
    let course_subject = course_subject_id_for(&subjects, &id_of(&math));
    let assignments = assignments_for_course_subject(&app, &course_subject).await;
    let primaries = active_primary(&assignments);
    assert_eq!(primaries.len(), 1, "solo el Docente de Aula es titular");
    assert_eq!(primaries[0].employee_id, uuid(&id_of(&homeroom)));
    assert!(
        assignments.iter().all(
            |assignment| assignment.employee_id != uuid(&id_of(&assistant))
                && assignment.employee_id != uuid(&id_of(&substitute))
        ),
        "auxiliar y suplente no generan asignaciones de materia"
    );
}

/// Inserta un curso directamente para probar los índices únicos parciales.
async fn insert_course_direct(
    app: &TestApp,
    year_id: &str,
    level_id: &str,
    section: &str,
    homeroom: Option<Uuid>,
    assistant: Option<Uuid>,
    substitute: Option<Uuid>,
) -> Result<Uuid, sea_orm::DbErr> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let id = Uuid::new_v4();
    course_entity::ActiveModel {
        id: ActiveValue::Set(id),
        school_year_id: ActiveValue::Set(uuid(year_id)),
        academic_level_id: ActiveValue::Set(uuid(level_id)),
        section: ActiveValue::Set(section.to_string()),
        homeroom_teacher_id: ActiveValue::Set(homeroom),
        max_capacity: ActiveValue::Set(30),
        assistant_teacher_id: ActiveValue::Set(assistant),
        substitute_teacher_id: ActiveValue::Set(substitute),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&app.app_context.db)
    .await
    .map(|model| model.id)
}

#[tokio::test]
async fn course_role_indexes_are_enforced_by_postgres() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_id(&app, &token, "primary").await;
    let homeroom = uuid(&id_of(
        &create_employee(&app, &token, "DOC-H1", "teacher").await,
    ));
    let assistant = uuid(&id_of(
        &create_employee(&app, &token, "DOC-A1", "teacher").await,
    ));
    let substitute = uuid(&id_of(
        &create_employee(&app, &token, "DOC-S1", "teacher").await,
    ));

    // Guía: mismo docente en dos cursos del año.
    insert_course_direct(&app, &year_id, &primary, "U", Some(homeroom), None, None)
        .await
        .expect("primer guía");
    let err = insert_course_direct(&app, &year_id, &primary, "A", Some(homeroom), None, None)
        .await
        .expect_err("el índice de guías debe rechazar el duplicado");
    assert!(
        err.to_string().contains("ux_courses_one_homeroom_per_year"),
        "{err}"
    );

    // Auxiliar: mismo docente en dos cursos del año.
    insert_course_direct(&app, &year_id, &primary, "B", None, Some(assistant), None)
        .await
        .expect("primer auxiliar");
    let err = insert_course_direct(&app, &year_id, &primary, "C", None, Some(assistant), None)
        .await
        .expect_err("el índice de auxiliares debe rechazar el duplicado");
    assert!(
        err.to_string()
            .contains("ux_courses_one_assistant_per_year"),
        "{err}"
    );

    // Suplente: mismo docente en dos cursos del año.
    insert_course_direct(&app, &year_id, &primary, "D", None, None, Some(substitute))
        .await
        .expect("primer suplente");
    let err = insert_course_direct(&app, &year_id, &primary, "E", None, None, Some(substitute))
        .await
        .expect_err("el índice de suplentes debe rechazar el duplicado");
    assert!(
        err.to_string()
            .contains("ux_courses_one_substitute_per_year"),
        "{err}"
    );
}

// =============================================================================
// Bloque 4B — búsqueda `q` en los listados de matrículas
// =============================================================================

/// Crea un estudiante con nombres explícitos para las pruebas de `q`.
async fn create_named_student(
    app: &TestApp,
    token: &str,
    first_names: &str,
    last_names: &str,
    code: &str,
) -> Value {
    let (status, body) = post_json(
        app,
        token,
        "/api/v1/students",
        &json!({
            "person": { "first_names": first_names, "last_names": last_names },
            "student_code": code
        }),
    )
    .await;
    assert_eq!(
        status, 201,
        "create named student failed ({status}): {body}"
    );
    body
}

#[tokio::test]
async fn list_subjects_q_matches_name_and_code_case_insensitively() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    create_subject(&app, &token, "Matemática", false).await;
    create_subject(&app, &token, "Música", false).await;
    create_subject(&app, &token, "Ciencias", false).await;

    // Parcial y case-insensitive: "mat" coincide con el nombre "Matemática" y
    // con el código autogenerado "MAT".
    let (status, body) = get_json(&app, &token, "/api/v1/subjects?q=mat").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["name"], "Matemática");

    let (status, body) = get_json(&app, &token, "/api/v1/subjects?q=MAT").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");

    let (status, body) = get_json(&app, &token, "/api/v1/subjects?q=cien").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["name"], "Ciencias");

    // Sin coincidencias: items vacío y total_items a cero.
    let (status, body) = get_json(&app, &token, "/api/v1/subjects?q=zzz-no-existe").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    // La paginación cuenta solo el conjunto filtrado.
    let (status, body) = get_json(&app, &token, "/api/v1/subjects?q=mat&page=1&page_size=1").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["total_pages"], 1);
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 1);
}

#[tokio::test]
async fn list_courses_q_matches_level_and_section_case_insensitively() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);
    let primary = level_id(&app, &token, "primary").await;

    let first = create_course(&app, &token, &year_id, &primary, None, 30).await;
    create_course(&app, &token, &year_id, &primary, None, 30).await;
    let third = create_course(&app, &token, &year_id, &primary, None, 30).await;
    // Tres secciones del mismo año → A, B, C.
    assert_eq!(third["section"], "C");
    let level_name = first["academic_level"]["name"]
        .as_str()
        .expect("level name");

    // Parcial y case-insensitive sobre la sección.
    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year_id}&q=c"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], third["id"]);

    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year_id}&q=C"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");

    // Búsqueda parcial sobre el nombre del nivel (p. ej. "Grado").
    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year_id}&q=grado"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 3, "{body}");
    assert!(level_name.to_lowercase().contains("grado"));

    // Sin coincidencias.
    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year_id}&q=zzz-no-existe"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    // Paginación sobre el conjunto filtrado.
    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year_id}&q=grado&page=1&page_size=1"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 3);
    assert_eq!(body["total_pages"], 3);
}

#[tokio::test]
async fn list_courses_orders_by_stage_level_and_section() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);

    let (key, value) = header(&token);
    let response = app
        .server
        .get("/api/v1/academic-levels")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let levels = body_json(&response.text());
    let level = |stage: &str, number: i64| {
        levels
            .as_array()
            .expect("levels array")
            .iter()
            .find(|item| {
                item["stage"] == stage
                    && item["level_number"] == number
                    && item["is_active"] == true
            })
            .and_then(|item| item["id"].as_str())
            .expect("active level")
            .to_string()
    };

    // Se crean en orden inverso al esperado para comprobar que el backend ordena.
    let primary_four = level("primary", 4);
    let primary_one = level("primary", 1);
    let preschool_one = level("preschool", 1);
    create_course(&app, &token, &year_id, &primary_four, None, 30).await;
    create_course(&app, &token, &year_id, &primary_one, None, 30).await;
    create_course(&app, &token, &year_id, &preschool_one, None, 30).await;
    create_course(&app, &token, &year_id, &primary_one, None, 30).await;

    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year_id}&page=1&page_size=100"),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let staged: Vec<(&str, i64, &str)> = body["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| {
            (
                item["academic_level"]["stage"].as_str().expect("stage"),
                item["academic_level"]["level_number"]
                    .as_i64()
                    .expect("number"),
                item["section"].as_str().expect("section"),
            )
        })
        .collect();
    assert_eq!(
        staged,
        vec![
            ("preschool", 1, "U"),
            ("primary", 1, "A"),
            ("primary", 1, "B"),
            ("primary", 4, "U"),
        ]
    );
}

#[tokio::test]
async fn list_teacher_assignments_q_matches_employee_and_subject() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &year_id, &primary, None, 30).await;

    let math = create_subject(&app, &token, "Matemática", false).await;
    let physics = create_subject(&app, &token, "Física", false).await;
    let maria = create_employee(&app, &token, "MARIA", "teacher").await;
    let fisica = create_employee(&app, &token, "FISICA", "teacher").await;

    add_course_subject(
        &app,
        &token,
        &id_of(&course),
        &id_of(&math),
        Some(&id_of(&maria)),
    )
    .await;
    add_course_subject(
        &app,
        &token,
        &id_of(&course),
        &id_of(&physics),
        Some(&id_of(&fisica)),
    )
    .await;

    // "mar" coincide con el nombre "Empleado MARIA" (case-insensitive).
    let (status, body) = get_json(&app, &token, "/api/v1/teacher-assignments?q=mar").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(
        body["items"][0]["employee"]["first_names"],
        "Empleado MARIA"
    );

    // "MAT" coincide con el nombre y el código de la materia, no con el docente.
    let (status, body) = get_json(&app, &token, "/api/v1/teacher-assignments?q=MAT").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(
        body["items"][0]["course_subject"]["subject_name"],
        "Matemática"
    );

    // El código del empleado también es buscable.
    let (status, body) = get_json(&app, &token, "/api/v1/teacher-assignments?q=fisica").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");

    // Sin coincidencias.
    let (status, body) =
        get_json(&app, &token, "/api/v1/teacher-assignments?q=zzz-no-existe").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    // Paginación sobre el conjunto filtrado.
    let (status, body) = get_json(
        &app,
        &token,
        "/api/v1/teacher-assignments?q=mar&page=1&page_size=1",
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["total_pages"], 1);
}

#[tokio::test]
async fn list_enrollments_q_matches_student_fields_case_insensitively() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year_id = id_of(&create_year(&app, &token, 2026).await);
    let primary = level_id(&app, &token, "primary").await;
    let course = create_course(&app, &token, &year_id, &primary, None, 30).await;

    let maria = create_named_student(&app, &token, "María", "García", "EST-MARIA").await;
    let pedro = create_named_student(&app, &token, "Pedro", "López", "EST-PEDRO").await;
    create_enrollment(&app, &token, &id_of(&maria), &id_of(&course)).await;
    create_enrollment(&app, &token, &id_of(&pedro), &id_of(&course)).await;

    let (status, body) = get_json(&app, &token, "/api/v1/enrollments?q=mar").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["student"]["first_names"], "María");

    let (status, body) = get_json(&app, &token, "/api/v1/enrollments?q=GARC").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");

    let (status, body) = get_json(&app, &token, "/api/v1/enrollments?q=EST-MARIA").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");

    let (status, body) = get_json(&app, &token, "/api/v1/enrollments?q=zzz-no-existe").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    let (status, body) =
        get_json(&app, &token, "/api/v1/enrollments?q=mar&page=1&page_size=1").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["total_pages"], 1);
}

#[tokio::test]
async fn list_enrollments_with_q_respects_teacher_scope() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let fixture = setup_teacher_scope_fixture(&app, &token).await;

    let team = create_named_student(&app, &token, "Equipo", "QSCOPE", "EST-Q1").await;
    let specialty = create_named_student(&app, &token, "Especial", "QSCOPE", "EST-Q2").await;
    let foreign = create_named_student(&app, &token, "Ajeno", "QSCOPE", "EST-Q3").await;
    let only_foreign = create_named_student(&app, &token, "Solo", "QFOREIGN", "EST-Q4").await;
    create_enrollment(&app, &token, &id_of(&team), &fixture.team_course).await;
    create_enrollment(&app, &token, &id_of(&specialty), &fixture.specialty_course).await;
    create_enrollment(&app, &token, &id_of(&foreign), &fixture.foreign_course).await;
    create_enrollment(&app, &token, &id_of(&only_foreign), &fixture.foreign_course).await;

    let path = format!(
        "/api/v1/enrollments?school_year_id={}&q=qscope&page=1&page_size=50",
        fixture.year_id
    );
    let (status, body) = get_json(&app, &token, &path).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 3, "el rol global no se recorta");

    let guide = teacher_session(&app, &fixture.guide, "scope-guide@test.edu").await;
    let (status, body) = get_json(&app, &guide, &path).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "la guía solo ve su matrícula");
    assert_eq!(body["items"][0]["student"]["last_names"], "QSCOPE");

    let specialist = teacher_session(&app, &fixture.specialist, "scope-specialist@test.edu").await;
    let (status, body) = get_json(&app, &specialist, &path).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "el especialista solo ve su materia");
    assert_eq!(body["items"][0]["student"]["first_names"], "Especial");

    // Un `q` que solo coincide con una matrícula fuera de alcance no filtra
    // existencia: la guía no la ve.
    let path_foreign = format!(
        "/api/v1/enrollments?school_year_id={}&q=qforeign&page=1&page_size=50",
        fixture.year_id
    );
    let (status, body) = get_json(&app, &token, &path_foreign).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);
    let (status, body) = get_json(&app, &guide, &path_foreign).await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);
}

#[tokio::test]
async fn list_courses_with_q_respects_teacher_scope() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let fixture = setup_teacher_scope_fixture(&app, &token).await;

    // Tres cursos del mismo nivel → secciones A (equipo), B (especialidad),
    // C (ajeno).
    let path_c = format!(
        "/api/v1/courses?school_year_id={}&q=c&page=1&page_size=50",
        fixture.year_id
    );
    let (status, body) = get_json(&app, &token, &path_c).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["id"], fixture.foreign_course);

    let guide = teacher_session(&app, &fixture.guide, "scope-guide@test.edu").await;
    let (status, body) = get_json(&app, &guide, &path_c).await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        body["total_items"], 0,
        "el docente no ve cursos ajenos con q"
    );

    let path_a = format!(
        "/api/v1/courses?school_year_id={}&q=a&page=1&page_size=50",
        fixture.year_id
    );
    let (status, body) = get_json(&app, &guide, &path_a).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["id"], fixture.team_course);

    // `q` por nivel coincide con los tres cursos, pero el docente sigue
    // recortado antes de paginar.
    let path_level = format!(
        "/api/v1/courses?school_year_id={}&q=grado&page=1&page_size=50",
        fixture.year_id
    );
    let (status, body) = get_json(&app, &token, &path_level).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 3);
    let (status, body) = get_json(&app, &guide, &path_level).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);
}

// =============================================================================
// Bloque 4B (segundo pase) — búsqueda `q` en "Especialistas del año"
// =============================================================================

#[tokio::test]
async fn list_specialist_assignments_q_matches_teacher_and_subject() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year_a = id_of(&create_year(&app, &token, 2026).await);
    let year_b = id_of(&create_year(&app, &token, 2027).await);
    let primary = level_id(&app, &token, "primary").await;

    let guide_a = create_employee(&app, &token, "GUIDE-2026-A", "teacher").await;
    let guide_b = create_employee(&app, &token, "GUIDE-2026-B", "teacher").await;
    let guide_c = create_employee(&app, &token, "GUIDE-2027", "teacher").await;
    let maria = create_employee(&app, &token, "MARIA", "teacher").await;
    let pedro = create_employee(&app, &token, "PEDRO", "teacher").await;
    let otro = create_employee(&app, &token, "OTRO", "teacher").await;

    create_course(&app, &token, &year_a, &primary, Some(&id_of(&guide_a)), 30).await;
    create_course(&app, &token, &year_a, &primary, Some(&id_of(&guide_b)), 30).await;
    create_course(&app, &token, &year_b, &primary, Some(&id_of(&guide_c)), 30).await;

    let english = create_subject_with_stages(&app, &token, "Inglés", true, false, true).await;
    let music = create_subject_with_stages(&app, &token, "Música", true, false, true).await;

    for (year, subject, employee) in [
        (&year_a, &english, &maria),
        (&year_a, &music, &pedro),
        (&year_b, &english, &otro),
    ] {
        let (status, body) = post_json(
            &app,
            &token,
            "/api/v1/specialist-assignments",
            &json!({
                "school_year_id": year,
                "subject_id": id_of(subject),
                "employee_id": id_of(employee)
            }),
        )
        .await;
        assert_eq!(status, 201, "crear especialista: {body}");
    }

    let base =
        format!("/api/v1/specialist-assignments?school_year_id={year_a}&page=1&page_size=50");
    let (status, body) = get_json(&app, &token, &base).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 2, "{body}");

    // Parcial y case-insensitive por el nombre del docente ("Empleado MARIA").
    let (status, body) = get_json(&app, &token, &format!("{base}&q=mar")).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["employee"]["employee_code"], "MARIA");

    // También por apellido/nombre ("Empleado PEDRO") y por código.
    let (status, body) = get_json(&app, &token, &format!("{base}&q=PED")).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["employee"]["employee_code"], "PEDRO");

    // Parcial y case-insensitive por el nombre de la materia ("Inglés").
    let (status, body) = get_json(&app, &token, &format!("{base}&q=ING")).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["subject"]["name"], "Inglés");

    // Sin coincidencias.
    let (status, body) = get_json(&app, &token, &format!("{base}&q=zzz-no-existe")).await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);

    // Paginación sobre el conjunto filtrado.
    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/specialist-assignments?school_year_id={year_a}&q=mar&page=1&page_size=1"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["total_pages"], 1);

    // El recorte por año sigue intacto: `q` no filtra existencia de otro año.
    let other_year =
        format!("/api/v1/specialist-assignments?school_year_id={year_b}&page=1&page_size=50");
    let (status, body) = get_json(&app, &token, &format!("{other_year}&q=ING")).await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["employee"]["employee_code"], "OTRO");

    let (status, body) = get_json(&app, &token, &format!("{other_year}&q=mar")).await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().map(Vec::len), Some(0));
    assert_eq!(body["total_items"], 0);
}

/// Un docente no puede usar UUIDs ajenos para abrir detalle de cursos,
/// materias, matrículas ni asignaciones fuera de su alcance.
#[tokio::test]
async fn teacher_detail_gets_are_scoped_to_visible_courses() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let fixture = setup_teacher_scope_fixture(&app, &token).await;
    let guide = teacher_session(&app, &fixture.guide, "detail-guide@test.edu").await;

    // El guía sí ve su propia sección.
    let (status, _) = get_json(
        &app,
        &guide,
        &format!("/api/v1/courses/{}", fixture.team_course),
    )
    .await;
    assert_eq!(status, 200);

    // Materia y matrícula en un curso totalmente ajeno.
    let subject = create_subject(&app, &token, "DETAIL-SCOPE", false).await;
    add_course_subject(
        &app,
        &token,
        &fixture.foreign_course,
        &id_of(&subject),
        None,
    )
    .await;
    let student = create_student(&app, &token, "EST-DETAIL-SCOPE").await;
    let enrollment =
        create_enrollment(&app, &token, &id_of(&student), &fixture.foreign_course).await;

    for path in [
        format!("/api/v1/courses/{}", fixture.foreign_course),
        format!("/api/v1/courses/{}/subjects", fixture.foreign_course),
        format!("/api/v1/enrollments/{}", id_of(&enrollment)),
    ] {
        let (status, body) = get_json(&app, &guide, &path).await;
        assert_eq!(status, 404, "{path}: {body}");
        assert_eq!(body["error"], "not_found", "{path}");
    }

    // Una asignación real del curso de especialidad (fuera del alcance de la
    // guía) tampoco debe filtrarse por UUID.
    let course_subjects = course_subject_entity::Entity::find()
        .filter(course_subject_entity::Column::CourseId.eq(uuid(&fixture.specialty_course)))
        .all(&app.app_context.db)
        .await
        .expect("materias del curso de especialidad");
    let cs_ids: Vec<Uuid> = course_subjects.iter().map(|row| row.id).collect();
    let assignment = teacher_assignments::Entity::find()
        .filter(teacher_assignments::Column::CourseSubjectId.is_in(cs_ids))
        .one(&app.app_context.db)
        .await
        .expect("consulta de asignaciones")
        .expect("el especialista tiene una asignación");
    let (status, body) = get_json(
        &app,
        &guide,
        &format!("/api/v1/teacher-assignments/{}", assignment.id),
    )
    .await;
    assert_eq!(status, 404, "{body}");

    // El selector de compañeros de aula es de oficina.
    let (status, body) = get_json(
        &app,
        &guide,
        &format!(
            "/api/v1/specialist-assignments/available-teachers?school_year_id={}&for=homeroom",
            fixture.year_id
        ),
    )
    .await;
    assert_eq!(status, 403, "{body}");
    assert_eq!(body["error"], "forbidden");
}

// ── Promoción en lote (ADR-0025) ───────────────────────────────────────────

#[tokio::test]
async fn promote_batch_is_idempotent_and_enforces_capacity_atomically() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;

    let source_year = create_year(&app, &token, 2032).await;
    let source_year_id = id_of(&source_year);
    patch_year_status(&app, &token, &source_year_id, "active").await;
    let target_year = create_year(&app, &token, 2033).await;
    let target_year_id = id_of(&target_year);

    let level = level_id(&app, &token, "primary").await;
    let source_course = create_course(&app, &token, &source_year_id, &level, None, 30).await;
    let target_course = create_course(&app, &token, &target_year_id, &level, None, 2).await;
    let source_course_id = id_of(&source_course);
    let target_course_id = id_of(&target_course);

    let first = create_student(&app, &token, "EST-PROM-1").await;
    let second = create_student(&app, &token, "EST-PROM-2").await;
    let third = create_student(&app, &token, "EST-PROM-3").await;
    let graduated = create_student(&app, &token, "EST-PROM-G").await;
    let withdrawn = create_student(&app, &token, "EST-PROM-W").await;
    let first_enrollment = create_enrollment(&app, &token, &id_of(&first), &source_course_id).await;
    let second_enrollment =
        create_enrollment(&app, &token, &id_of(&second), &source_course_id).await;
    let third_enrollment = create_enrollment(&app, &token, &id_of(&third), &source_course_id).await;
    let graduated_enrollment =
        create_enrollment(&app, &token, &id_of(&graduated), &source_course_id).await;
    let withdrawn_enrollment =
        create_enrollment(&app, &token, &id_of(&withdrawn), &source_course_id).await;

    for (enrollment, status, withdrawal_date) in [
        (&first_enrollment, EnrollmentStatus::Promoted, None),
        (&second_enrollment, EnrollmentStatus::Repeating, None),
        (&third_enrollment, EnrollmentStatus::Promoted, None),
        (&graduated_enrollment, EnrollmentStatus::Graduated, None),
        (
            &withdrawn_enrollment,
            EnrollmentStatus::Withdrawn,
            Some(chrono::Local::now().date_naive()),
        ),
    ] {
        enrollment_entity::ActiveModel {
            id: ActiveValue::Unchanged(uuid(&id_of(enrollment))),
            status: ActiveValue::Set(status),
            withdrawal_date: ActiveValue::Set(withdrawal_date),
            ..Default::default()
        }
        .update(&app.app_context.db)
        .await
        .expect("source enrollment status");
    }
    // El año origen debe cerrarse para promover; el destino puede quedar
    // `planned` (la promoción acepta años `planned` o `active`).
    patch_year_status(&app, &token, &source_year_id, "closed").await;

    let path = "/api/v1/enrollments/promote-batch";
    let payload = json!({
        "source_course_id": source_course_id,
        "target_course_id": target_course_id,
        "enrollment_ids": [
            id_of(&first_enrollment),
            id_of(&second_enrollment),
            id_of(&graduated_enrollment),
        ],
    });
    let (status, body) = post_json(&app, &token, path, &payload).await;
    assert_eq!(status, 200, "promover en lote: {body}");
    assert_eq!(body["created"], 2, "{body}");
    assert_eq!(body["skipped_graduated"], 1, "{body}");
    assert_eq!(body["skipped_ineligible"], 1, "{body}");
    assert_eq!(body["skipped_unselected"], 1, "{body}");
    assert_eq!(
        body["created_enrollment_ids"]
            .as_array()
            .expect("ids")
            .len(),
        2
    );

    let (_, created_detail) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/enrollments/{}",
            body["created_enrollment_ids"][0].as_str().expect("id")
        ),
    )
    .await;
    assert_eq!(created_detail["course_id"], target_course_id);
    assert_eq!(created_detail["status"], "active");

    let (status, retry) = post_json(&app, &token, path, &payload).await;
    assert_eq!(status, 200, "reintento: {retry}");
    assert_eq!(retry["created"], 0, "{retry}");
    assert_eq!(retry["skipped_already_enrolled"], 2, "{retry}");

    // El tercer estudiante no cabe en el destino (capacidad 2) y se rechaza
    // dentro de la transacción, sin dejar matrícula huérfana.
    let (status, body) = post_json(
        &app,
        &token,
        path,
        &json!({
            "source_course_id": source_course_id,
            "target_course_id": target_course_id,
            "enrollment_ids": [id_of(&third_enrollment)],
        }),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "course_capacity_exceeded");
    let (_, still_source) = get_json(
        &app,
        &token,
        &format!("/api/v1/enrollments/{}", id_of(&third_enrollment)),
    )
    .await;
    assert_eq!(still_source["course_id"], source_course_id);
}

#[tokio::test]
async fn promote_batch_requires_enrollment_manage_and_closed_source_year() {
    let app = TestApp::spawn().await;
    let (director, _, _) = director_session(&app).await;
    let source_year = create_year(&app, &director, 2034).await;
    let source_year_id = id_of(&source_year);
    patch_year_status(&app, &director, &source_year_id, "active").await;
    let target_year = create_year(&app, &director, 2035).await;
    let target_year_id = id_of(&target_year);
    let level = level_id(&app, &director, "primary").await;
    let source_course = create_course(&app, &director, &source_year_id, &level, None, 30).await;
    let target_course = create_course(&app, &director, &target_year_id, &level, None, 30).await;
    let payload = json!({
        "source_course_id": id_of(&source_course),
        "target_course_id": id_of(&target_course),
    });
    let path = "/api/v1/enrollments/promote-batch";

    let (status, body) = post_json(&app, &director, path, &payload).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "source_year_not_closed");

    let teacher = create_employee(&app, &director, "DOC-PROM", "teacher").await;
    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: "prom_teacher".to_string(),
            email: "prom-teacher@test.edu".to_string(),
            password: prepare_data::USER_PASSWORD.to_string(),
        },
    )
    .await
    .expect("teacher user");
    let mut active: users::ActiveModel = user.into();
    active.employee_id = ActiveValue::Set(Some(uuid(&id_of(&teacher))));
    active
        .update(&app.app_context.db)
        .await
        .expect("linked teacher user");
    let teacher_token =
        prepare_data::login(&app, "prom-teacher@test.edu", prepare_data::USER_PASSWORD)
            .await
            .token;
    let (status, body) = post_json(&app, &teacher_token, path, &payload).await;
    assert_eq!(status, 403, "{body}");
}

// ── Clonación de estructura (ADR-0026) ──────────────────────────────────────

fn clone_body(source_id: &str, team: bool, specialists: bool) -> Value {
    json!({
        "source_school_year_id": source_id,
        "copy_homeroom_team": team,
        "copy_specialists": specialists,
        "copy_capacity": true,
    })
}

async fn clone_preview(
    app: &TestApp,
    token: &str,
    target_id: &str,
    source_id: &str,
    team: bool,
    specialists: bool,
) -> (u16, Value) {
    let path = format!(
        "/api/v1/school-years/{target_id}/clone-structure/preview\
         ?source_school_year_id={source_id}&copy_homeroom_team={team}&copy_specialists={specialists}"
    );
    get_json(app, token, &path).await
}

async fn clone_post(
    app: &TestApp,
    token: &str,
    target_id: &str,
    source_id: &str,
    team: bool,
    specialists: bool,
) -> (u16, Value) {
    post_json(
        app,
        token,
        &format!("/api/v1/school-years/{target_id}/clone-structure"),
        &clone_body(source_id, team, specialists),
    )
    .await
}

async fn assign_year_specialist(
    app: &TestApp,
    token: &str,
    year_id: &str,
    subject_id: &str,
    employee_id: &str,
) {
    let (status, body) = post_json(
        app,
        token,
        "/api/v1/specialist-assignments",
        &json!({
            "school_year_id": year_id,
            "subject_id": subject_id,
            "employee_id": employee_id,
        }),
    )
    .await;
    assert_eq!(status, 201, "assign specialist failed ({status}): {body}");
}

async fn delete_employee(app: &TestApp, token: &str, employee_id: &str) {
    let (key, value) = header(token);
    let response = app
        .server
        .delete(&format!("/api/v1/employees/{employee_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 204, "{}", response.text());
}

#[tokio::test]
async fn clone_structure_rejects_non_planned_target_same_year_and_teacher_role() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2036).await;
    let source_id = id_of(&source);
    let target = create_year(&app, &token, 2037).await;
    let target_id = id_of(&target);

    let (status, body) = clone_post(&app, &token, &source_id, &source_id, false, false).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(error_code(&body.to_string()), "validation_error");

    patch_year_status(&app, &token, &target_id, "active").await;
    let (status, body) = clone_post(&app, &token, &target_id, &source_id, false, false).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "school_year_not_planned");
    let (status, _) = clone_preview(&app, &token, &target_id, &source_id, false, false).await;
    assert_eq!(status, 409);

    let employee = create_employee(&app, &token, "CLONE-TEACHER", "teacher").await;
    let teacher = teacher_session(&app, &id_of(&employee), "clone-teacher@test.edu").await;
    let (status, _) = clone_post(&app, &teacher, &target_id, &source_id, false, false).await;
    assert_eq!(status, 403);
}

#[tokio::test]
async fn clone_structure_preview_matches_result_and_copies_pensum_verbatim() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2036).await;
    let source_id = id_of(&source);
    let target = create_year(&app, &token, 2037).await;
    let target_id = id_of(&target);
    let level = level_id(&app, &token, "primary").await;
    let math =
        create_subject_with_stages(&app, &token, "CLONE-MATEMATICA", false, false, true).await;

    let guide = create_employee(&app, &token, "CLONE-SLOT-GUIDE", "teacher").await;
    create_course(&app, &token, &source_id, &level, Some(&id_of(&guide)), 32).await;
    let second = create_course(&app, &token, &source_id, &level, None, 30).await;
    assert_eq!(second["section"], "B");
    // La primera sección se promueve de `U` a `A` al abrir la segunda; hay que
    // releer porque la respuesta del primer alta es anterior al renombrado.
    let (_, source_courses) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={source_id}&page=1&page_size=50"),
    )
    .await;
    let first = source_courses["items"]
        .as_array()
        .expect("source items")
        .iter()
        .find(|course| course["section"] == "A")
        .expect("promoted section A")
        .clone();

    // Ajuste manual del pensum: debe sobrevivir a la clonación.
    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(&first)
        ),
    )
    .await;
    let course_subject_id = course_subject_id_for(&subjects, &id_of(&math));
    let (key, value) = header(&token);
    let patched = app
        .server
        .patch(&format!(
            "/api/v1/courses/{}/subjects/{course_subject_id}",
            id_of(&first)
        ))
        .add_header(key, value)
        .json(&json!({ "weekly_hours": 7, "report_card_order": 3 }))
        .await;
    assert_eq!(patched.status_code(), 200, "{}", patched.text());

    // El origen tiene matrícula y horario: ninguno debe copiarse.
    let student = create_student(&app, &token, "CLONE-EST").await;
    create_enrollment(&app, &token, &id_of(&student), &id_of(&first)).await;
    let (status, slot) = post_json(
        &app,
        &token,
        "/api/v1/schedule-slots",
        &json!({
            "course_id": id_of(&first),
            "course_subject_id": course_subject_id,
            "day_of_week": 1,
            "starts_at": "08:00:00",
            "ends_at": "09:00:00",
        }),
    )
    .await;
    assert_eq!(status, 201, "{slot}");

    patch_year_status(&app, &token, &source_id, "active").await;
    patch_year_status(&app, &token, &source_id, "closed").await;

    let (status, preview) = clone_preview(&app, &token, &target_id, &source_id, false, false).await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(
        preview["planned_courses"]
            .as_array()
            .expect("courses")
            .len(),
        2
    );

    let (status, result) = clone_post(&app, &token, &target_id, &source_id, false, false).await;
    assert_eq!(status, 201, "{result}");
    assert_eq!(result["created_courses"], 2);
    assert_eq!(result["created_course_subjects"], 2);
    assert_eq!(
        result["skipped_existing_courses"]
            .as_array()
            .expect("skips")
            .len(),
        0
    );

    let (_, target_courses) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={target_id}&page=1&page_size=50"),
    )
    .await;
    let items = target_courses["items"].as_array().expect("target items");
    assert_eq!(items.len(), 2);
    let first_target = items
        .iter()
        .find(|course| course["section"] == "A")
        .expect("section A");
    assert_eq!(first_target["max_capacity"], 32);
    let second_target = items
        .iter()
        .find(|course| course["section"] == "B")
        .expect("section B");
    assert_eq!(second_target["max_capacity"], 30);

    let (_, copied_subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(first_target)
        ),
    )
    .await;
    let copied = copied_subjects["items"]
        .as_array()
        .expect("copied subjects")
        .iter()
        .find(|item| item["subject_id"] == id_of(&math))
        .expect("copied math subject");
    assert_eq!(copied["weekly_hours"], 7);
    assert_eq!(copied["report_card_order"], 3);

    assert!(
        enrollment_entity::Entity::find()
            .filter(enrollment_entity::Column::SchoolYearId.eq(uuid(&target_id)))
            .all(&app.app_context.db)
            .await
            .expect("target enrollments")
            .is_empty()
    );
    assert!(
        schedule_slots::Entity::find()
            .filter(schedule_slots::Column::SchoolYearId.eq(uuid(&target_id)))
            .all(&app.app_context.db)
            .await
            .expect("target slots")
            .is_empty()
    );

    let (status, second) = clone_post(&app, &token, &target_id, &source_id, false, false).await;
    assert_eq!(status, 201, "{second}");
    assert_eq!(second["created_courses"], 0);
    assert_eq!(second["created_course_subjects"], 0);
    assert_eq!(
        second["skipped_existing_courses"]
            .as_array()
            .expect("skips")
            .len(),
        2
    );
}

#[tokio::test]
async fn clone_structure_copies_team_and_reports_inactive_teachers() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2036).await;
    let source_id = id_of(&source);
    let target = create_year(&app, &token, 2037).await;
    let target_id = id_of(&target);
    let level = level_id(&app, &token, "primary").await;
    create_subject_with_stages(&app, &token, "CLONE-GUIA-MATERIA", false, false, true).await;

    let guide = create_employee(&app, &token, "CLONE-GUIDE", "teacher").await;
    let assistant = create_employee(&app, &token, "CLONE-ASSISTANT", "teacher").await;
    let substitute = create_employee(&app, &token, "CLONE-SUBSTITUTE", "teacher").await;
    let (status, source_course) = post_json(
        &app,
        &token,
        "/api/v1/courses",
        &json!({
            "school_year_id": source_id,
            "academic_level_id": level,
            "homeroom_teacher_id": id_of(&guide),
            "assistant_teacher_id": id_of(&assistant),
            "substitute_teacher_id": id_of(&substitute),
            "max_capacity": 28,
        }),
    )
    .await;
    assert_eq!(status, 201, "{source_course}");

    delete_employee(&app, &token, &id_of(&assistant)).await;
    delete_employee(&app, &token, &id_of(&substitute)).await;

    let (status, result) = clone_post(&app, &token, &target_id, &source_id, true, false).await;
    assert_eq!(status, 201, "{result}");
    assert_eq!(result["created_team_members"], 1);
    let skipped = result["skipped_inactive_teachers"]
        .as_array()
        .expect("skipped teachers");
    assert_eq!(skipped.len(), 2);
    assert!(
        skipped
            .iter()
            .all(|teacher| teacher["reason"] == "inactive")
    );

    let (_, courses) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={target_id}&page=1&page_size=50"),
    )
    .await;
    let cloned = &courses["items"][0];
    assert_eq!(cloned["homeroom_teacher_id"], id_of(&guide));
    assert!(cloned["assistant_teacher_id"].is_null());
    assert!(cloned["substitute_teacher_id"].is_null());
    assert_eq!(cloned["max_capacity"], 28);

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=10",
            id_of(cloned)
        ),
    )
    .await;
    let course_subject = &subjects["items"][0];
    let assignments =
        assignments_for_course_subject(&app, course_subject["id"].as_str().expect("id")).await;
    let primaries = active_primary(&assignments);
    assert_eq!(primaries.len(), 1);
    assert_eq!(primaries[0].employee_id.to_string(), id_of(&guide));
}

#[tokio::test]
async fn clone_structure_copies_specialists_and_skips_the_same_specialist_on_repeat() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2036).await;
    let source_id = id_of(&source);
    let target = create_year(&app, &token, 2037).await;
    let target_id = id_of(&target);
    let level = level_id(&app, &token, "primary").await;
    let english = create_subject_with_stages(&app, &token, "CLONE-INGLES", true, false, true).await;
    create_course(&app, &token, &source_id, &level, None, 30).await;
    let specialist = create_employee(&app, &token, "CLONE-SPECIALIST", "teacher").await;
    assign_year_specialist(
        &app,
        &token,
        &source_id,
        &id_of(&english),
        &id_of(&specialist),
    )
    .await;

    let (status, result) = clone_post(&app, &token, &target_id, &source_id, false, true).await;
    assert_eq!(status, 201, "{result}");
    assert_eq!(result["created_specialists"], 1);

    let (_, listed) = get_json(
        &app,
        &token,
        &format!("/api/v1/specialist-assignments?school_year_id={target_id}&page=1&page_size=50"),
    )
    .await;
    assert_eq!(listed["total_items"], 1);
    assert_eq!(listed["items"][0]["employee"]["id"], id_of(&specialist));

    let (status, second) = clone_post(&app, &token, &target_id, &source_id, false, true).await;
    assert_eq!(status, 201, "{second}");
    assert_eq!(second["created_courses"], 0);
    assert_eq!(second["created_specialists"], 0);
    assert_eq!(second["skipped_existing_specialists"], 1);
    assert!(
        second["skipped_conflicting_teachers"]
            .as_array()
            .expect("conflicts")
            .is_empty()
    );
}

#[tokio::test]
async fn clone_structure_reports_a_different_target_specialist_without_aborting() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2036).await;
    let source_id = id_of(&source);
    let target = create_year(&app, &token, 2037).await;
    let target_id = id_of(&target);
    let level = level_id(&app, &token, "primary").await;
    let english =
        create_subject_with_stages(&app, &token, "CLONE-INGLES-2", true, false, true).await;
    create_course(&app, &token, &source_id, &level, None, 30).await;
    create_course(&app, &token, &target_id, &level, None, 30).await;

    let source_specialist = create_employee(&app, &token, "CLONE-SPEC-A", "teacher").await;
    let target_specialist = create_employee(&app, &token, "CLONE-SPEC-B", "teacher").await;
    assign_year_specialist(
        &app,
        &token,
        &source_id,
        &id_of(&english),
        &id_of(&source_specialist),
    )
    .await;
    assign_year_specialist(
        &app,
        &token,
        &target_id,
        &id_of(&english),
        &id_of(&target_specialist),
    )
    .await;

    let (status, result) = clone_post(&app, &token, &target_id, &source_id, false, true).await;
    assert_eq!(status, 201, "{result}");
    assert_eq!(result["created_specialists"], 0);
    let conflicts = result["skipped_conflicting_teachers"]
        .as_array()
        .expect("conflicts");
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0]["reason"], "specialty_already_assigned_in_year");
}

#[tokio::test]
async fn clone_structure_reports_a_specialist_who_holds_a_target_course_role() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2036).await;
    let source_id = id_of(&source);
    let target = create_year(&app, &token, 2037).await;
    let target_id = id_of(&target);
    let level = level_id(&app, &token, "primary").await;
    let english =
        create_subject_with_stages(&app, &token, "CLONE-INGLES-3", true, false, true).await;
    create_course(&app, &token, &source_id, &level, None, 30).await;
    let specialist = create_employee(&app, &token, "CLONE-SPEC-ROLE", "teacher").await;
    assign_year_specialist(
        &app,
        &token,
        &source_id,
        &id_of(&english),
        &id_of(&specialist),
    )
    .await;
    create_course(
        &app,
        &token,
        &target_id,
        &level,
        Some(&id_of(&specialist)),
        30,
    )
    .await;

    let (status, result) = clone_post(&app, &token, &target_id, &source_id, false, true).await;
    assert_eq!(status, 201, "{result}");
    assert_eq!(result["created_specialists"], 0);
    let conflicts = result["skipped_conflicting_teachers"]
        .as_array()
        .expect("conflicts");
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0]["reason"], "already_assigned_in_year");
}

#[tokio::test]
async fn clone_structure_recognizes_a_specialist_among_several_target_holders() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let source = create_year(&app, &token, 2039).await;
    let target = create_year(&app, &token, 2040).await;
    let source_id = id_of(&source);
    let target_id = id_of(&target);
    let level = level_id(&app, &token, "primary").await;
    let english =
        create_subject_with_stages(&app, &token, "CLONE-MIX-INGLES", true, false, true).await;
    let physical =
        create_subject_with_stages(&app, &token, "CLONE-MIX-EF", true, false, true).await;
    create_course(&app, &token, &source_id, &level, None, 30).await;

    let english_specialist = create_employee(&app, &token, "CLONE-MIX-A", "teacher").await;
    let physical_specialist = create_employee(&app, &token, "CLONE-MIX-B", "teacher").await;
    assign_year_specialist(
        &app,
        &token,
        &source_id,
        &id_of(&english),
        &id_of(&english_specialist),
    )
    .await;
    assign_year_specialist(
        &app,
        &token,
        &source_id,
        &id_of(&physical),
        &id_of(&physical_specialist),
    )
    .await;

    // Dos secciones del destino imparten Inglés, cada una con un titular
    // distinto: el candidato del origen y otro docente. El primero debe
    // contarse como ya vigente, no como conflicto (la regla C se aplica por
    // materia de curso, no por materia del año).
    let other_teacher = create_employee(&app, &token, "CLONE-MIX-C", "teacher").await;
    let target_courses = [
        create_course(&app, &token, &target_id, &level, None, 30).await,
        create_course(&app, &token, &target_id, &level, None, 30).await,
    ];
    let mut english_course_subjects = Vec::new();
    for course in &target_courses {
        let (_, listed) = get_json(
            &app,
            &token,
            &format!(
                "/api/v1/courses/{}/subjects?page=1&page_size=50",
                id_of(course)
            ),
        )
        .await;
        english_course_subjects.push(
            listed["items"]
                .as_array()
                .expect("course subjects")
                .iter()
                .find(|item| item["subject"]["name"] == "CLONE-MIX-INGLES")
                .expect("materia de Inglés en el destino")["id"]
                .as_str()
                .expect("course subject id")
                .to_string(),
        );
    }
    for (course_subject_id, employee_id) in english_course_subjects
        .into_iter()
        .zip([id_of(&english_specialist), id_of(&other_teacher)])
    {
        teacher_assignments::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            course_subject_id: ActiveValue::Set(Uuid::parse_str(&course_subject_id).expect("id")),
            employee_id: ActiveValue::Set(Uuid::parse_str(&employee_id).expect("id")),
            role: ActiveValue::Set(TeacherAssignmentRole::Primary),
            status: ActiveValue::Set(TeacherAssignmentStatus::Active),
            valid_from: ActiveValue::Set(None),
            valid_until: ActiveValue::Set(None),
            workload_percentage: ActiveValue::Set(sea_orm::prelude::Decimal::new(10_000, 2)),
            created_at: ActiveValue::Set(chrono::Utc::now().into()),
            updated_at: ActiveValue::Set(chrono::Utc::now().into()),
            deleted_at: ActiveValue::Set(None),
        }
        .insert(&app.app_context.db)
        .await
        .expect("asignación de especialista en el destino");
    }

    let (status, result) = clone_post(&app, &token, &target_id, &source_id, false, true).await;
    assert_eq!(status, 201, "{result}");
    assert_eq!(result["skipped_existing_specialists"], 1, "{result}");
    // El especialista de Educación Física se propaga a las dos secciones del año.
    assert_eq!(result["created_specialists"], 2, "{result}");
    let conflicts = result["skipped_conflicting_teachers"]
        .as_array()
        .expect("conflicts");
    assert!(conflicts.is_empty(), "{conflicts:?}");
}

// ── Promoción de año completo (ADR-0027) ────────────────────────────────────

async fn level_number_id(app: &TestApp, token: &str, stage: &str, number: i64) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .get("/api/v1/academic-levels")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    body_json(&response.text())
        .as_array()
        .expect("levels")
        .iter()
        .find(|level| {
            level["stage"] == stage && level["level_number"] == number && level["is_active"] == true
        })
        .and_then(|level| level["id"].as_str())
        .expect("active level")
        .to_string()
}

async fn set_enrollment_status(app: &TestApp, enrollment_id: &str, status: EnrollmentStatus) {
    let withdrawal_date = if status == EnrollmentStatus::Withdrawn {
        Some(chrono::Local::now().date_naive())
    } else {
        None
    };
    enrollment_entity::ActiveModel {
        id: ActiveValue::Set(uuid(enrollment_id)),
        status: ActiveValue::Set(status),
        withdrawal_date: ActiveValue::Set(withdrawal_date),
        ..Default::default()
    }
    .update(&app.app_context.db)
    .await
    .expect("estado de matrícula");
}

async fn promote_preview(app: &TestApp, token: &str, target: &str, source: &str) -> (u16, Value) {
    get_json(
        app,
        token,
        &format!(
            "/api/v1/school-years/{target}/promote-year/preview?source_school_year_id={source}"
        ),
    )
    .await
}

async fn promote_post(
    app: &TestApp,
    token: &str,
    target: &str,
    source: &str,
    auto_expand: bool,
) -> (u16, Value) {
    post_json(
        app,
        token,
        &format!("/api/v1/school-years/{target}/promote-year"),
        &json!({
            "source_school_year_id": source,
            "auto_expand_capacity": auto_expand,
        }),
    )
    .await
}

#[tokio::test]
async fn promote_year_preview_maps_next_level_and_apply_is_idempotent() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let source = create_year(&app, &token, 2040).await;
    let source_id = id_of(&source);
    patch_year_status(&app, &token, &source_id, "active").await;
    let target = create_year(&app, &token, 2041).await;
    let target_id = id_of(&target);

    let preschool_three = level_number_id(&app, &token, "preschool", 3).await;
    let primary_one = level_number_id(&app, &token, "primary", 1).await;
    let primary_six = level_number_id(&app, &token, "primary", 6).await;
    let source_kindergarten =
        create_course(&app, &token, &source_id, &preschool_three, None, 30).await;
    let source_sixth = create_course(&app, &token, &source_id, &primary_six, None, 30).await;
    let target_first = create_course(&app, &token, &target_id, &primary_one, None, 30).await;
    let target_kindergarten =
        create_course(&app, &token, &target_id, &preschool_three, None, 30).await;

    let promoted_student = create_student(&app, &token, "PY-PROM-1").await;
    let repeating_student = create_student(&app, &token, "PY-REP-1").await;
    let withdrawn_student = create_student(&app, &token, "PY-WITH-1").await;
    let sixth_student = create_student(&app, &token, "PY-SIX-1").await;
    let promoted = create_enrollment(
        &app,
        &token,
        &id_of(&promoted_student),
        &id_of(&source_kindergarten),
    )
    .await;
    let repeating = create_enrollment(
        &app,
        &token,
        &id_of(&repeating_student),
        &id_of(&source_kindergarten),
    )
    .await;
    let withdrawn = create_enrollment(
        &app,
        &token,
        &id_of(&withdrawn_student),
        &id_of(&source_kindergarten),
    )
    .await;
    let sixth =
        create_enrollment(&app, &token, &id_of(&sixth_student), &id_of(&source_sixth)).await;
    patch_year_status(&app, &token, &source_id, "closed").await;
    set_enrollment_status(&app, &id_of(&promoted), EnrollmentStatus::Promoted).await;
    set_enrollment_status(&app, &id_of(&repeating), EnrollmentStatus::Repeating).await;
    set_enrollment_status(&app, &id_of(&withdrawn), EnrollmentStatus::Withdrawn).await;
    set_enrollment_status(&app, &id_of(&sixth), EnrollmentStatus::Promoted).await;

    let (status, preview) = promote_preview(&app, &token, &target_id, &source_id).await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["planned_count"], 2, "{preview}");
    assert_eq!(preview["skipped_unresolved"], 1, "{preview}");
    assert_eq!(preview["skipped"].as_array().expect("skipped").len(), 2);
    assert_eq!(preview["source_school_year_id"], source_id);
    assert_eq!(preview["target_school_year_id"], target_id);
    let planned = preview["planned"].as_array().expect("planned");
    assert_eq!(planned.len(), 2);
    let promoted_target = planned
        .iter()
        .find(|item| item["source_status"] == "promoted")
        .expect("promovido");
    let repeating_target = planned
        .iter()
        .find(|item| item["source_status"] == "repeating")
        .expect("repitiente");
    assert_eq!(promoted_target["target_course_id"], id_of(&target_first));
    assert_eq!(
        repeating_target["target_course_id"],
        id_of(&target_kindergarten)
    );

    let (status, applied) = promote_post(&app, &token, &target_id, &source_id, false).await;
    assert_eq!(status, 200, "{applied}");
    assert_eq!(applied["created"], 2, "{applied}");
    assert_eq!(applied["skipped_ineligible"], 1, "{applied}");
    assert_eq!(applied["skipped_unresolved"], 1, "{applied}");
    let created = applied["created_enrollment_ids"]
        .as_array()
        .expect("created ids");
    assert_eq!(created.len(), 2);
    let mut created_courses = Vec::new();
    for id in created {
        let (_, detail) = get_json(
            &app,
            &token,
            &format!("/api/v1/enrollments/{}", id.as_str().expect("id")),
        )
        .await;
        assert_eq!(detail["school_year_id"], target_id);
        assert_eq!(detail["status"], "active");
        created_courses.push(detail["course_id"].as_str().expect("course id").to_string());
    }
    assert!(created_courses.contains(&id_of(&target_first)));
    assert!(created_courses.contains(&id_of(&target_kindergarten)));
    // La matrícula del año cerrado no se toca.
    let (_, source_detail) = get_json(
        &app,
        &token,
        &format!("/api/v1/enrollments/{}", id_of(&promoted)),
    )
    .await;
    assert_eq!(source_detail["status"], "promoted");
    assert_eq!(source_detail["course_id"], id_of(&source_kindergarten));

    let (status, retry) = promote_post(&app, &token, &target_id, &source_id, false).await;
    assert_eq!(status, 200, "{retry}");
    assert_eq!(retry["created"], 0, "{retry}");
    assert_eq!(retry["skipped_already_enrolled"], 2, "{retry}");
}

#[tokio::test]
async fn promote_year_balances_sections_and_expands_capacity_when_allowed() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let source = create_year(&app, &token, 2042).await;
    let source_id = id_of(&source);
    patch_year_status(&app, &token, &source_id, "active").await;
    let target = create_year(&app, &token, 2043).await;
    let target_id = id_of(&target);
    let preschool_three = level_number_id(&app, &token, "preschool", 3).await;
    let primary_one = level_number_id(&app, &token, "primary", 1).await;
    let source_course = create_course(&app, &token, &source_id, &preschool_three, None, 30).await;
    let target_a = create_course(&app, &token, &target_id, &primary_one, None, 1).await;
    let target_b = create_course(&app, &token, &target_id, &primary_one, None, 1).await;

    for index in 1..=4 {
        let student = create_student(&app, &token, &format!("PY-BAL-{index}")).await;
        let enrollment =
            create_enrollment(&app, &token, &id_of(&student), &id_of(&source_course)).await;
        let _ = enrollment;
    }
    patch_year_status(&app, &token, &source_id, "closed").await;
    let promoted_rows = enrollment_entity::Entity::find()
        .filter(enrollment_entity::Column::CourseId.eq(uuid(&id_of(&source_course))))
        .all(&app.app_context.db)
        .await
        .expect("matrículas del origen");
    for enrollment in promoted_rows {
        set_enrollment_status(&app, &enrollment.id.to_string(), EnrollmentStatus::Promoted).await;
    }

    let (status, preview) = promote_preview(&app, &token, &target_id, &source_id).await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["planned_count"], 4);
    assert_eq!(preview["capacity_conflicts"], 2, "{preview}");
    let mappings: Vec<&str> = preview["planned"]
        .as_array()
        .expect("planned")
        .iter()
        .map(|item| item["mapping"].as_str().expect("mapping"))
        .collect();
    assert!(mappings.iter().all(|mapping| *mapping == "balanced"));
    let courses = preview["courses"].as_array().expect("courses");
    assert_eq!(courses.len(), 2);
    assert!(
        courses
            .iter()
            .all(|course| course["planned_incoming"] == 2 && course["capacity_deficit"] == 1)
    );
    assert!(
        courses
            .iter()
            .all(|course| course["proposed_capacity"] == 1)
    );

    // Sin ampliación, el lote se rechaza sin dejar matrículas a medias.
    let (status, rejected) = promote_post(&app, &token, &target_id, &source_id, false).await;
    assert_eq!(status, 409, "{rejected}");
    assert_eq!(
        error_code(&rejected.to_string()),
        "course_capacity_exceeded"
    );
    let (_, target_students) = get_json(
        &app,
        &token,
        &format!("/api/v1/enrollments?school_year_id={target_id}&page=1&page_size=50"),
    )
    .await;
    assert_eq!(target_students["total_items"], 0, "{target_students}");

    let (status, preview_expanded) = promote_preview(&app, &token, &target_id, &source_id).await;
    // La preview sin flag sigue reportando el déficit y la propuesta sin aplicar.
    assert_eq!(status, 200);
    assert_eq!(preview_expanded["capacity_conflicts"], 2);

    let (status, applied) = promote_post(&app, &token, &target_id, &source_id, true).await;
    assert_eq!(status, 200, "{applied}");
    assert_eq!(applied["created"], 4, "{applied}");
    let expanded = applied["expanded_courses"].as_array().expect("expanded");
    assert_eq!(expanded.len(), 2, "{applied}");
    assert!(expanded.iter().any(|id| *id == id_of(&target_a)));
    assert!(expanded.iter().any(|id| *id == id_of(&target_b)));

    let (_, detail_a) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses/{}", id_of(&target_a)),
    )
    .await;
    assert_eq!(detail_a["max_capacity"], 2, "{detail_a}");

    let audit_rows = stellaria_core::models::academic_audit_logs::Entity::find()
        .filter(
            stellaria_core::models::_entities::academic_audit_logs::Column::Action
                .eq("course.capacity_changed"),
        )
        .all(&app.app_context.db)
        .await
        .expect("auditoría de cupo");
    assert!(!audit_rows.is_empty(), "debe auditar cada ampliación");
    assert!(
        audit_rows
            .iter()
            .any(|row| row.entity_id == uuid(&id_of(&target_a)))
    );
}

#[tokio::test]
async fn promote_year_honours_overrides_and_requires_permissions() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let source = create_year(&app, &token, 2044).await;
    let source_id = id_of(&source);
    patch_year_status(&app, &token, &source_id, "active").await;
    let target = create_year(&app, &token, 2045).await;
    let target_id = id_of(&target);
    let preschool_three = level_number_id(&app, &token, "preschool", 3).await;
    let primary_one = level_number_id(&app, &token, "primary", 1).await;
    let source_course = create_course(&app, &token, &source_id, &preschool_three, None, 30).await;
    let _target_a = create_course(&app, &token, &target_id, &primary_one, None, 30).await;
    let target_b = create_course(&app, &token, &target_id, &primary_one, None, 30).await;

    let mut overrides = Vec::new();
    for index in 1..=2 {
        let student = create_student(&app, &token, &format!("PY-OVR-{index}")).await;
        let enrollment =
            create_enrollment(&app, &token, &id_of(&student), &id_of(&source_course)).await;
        set_enrollment_status(&app, &id_of(&enrollment), EnrollmentStatus::Promoted).await;
        overrides.push(json!({
            "enrollment_id": id_of(&enrollment),
            "target_course_id": id_of(&target_b),
        }));
    }
    patch_year_status(&app, &token, &source_id, "closed").await;

    let (status, applied) = post_json(
        &app,
        &token,
        &format!("/api/v1/school-years/{target_id}/promote-year"),
        &json!({
            "source_school_year_id": source_id,
            "mapping_overrides": overrides,
        }),
    )
    .await;
    assert_eq!(status, 200, "{applied}");
    for id in applied["created_enrollment_ids"]
        .as_array()
        .expect("created ids")
    {
        let (_, detail) = get_json(
            &app,
            &token,
            &format!("/api/v1/enrollments/{}", id.as_str().expect("id")),
        )
        .await;
        assert_eq!(detail["course_id"], id_of(&target_b));
    }

    let teacher = create_employee(&app, &token, "DOC-PY", "teacher").await;
    let teacher_token = teacher_session(&app, &id_of(&teacher), "py-teacher@test.edu").await;
    let (status, _) = promote_preview(&app, &teacher_token, &target_id, &source_id).await;
    assert_eq!(status, 403);

    let admin = create_employee(&app, &token, "ADM-PY", "administrative").await;
    let admin_token = teacher_session(&app, &id_of(&admin), "py-admin@test.edu").await;
    let (status, _) = promote_preview(&app, &admin_token, &target_id, &source_id).await;
    assert_eq!(status, 200, "Administración sí puede previsualizar");
    let (status, forbidden) = promote_post(&app, &admin_token, &target_id, &source_id, true).await;
    assert_eq!(status, 403, "{forbidden}");
    assert_eq!(error_code(&forbidden.to_string()), "forbidden");
}

// ── Cambio de sección y motivo auditado (ADR-0027) ──────────────────────────

async fn change_section(app: &TestApp, token: &str, id: &str, course_id: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(&format!("/api/v1/enrollments/{id}/section"))
        .add_header(key, value)
        .json(&json!({ "course_id": course_id }))
        .await;
    (response.status_code().as_u16(), body_json(&response.text()))
}

async fn patch_enrollment(app: &TestApp, token: &str, id: &str, payload: &Value) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(&format!("/api/v1/enrollments/{id}"))
        .add_header(key, value)
        .json(payload)
        .await;
    (response.status_code().as_u16(), body_json(&response.text()))
}

async fn first_course_subject(app: &TestApp, token: &str, course_id: &str) -> String {
    let (_, body) = get_json(
        app,
        token,
        &format!("/api/v1/courses/{course_id}/subjects?page=1&page_size=10"),
    )
    .await;
    body["items"][0]["id"]
        .as_str()
        .expect("materia del curso")
        .to_string()
}

#[tokio::test]
async fn change_section_moves_within_the_same_level_and_validates_grades() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let year = create_year(&app, &token, 2050).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &token, &year_id, "active").await;
    let level = level_number_id(&app, &token, "primary", 4).await;
    let other_level = level_number_id(&app, &token, "primary", 5).await;
    let section_a = create_course(&app, &token, &year_id, &level, None, 30).await;
    let section_b = create_course(&app, &token, &year_id, &level, None, 30).await;
    let other_level_course = create_course(&app, &token, &year_id, &other_level, None, 30).await;
    let other_year = create_year(&app, &token, 2051).await;
    let other_year_course =
        create_course(&app, &token, &id_of(&other_year), &level, None, 30).await;

    let student = create_student(&app, &token, "CH-SEC-1").await;
    let enrollment = create_enrollment(&app, &token, &id_of(&student), &id_of(&section_a)).await;

    let (status, moved) =
        change_section(&app, &token, &id_of(&enrollment), &id_of(&section_b)).await;
    assert_eq!(status, 200, "{moved}");
    assert_eq!(moved["course_id"], id_of(&section_b));
    assert_eq!(moved["status"], "active");

    let (status, same_course) =
        change_section(&app, &token, &id_of(&enrollment), &id_of(&section_b)).await;
    assert_eq!(status, 400, "{same_course}");
    assert_eq!(error_code(&same_course.to_string()), "validation_error");

    let (status, other_level) = change_section(
        &app,
        &token,
        &id_of(&enrollment),
        &id_of(&other_level_course),
    )
    .await;
    assert_eq!(status, 400, "{other_level}");
    let (status, other_year) = change_section(
        &app,
        &token,
        &id_of(&enrollment),
        &id_of(&other_year_course),
    )
    .await;
    assert_eq!(status, 400, "{other_year}");

    // Un consolidado de lapso en la sección origen bloquea el traslado.
    let subject = create_subject(&app, &token, "CH-SEC-SUBJ", false).await;
    add_course_subject(&app, &token, &id_of(&section_b), &id_of(&subject), None).await;
    let course_subject = first_course_subject(&app, &token, &id_of(&section_b)).await;
    let (_, terms) = get_json(
        &app,
        &token,
        &format!("/api/v1/school-years/{year_id}/terms"),
    )
    .await;
    let term_id = terms[0]["id"].as_str().expect("lapso del año").to_string();
    stellaria_core::models::term_subject_results::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        enrollment_id: ActiveValue::Set(uuid(&id_of(&enrollment))),
        course_subject_id: ActiveValue::Set(uuid(&course_subject)),
        term_id: ActiveValue::Set(uuid(&term_id)),
        quantitative_final: ActiveValue::Set(None),
        qualitative_ebra: ActiveValue::Set(None),
        descriptive_summary: ActiveValue::Set(Some("En proceso".to_string())),
        calculated_at: ActiveValue::Set(chrono::Utc::now().into()),
        closed_at: ActiveValue::Set(None),
        closed_by_employee_id: ActiveValue::Set(None),
    }
    .insert(&app.app_context.db)
    .await
    .expect("resultado de lapso");
    let (status, blocked) =
        change_section(&app, &token, &id_of(&enrollment), &id_of(&section_a)).await;
    assert_eq!(status, 409, "{blocked}");
    assert_eq!(error_code(&blocked.to_string()), "enrollment_has_grades");
}

#[tokio::test]
async fn status_change_with_reason_is_audited() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let year = create_year(&app, &token, 2052).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &token, &year_id, "active").await;
    let level = level_number_id(&app, &token, "primary", 4).await;
    let course = create_course(&app, &token, &year_id, &level, None, 30).await;
    let student = create_student(&app, &token, "CH-AUD-1").await;
    let enrollment = create_enrollment(&app, &token, &id_of(&student), &id_of(&course)).await;

    let (status, updated) = patch_enrollment(
        &app,
        &token,
        &id_of(&enrollment),
        &json!({ "status": "withdrawn", "reason": "Salida del plantel" }),
    )
    .await;
    assert_eq!(status, 200, "{updated}");
    assert_eq!(updated["status"], "withdrawn");
    assert!(updated["withdrawal_date"].is_string());

    let logs = stellaria_core::models::academic_audit_logs::Entity::find()
        .filter(
            stellaria_core::models::_entities::academic_audit_logs::Column::Action
                .eq("enrollment.status_changed"),
        )
        .filter(
            stellaria_core::models::_entities::academic_audit_logs::Column::EntityId
                .eq(uuid(&id_of(&enrollment))),
        )
        .all(&app.app_context.db)
        .await
        .expect("auditoría de estado");
    assert_eq!(logs.len(), 1, "{logs:?}");
    assert_eq!(logs[0].reason.as_deref(), Some("Salida del plantel"));

    let (status, rejected) = patch_enrollment(
        &app,
        &token,
        &id_of(&enrollment),
        &json!({ "reason": "x".repeat(501) }),
    )
    .await;
    assert_eq!(status, 400, "{rejected}");
    assert_eq!(error_code(&rejected.to_string()), "validation_error");
}

// ── Regresiones del simulador de 10 años (B1 y B3) ─────────────────────────

#[tokio::test]
async fn deleting_a_subject_keeps_closed_year_history_readable() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let year = create_year(&app, &token, 2030).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &token, &year_id, "active").await;
    let level = level_number_id(&app, &token, "primary", 3).await;
    let teacher = create_employee(&app, &token, "DOC-B1-HIST", "teacher").await;
    let course = create_course(&app, &token, &year_id, &level, Some(&id_of(&teacher)), 30).await;
    // La materia se crea después del curso: se propaga sola al pensum del año.
    let subject = create_subject_with_stages(&app, &token, "Historia B1", false, false, true).await;
    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=25",
            id_of(&course)
        ),
    )
    .await;
    let cs_id = course_subject_id_for(&subjects, &id_of(&subject));
    let (teacher_token, _) =
        super::grading::teacher_session_with_id(&app, &id_of(&teacher), "b1-hist@test.edu").await;
    let student = create_student(&app, &token, "B1-HIST-EST").await;
    let enrollment = create_enrollment(&app, &token, &id_of(&student), &id_of(&course)).await;
    let terms = super::grading::terms_of_year(&app, &token, &year_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id").to_string();
    for term in &terms {
        let current = term["id"].as_str().expect("term id");
        super::grading::patch_term(&app, &token, &year_id, current, json!({ "is_open": true }))
            .await;
        let evaluation = super::grading::create_evaluation(
            &app,
            &teacher_token,
            &cs_id,
            current,
            "Indicador B1",
            None,
        )
        .await;
        super::grading::publish(&app, &teacher_token, &id_of(&evaluation)).await;
        let (status, body) = super::grading::put_ebra(
            &app,
            &teacher_token,
            &id_of(&evaluation),
            &id_of(&enrollment),
            "A",
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let (status, body) =
            super::grading::calculate(&app, &token, &cs_id, current, json!({})).await;
        assert_eq!(status, 200, "{body}");
    }
    patch_year_status(&app, &token, &year_id, "closed").await;

    let deleted = app
        .server
        .delete(&format!("/api/v1/subjects/{}", id_of(&subject)))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(deleted.status_code(), 204, "{}", deleted.text());

    let book = app
        .server
        .get(&format!(
            "/api/v1/gradebook?course_subject_id={cs_id}&term_id={term_id}"
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(book.status_code(), 200, "{}", book.text());
    let book = body_json(&book.text());
    assert_eq!(book["course_subject"]["subject_name"], "Historia B1");
    assert_eq!(book["school_year_status"], "closed");

    let report = app
        .server
        .get(&format!(
            "/api/v1/enrollments/{}/report-card",
            id_of(&enrollment)
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(report.status_code(), 200, "{}", report.text());

    let pdf = app
        .server
        .get(&format!(
            "/api/v1/courses/{}/report-cards/pdf?term_id={term_id}",
            id_of(&course)
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(pdf.status_code(), 200, "{}", pdf.text());
    assert!(pdf.as_bytes().starts_with(b"%PDF-"));
}

#[tokio::test]
async fn deleting_an_unused_subject_in_an_open_year_cleans_its_pensum() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let year = create_year(&app, &token, 2031).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &token, &year_id, "active").await;
    let level = level_number_id(&app, &token, "primary", 3).await;
    let course = create_course(&app, &token, &year_id, &level, None, 30).await;
    let subject =
        create_subject_with_stages(&app, &token, "Borrar Sin Uso", false, false, true).await;
    let student = create_student(&app, &token, "B1-SIN-USO-EST").await;
    create_enrollment(&app, &token, &id_of(&student), &id_of(&course)).await;
    let terms = super::grading::terms_of_year(&app, &token, &year_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id");
    let impact_path = format!("/api/v1/school-years/{year_id}/terms/{term_id}/close-impact");
    let (_, before) = get_json(&app, &token, &impact_path).await;
    assert!(
        before["enrollments_without_result"].as_u64().unwrap_or(0) > 0,
        "{before}"
    );

    let deleted = app
        .server
        .delete(&format!("/api/v1/subjects/{}", id_of(&subject)))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(deleted.status_code(), 204, "{}", deleted.text());

    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=25",
            id_of(&course)
        ),
    )
    .await;
    assert_eq!(subjects["total_items"], 0, "{subjects}");

    let (_, after) = get_json(&app, &token, &impact_path).await;
    assert_eq!(after["enrollments_without_result"], 0, "{after}");
}

#[tokio::test]
async fn deleting_a_subject_used_in_an_open_year_is_rejected() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let year = create_year(&app, &token, 2032).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &token, &year_id, "active").await;
    let level = level_number_id(&app, &token, "primary", 3).await;
    let teacher = create_employee(&app, &token, "DOC-B1-INUSE", "teacher").await;
    let course = create_course(&app, &token, &year_id, &level, Some(&id_of(&teacher)), 30).await;
    let subject =
        create_subject_with_stages(&app, &token, "Borrar En Uso", false, false, true).await;
    let (_, subjects) = get_json(
        &app,
        &token,
        &format!(
            "/api/v1/courses/{}/subjects?page=1&page_size=25",
            id_of(&course)
        ),
    )
    .await;
    let course_subject_id = course_subject_id_for(&subjects, &id_of(&subject));
    let (teacher_token, _) =
        super::grading::teacher_session_with_id(&app, &id_of(&teacher), "b1-inuse@test.edu").await;
    let terms = super::grading::terms_of_year(&app, &token, &year_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id");
    super::grading::patch_term(&app, &token, &year_id, term_id, json!({ "is_open": true })).await;
    super::grading::create_evaluation(
        &app,
        &teacher_token,
        &course_subject_id,
        term_id,
        "Indicador en uso",
        None,
    )
    .await;

    let deleted = app
        .server
        .delete(&format!("/api/v1/subjects/{}", id_of(&subject)))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 409, "{}", deleted.text());
    assert_eq!(error_code(&deleted.text()), "subject_in_use_in_open_year");
}

#[tokio::test]
async fn clone_structure_skips_a_teacher_with_an_expired_ended_on() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let source = create_year(&app, &token, 2035).await;
    let source_id = id_of(&source);
    patch_year_status(&app, &token, &source_id, "active").await;
    let target = create_year(&app, &token, 2036).await;
    let target_id = id_of(&target);
    let level = level_number_id(&app, &token, "primary", 4).await;
    let teacher = create_employee(&app, &token, "DOC-B3-ENDED", "teacher").await;
    create_course(&app, &token, &source_id, &level, Some(&id_of(&teacher)), 30).await;

    let ended = app
        .server
        .patch(&format!("/api/v1/employees/{}", id_of(&teacher)))
        .add_header(key, value)
        .json(&json!({ "ended_on": "2020-06-30" }))
        .await;
    assert_eq!(ended.status_code(), 200, "{}", ended.text());

    let (status, preview) = clone_preview(&app, &token, &target_id, &source_id, true, false).await;
    assert_eq!(status, 200, "{preview}");
    let skipped = preview["skipped_inactive_teachers"]
        .as_array()
        .expect("skipped_inactive_teachers");
    assert!(!skipped.is_empty(), "{preview}");
    assert!(
        skipped.iter().all(|item| item["reason"] == "inactive"),
        "{preview}"
    );

    let applied = clone_post(&app, &token, &target_id, &source_id, true, false).await;
    assert_eq!(applied.0, 201, "{}", applied.1);
    let skipped = applied.1["skipped_inactive_teachers"]
        .as_array()
        .expect("skipped_inactive_teachers");
    assert!(!skipped.is_empty(), "{}", applied.1);
}
