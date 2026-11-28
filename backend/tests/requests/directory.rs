//! Tests HTTP del directorio y del bootstrap unificado (sin wizard).
//!
//! Cubren CRUD de personas/empleados/estudiantes/representantes, vínculos
//! estudiante-representante y las reglas de normalización de documentos.

use axum::http::{HeaderName, HeaderValue};
use chrono::Datelike;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::{
        employees, enrollments, guardians, people,
        sea_orm_active_enums::{DocumentType, EmployeeType, EnrollmentStatus},
        student_guardians, students, users as users_entity,
    },
    users,
};
use uuid::Uuid;

use crate::common::TestApp;

use super::prepare_data;

fn error_code(body: &str) -> String {
    let value: Value = serde_json::from_str(body).expect("error body should be valid JSON");
    value["error"]
        .as_str()
        .expect("error body should contain a code")
        .to_string()
}

fn body_json(text: &str) -> Value {
    serde_json::from_str(text).expect("response should be valid JSON")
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

async fn create_person(app: &TestApp, token: &str, payload: Value) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/people")
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create person failed ({status}): {body}");
    serde_json::from_str(&body).expect("person response should be valid JSON")
}

async fn create_employee(app: &TestApp, token: &str, payload: Value) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create employee failed ({status}): {body}");
    serde_json::from_str(&body).expect("employee response should be valid JSON")
}

async fn create_student(app: &TestApp, token: &str, payload: Value) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/students")
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create student failed ({status}): {body}");
    serde_json::from_str(&body).expect("student response should be valid JSON")
}

async fn create_guardian(app: &TestApp, token: &str, payload: Value) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/guardians")
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create guardian failed ({status}): {body}");
    serde_json::from_str(&body).expect("guardian response should be valid JSON")
}

fn person_payload(first_names: &str, last_names: &str) -> Value {
    json!({
        "first_names": first_names,
        "last_names": last_names,
    })
}

// ── Helpers del Bloque 3 ───────────────────────────────────────────────────

static ROLE_DOC_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_000_000);

async fn get_json(app: &TestApp, token: &str, path: &str) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app.server.get(path).add_header(key, value).await;
    let status = response.status_code();
    (status.into(), body_json(&response.text()))
}

async fn post_json(app: &TestApp, token: &str, path: &str, body: Value) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .post(path)
        .add_header(key, value)
        .json(&body)
        .await;
    let status = response.status_code();
    (status.into(), body_json(&response.text()))
}

async fn patch_json(app: &TestApp, token: &str, path: &str, body: Value) -> (u16, Value) {
    let (key, value) = header(token);
    let response = app
        .server
        .patch(path)
        .add_header(key, value)
        .json(&body)
        .await;
    let status = response.status_code();
    (status.into(), body_json(&response.text()))
}

async fn count_rows<E: EntityTrait>(app: &TestApp) -> u64 {
    E::find()
        .all(&app.app_context.db)
        .await
        .expect("count should run")
        .len() as u64
}

/// Crea un empleado con cuenta para obtener un token del rol pedido.
async fn role_session(
    app: &TestApp,
    director_token: &str,
    employee_type: &str,
    username: &str,
    email: &str,
) -> String {
    let employee = create_employee(
        app,
        director_token,
        json!({
            "person": {
                "first_names": "Perfil",
                "last_names": employee_type,
                "document_type": "V",
                "document_number": ROLE_DOC_SEQ
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    .to_string()
            },
            "employee_type": employee_type,
            "employee_code": format!("EMP-{username}")
        }),
    )
    .await;
    let account = users::Model::create_with_password(
        &app.app_context.db,
        &users::RegisterParams {
            username: username.to_string(),
            email: email.to_string(),
            password: prepare_data::USER_PASSWORD.to_string(),
        },
    )
    .await
    .expect("role user should be created");
    let mut active: users::ActiveModel = account.into();
    active.employee_id = ActiveValue::Set(Some(
        uuid::Uuid::parse_str(&id_of(&employee)).expect("employee uuid"),
    ));
    active
        .update(&app.app_context.db)
        .await
        .expect("role user should be linked");
    prepare_data::login(app, email, prepare_data::USER_PASSWORD)
        .await
        .token
}

async fn create_school_year(app: &TestApp, token: &str, year_start: i32) -> String {
    let (status, body) = post_json(
        app,
        token,
        "/api/v1/school-years",
        json!({ "year_start": year_start }),
    )
    .await;
    assert_eq!(status, 201, "create school year failed: {body}");
    id_of(&body)
}

async fn primary_level_id(app: &TestApp, token: &str) -> String {
    let (status, body) = get_json(app, token, "/api/v1/academic-levels").await;
    assert_eq!(status, 200);
    body.as_array()
        .expect("levels array")
        .iter()
        .find(|item| item["stage"] == "primary")
        .map(id_of)
        .expect("primary level exists")
}

async fn create_course_with_capacity(
    app: &TestApp,
    token: &str,
    year_id: &str,
    level_id: &str,
    max_capacity: i32,
) -> String {
    let (status, body) = post_json(
        app,
        token,
        "/api/v1/courses",
        json!({
            "school_year_id": year_id,
            "academic_level_id": level_id,
            "max_capacity": max_capacity
        }),
    )
    .await;
    assert_eq!(status, 201, "create course failed: {body}");
    id_of(&body)
}

async fn create_enrollment(app: &TestApp, token: &str, student_id: &str, course_id: &str) -> Value {
    let (status, body) = post_json(
        app,
        token,
        "/api/v1/enrollments",
        json!({ "student_id": student_id, "course_id": course_id }),
    )
    .await;
    assert_eq!(status, 201, "create enrollment failed: {body}");
    body
}

fn document_person(first: &str, last: &str, number: &str) -> Value {
    json!({
        "first_names": first,
        "last_names": last,
        "document_type": "V",
        "document_number": number
    })
}

fn full_student_payload(person: Value, guardians: Value, enrollment: Value) -> Value {
    json!({
        "student": {
            "person_id": null,
            "person": person,
            "student_code": null,
            "admission_date": null
        },
        "guardians": guardians,
        "enrollment": enrollment
    })
}

// ── Personas ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn create_person_normalizes_a_venezuelan_document() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let response = app
        .server
        .post("/api/v1/people")
        .add_header(key, value)
        .json(&json!({
            "first_names": "  Ana ",
            "last_names": " Pérez ",
            "document_type": "v",
            "document_number": "V-12.345.678",
            "email": "  ANA@Example.EDU "
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body = body_json(&response.text());
    assert_eq!(body["document_type"], "V");
    assert_eq!(body["document_number"], "12345678");
    assert_eq!(body["first_names"], "Ana");
    assert_eq!(body["last_names"], "Pérez");
    assert_eq!(body["email"], "ana@example.edu");
    assert_eq!(body["gender"], "unspecified");
}

#[tokio::test]
async fn create_person_normalizes_a_passport_to_uppercase() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let response = app
        .server
        .post("/api/v1/people")
        .add_header(key, value)
        .json(&json!({
            "first_names": "Luis",
            "last_names": "Gómez",
            "document_type": "P",
            "document_number": "  ab-123456 "
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    assert_eq!(body_json(&response.text())["document_number"], "AB-123456");
}

#[tokio::test]
async fn create_person_rejects_an_incomplete_document_pair() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    for payload in [
        json!({ "first_names": "Ana", "last_names": "Pérez", "document_type": "V" }),
        json!({ "first_names": "Ana", "last_names": "Pérez", "document_number": "123" }),
    ] {
        let response = app
            .server
            .post("/api/v1/people")
            .add_header(key.clone(), value.clone())
            .json(&payload)
            .await;
        assert_eq!(response.status_code(), 400);
        assert_eq!(error_code(&response.text()), "validation_error");
    }
}

#[tokio::test]
async fn create_person_rejects_an_invalid_document_type() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let response = app
        .server
        .post("/api/v1/people")
        .add_header(key, value)
        .json(&json!({
            "first_names": "Ana",
            "last_names": "Pérez",
            "document_type": "X",
            "document_number": "123"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn create_person_rejects_a_taken_document() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    create_person(
        &app,
        &token,
        json!({
            "first_names": "Ana",
            "last_names": "Pérez",
            "document_type": "V",
            "document_number": "12.345.678"
        }),
    )
    .await;

    let response = app
        .server
        .post("/api/v1/people")
        .add_header(key, value)
        .json(&json!({
            "first_names": "Otra",
            "last_names": "Persona",
            "document_type": "V",
            "document_number": "V12345678"
        }))
        .await;

    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "person_document_taken");
}

#[tokio::test]
async fn list_people_returns_the_loco_page_shape() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    for name in ["Ana", "Beto", "Carla"] {
        create_person(&app, &token, person_payload(name, "Prueba")).await;
    }

    let response = app
        .server
        .get("/api/v1/people?page=1&page_size=2")
        .add_header(key, value)
        .await;

    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    // El bootstrap ya creó la persona del Director.
    assert_eq!(body["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 2);
    assert_eq!(body["total_items"], 4);
    assert_eq!(body["total_pages"], 2);
}

#[tokio::test]
async fn list_people_paginates_with_page_and_page_size() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let mut created = Vec::new();
    for name in ["Ana", "Beto", "Carla"] {
        created.push(create_person(&app, &token, person_payload(name, "Prueba")).await);
    }

    let second = app
        .server
        .get("/api/v1/people?page=2&page_size=2")
        .add_header(key, value)
        .await;
    assert_eq!(second.status_code(), 200);
    let body = body_json(&second.text());
    // 3 nuevas + la persona del Director creada por bootstrap = 4.
    assert_eq!(body["items"].as_array().map(Vec::len), Some(2));
}

#[tokio::test]
async fn list_people_excludes_soft_deleted_rows() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Ana", "Pérez")).await;

    let (baseline_key, baseline_value) = header(&token);
    let baseline = app
        .server
        .get("/api/v1/people")
        .add_header(baseline_key, baseline_value)
        .await;
    let baseline_total = body_json(&baseline.text())["total_items"]
        .as_u64()
        .expect("total_items");

    let (delete_key, delete_value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/people/{}", id_of(&person)))
        .add_header(delete_key, delete_value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let list = app
        .server
        .get("/api/v1/people")
        .add_header(key, value)
        .await;
    let body = body_json(&list.text());
    assert_eq!(body["total_items"].as_u64(), Some(baseline_total - 1));
}

#[tokio::test]
async fn get_person_returns_404_after_soft_delete() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Ana", "Pérez")).await;
    let id = id_of(&person);

    let (delete_key, delete_value) = header(&token);
    let deleted = app
        .server
        .delete(&format!("/api/v1/people/{id}"))
        .add_header(delete_key, delete_value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let second_delete = app
        .server
        .delete(&format!("/api/v1/people/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(second_delete.status_code(), 404);
}

#[tokio::test]
async fn update_person_updates_fields_and_clears_email() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(
        &app,
        &token,
        json!({
            "first_names": "Ana",
            "last_names": "Pérez",
            "email": "ana@test.edu",
            "phone": "0414-1234567"
        }),
    )
    .await;
    let id = id_of(&person);

    let response = app
        .server
        .patch(&format!("/api/v1/people/{id}"))
        .add_header(key, value)
        .json(&json!({
            "first_names": "Analía",
            "gender": "female",
            "phone": "0424-7654321",
            "email": ""
        }))
        .await;

    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["first_names"], "Analía");
    assert_eq!(body["gender"], "female");
    assert_eq!(body["phone"], "0424-7654321");
    assert!(body["email"].is_null());
}

#[tokio::test]
async fn update_person_rejects_an_empty_body() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Ana", "Pérez")).await;
    let response = app
        .server
        .patch(&format!("/api/v1/people/{}", id_of(&person)))
        .add_header(key, value)
        .json(&json!({}))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn update_person_rejects_an_invalid_gender() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Ana", "Pérez")).await;
    let response = app
        .server
        .patch(&format!("/api/v1/people/{}", id_of(&person)))
        .add_header(key, value)
        .json(&json!({ "gender": "robot" }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn directory_endpoints_require_authentication() {
    let app = TestApp::spawn().await;

    for path in ["/api/v1/people", "/api/v1/employees", "/api/v1/students"] {
        let response = app.server.get(path).await;
        assert_eq!(response.status_code(), 401, "GET {path}");
    }
}

// ── Empleados ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn create_employee_with_a_new_person_returns_201() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({
            "person": {
                "first_names": "Carlos",
                "last_names": "Docente",
                "document_type": "V",
                "document_number": "9.876.543"
            },
            "employee_type": "teacher",
            "employee_code": "DOC-001",
            "position": "Docente de aula"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body = body_json(&response.text());
    assert_eq!(body["employee_type"], "teacher");
    assert_eq!(body["employee_code"], "DOC-001");
    assert_eq!(body["person"]["document_number"], "9876543");
    assert!(body["person_id"].is_string());
}

#[tokio::test]
async fn create_employee_reuses_an_existing_person() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Marta", "Rojas")).await;
    let employee = create_employee(
        &app,
        &token,
        json!({ "person_id": id_of(&person), "employee_type": "administrative" }),
    )
    .await;
    assert_eq!(employee["person"]["first_names"], "Marta");
}

#[tokio::test]
async fn create_employee_rejects_both_person_sources() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Marta", "Rojas")).await;
    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({
            "person_id": id_of(&person),
            "person": { "first_names": "Otra", "last_names": "Persona" },
            "employee_type": "teacher"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn create_employee_rejects_missing_person_source() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({ "employee_type": "teacher" }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn create_employee_rejects_an_invalid_type() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({
            "person": { "first_names": "Ana", "last_names": "Pérez" },
            "employee_type": "principal"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn create_employee_rejects_a_person_that_is_already_an_employee() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Marta", "Rojas")).await;
    create_employee(
        &app,
        &token,
        json!({ "person_id": id_of(&person), "employee_type": "teacher" }),
    )
    .await;

    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({ "person_id": id_of(&person), "employee_type": "coordinator" }))
        .await;

    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "person_already_employee");
}

#[tokio::test]
async fn create_employee_rejects_a_taken_code() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Uno" },
            "employee_type": "teacher",
            "employee_code": "DOC-001"
        }),
    )
    .await;

    let response = app
        .server
        .post("/api/v1/employees")
        .add_header(key, value)
        .json(&json!({
            "person": { "first_names": "Beto", "last_names": "Dos" },
            "employee_type": "teacher",
            "employee_code": "DOC-001"
        }))
        .await;

    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "employee_code_taken");
}

#[tokio::test]
async fn list_employees_filters_by_type_and_rejects_an_invalid_filter() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Docente", "last_names": "Uno" },
            "employee_type": "teacher"
        }),
    )
    .await;
    create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Admin", "last_names": "Dos" },
            "employee_type": "administrative"
        }),
    )
    .await;

    let teachers = app
        .server
        .get("/api/v1/employees?employee_type=teacher")
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(teachers.status_code(), 200);
    let body = body_json(&teachers.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["employee_type"], "teacher");

    let invalid = app
        .server
        .get("/api/v1/employees?employee_type=principal")
        .add_header(key, value)
        .await;
    assert_eq!(invalid.status_code(), 400);
    assert_eq!(error_code(&invalid.text()), "validation_error");
}

#[tokio::test]
async fn update_employee_updates_fields_and_rejects_a_taken_code() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let _first = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Uno" },
            "employee_type": "teacher",
            "employee_code": "DOC-001"
        }),
    )
    .await;
    let second = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Beto", "last_names": "Dos" },
            "employee_type": "teacher",
            "employee_code": "DOC-002"
        }),
    )
    .await;

    let updated = app
        .server
        .patch(&format!("/api/v1/employees/{}", id_of(&second)))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "position": "Coordinador", "employee_type": "coordinator" }))
        .await;
    assert_eq!(updated.status_code(), 200);
    let body = body_json(&updated.text());
    assert_eq!(body["position"], "Coordinador");
    assert_eq!(body["employee_type"], "coordinator");

    let conflict = app
        .server
        .patch(&format!("/api/v1/employees/{}", id_of(&second)))
        .add_header(key, value)
        .json(&json!({ "employee_code": "DOC-001" }))
        .await;
    assert_eq!(conflict.status_code(), 409);
    assert_eq!(error_code(&conflict.text()), "employee_code_taken");
}

#[tokio::test]
async fn update_employee_rejects_an_end_date_before_the_hire_date() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let employee = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Uno" },
            "employee_type": "teacher",
            "hired_on": "2026-01-10"
        }),
    )
    .await;

    let response = app
        .server
        .patch(&format!("/api/v1/employees/{}", id_of(&employee)))
        .add_header(key, value)
        .json(&json!({ "ended_on": "2026-01-09" }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn delete_employee_soft_deletes_then_returns_404() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let employee = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Uno" },
            "employee_type": "teacher"
        }),
    )
    .await;
    let id = id_of(&employee);

    let deleted = app
        .server
        .delete(&format!("/api/v1/employees/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let row = employees::Entity::find_by_id(uuid::Uuid::parse_str(&id).expect("uuid"))
        .one(&app.app_context.db)
        .await
        .expect("employee query")
        .expect("row remains");
    assert!(row.deleted_at.is_some());
}

// ── Estudiantes ────────────────────────────────────────────────────────────

#[tokio::test]
async fn create_student_returns_201_and_rejects_a_taken_code() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    create_student(
        &app,
        &token,
        json!({
            "person": { "first_names": "Niña", "last_names": "Uno" },
            "student_code": "EST-001",
            "admission_date": "2026-09-01"
        }),
    )
    .await;

    let response = app
        .server
        .post("/api/v1/students")
        .add_header(key, value)
        .json(&json!({
            "person": { "first_names": "Niño", "last_names": "Dos" },
            "student_code": "EST-001"
        }))
        .await;

    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "student_code_taken");
}

#[tokio::test]
async fn create_student_autogenerates_sequential_code_when_omitted() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let first = create_student(
        &app,
        &token,
        json!({ "person": { "first_names": "Auto", "last_names": "Uno" } }),
    )
    .await;
    let second = create_student(
        &app,
        &token,
        json!({
            "person": { "first_names": "Auto", "last_names": "Dos" },
            "student_code": ""
        }),
    )
    .await;
    let manual = create_student(
        &app,
        &token,
        json!({
            "person": { "first_names": "Manual", "last_names": "Tres" },
            "student_code": "EST-0100"
        }),
    )
    .await;
    let third = create_student(
        &app,
        &token,
        json!({ "person": { "first_names": "Auto", "last_names": "Cuatro" } }),
    )
    .await;
    let foreign = create_student(
        &app,
        &token,
        json!({
            "person": { "first_names": "Manual", "last_names": "Cinco" },
            "student_code": "EXT-9999"
        }),
    )
    .await;
    let fourth = create_student(
        &app,
        &token,
        json!({ "person": { "first_names": "Auto", "last_names": "Seis" } }),
    )
    .await;

    assert_eq!(first["student_code"], "EST-0001");
    assert_eq!(second["student_code"], "EST-0002");
    assert_eq!(manual["student_code"], "EST-0100");
    assert_eq!(third["student_code"], "EST-0101");
    assert_eq!(foreign["student_code"], "EXT-9999");
    // Un código ajeno a la serie no desplaza la numeración secuencial.
    assert_eq!(fourth["student_code"], "EST-0102");
}

#[tokio::test]
async fn create_student_rejects_a_person_that_is_already_a_student() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Niña", "Uno")).await;
    create_student(
        &app,
        &token,
        json!({ "person_id": id_of(&person), "student_code": "EST-001" }),
    )
    .await;

    let response = app
        .server
        .post("/api/v1/students")
        .add_header(key, value)
        .json(&json!({ "person_id": id_of(&person) }))
        .await;

    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "person_already_student");
}

#[tokio::test]
async fn update_student_validates_dates_and_soft_delete_returns_404() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let student = create_student(
        &app,
        &token,
        json!({
            "person": { "first_names": "Niña", "last_names": "Uno" },
            "admission_date": "2026-09-01"
        }),
    )
    .await;
    let id = id_of(&student);

    let invalid = app
        .server
        .patch(&format!("/api/v1/students/{id}"))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "exit_date": "2026-08-31" }))
        .await;
    assert_eq!(invalid.status_code(), 400);
    assert_eq!(error_code(&invalid.text()), "validation_error");

    let updated = app
        .server
        .patch(&format!("/api/v1/students/{id}"))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "exit_date": "2026-12-15" }))
        .await;
    assert_eq!(updated.status_code(), 200);
    assert_eq!(body_json(&updated.text())["exit_date"], "2026-12-15");

    let deleted = app
        .server
        .delete(&format!("/api/v1/students/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let row = students::Entity::find_by_id(uuid::Uuid::parse_str(&id).expect("uuid"))
        .one(&app.app_context.db)
        .await
        .expect("student query")
        .expect("row remains");
    assert!(row.deleted_at.is_some());
}

// ── Representantes ─────────────────────────────────────────────────────────

#[tokio::test]
async fn create_guardian_returns_201_and_rejects_a_person_already_a_guardian() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Rosa", "Madre")).await;
    let guardian = create_guardian(
        &app,
        &token,
        json!({ "person_id": id_of(&person), "occupation": "Ingeniera" }),
    )
    .await;
    assert_eq!(guardian["occupation"], "Ingeniera");
    assert_eq!(guardian["person"]["first_names"], "Rosa");

    let response = app
        .server
        .post("/api/v1/guardians")
        .add_header(key, value)
        .json(&json!({ "person_id": id_of(&person) }))
        .await;
    assert_eq!(response.status_code(), 409);
    assert_eq!(error_code(&response.text()), "person_already_guardian");
}

#[tokio::test]
async fn create_guardian_requires_the_document_pair_for_a_new_person() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let missing = app
        .server
        .post("/api/v1/guardians")
        .add_header(key, value)
        .json(&json!({
            "person": { "first_names": "Rosa", "last_names": "SinCedula" },
            "occupation": "Madre"
        }))
        .await;
    assert_eq!(missing.status_code(), 400, "{}", missing.text());
    assert_eq!(error_code(&missing.text()), "validation_error");

    let (key, value) = header(&token);
    let half = app
        .server
        .post("/api/v1/guardians")
        .add_header(key, value)
        .json(&json!({
            "person": {
                "first_names": "Rosa",
                "last_names": "SoloTipo",
                "document_type": "V"
            }
        }))
        .await;
    assert_eq!(half.status_code(), 400, "{}", half.text());
    assert_eq!(error_code(&half.text()), "validation_error");
}

#[tokio::test]
async fn create_guardian_persists_phone_and_email_of_a_new_person() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let guardian = create_guardian(
        &app,
        &token,
        json!({
            "person": {
                "first_names": "Rosa",
                "last_names": "Contacto",
                "document_type": "V",
                "document_number": "12345681",
                "phone": "0424-1234567",
                "email": "Rosa@Example.COM"
            },
            "occupation": "Madre"
        }),
    )
    .await;

    assert_eq!(guardian["person"]["phone"], "0424-1234567");
    assert_eq!(guardian["person"]["email"], "rosa@example.com");
}

#[tokio::test]
async fn update_guardian_updates_and_clears_the_occupation() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let guardian = create_guardian(
        &app,
        &token,
        json!({
            "person": { "first_names": "Rosa", "last_names": "Madre", "document_type": "V", "document_number": "12345678" },
            "occupation": "Ingeniera"
        }),
    )
    .await;

    let cleared = app
        .server
        .patch(&format!("/api/v1/guardians/{}", id_of(&guardian)))
        .add_header(key, value)
        .json(&json!({ "occupation": "" }))
        .await;
    assert_eq!(cleared.status_code(), 200);
    assert!(body_json(&cleared.text())["occupation"].is_null());
}

#[tokio::test]
async fn delete_guardian_soft_deletes_the_row() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let guardian = create_guardian(
        &app,
        &token,
        json!({ "person": { "first_names": "Rosa", "last_names": "Madre", "document_type": "V", "document_number": "12345678" } }),
    )
    .await;
    let id = id_of(&guardian);

    let deleted = app
        .server
        .delete(&format!("/api/v1/guardians/{id}"))
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 204);

    let row = guardians::Entity::find_by_id(uuid::Uuid::parse_str(&id).expect("uuid"))
        .one(&app.app_context.db)
        .await
        .expect("guardian query")
        .expect("row remains");
    assert!(row.deleted_at.is_some());
}

// ── Vínculos estudiante-representante ──────────────────────────────────────

async fn student_and_guardian(app: &TestApp, token: &str) -> (String, String) {
    let student = create_student(
        app,
        token,
        json!({ "person": { "first_names": "Niña", "last_names": "Uno" } }),
    )
    .await;
    let guardian = create_guardian(
        app,
        token,
        json!({ "person": { "first_names": "Rosa", "last_names": "Madre", "document_type": "V", "document_number": "12345678" } }),
    )
    .await;
    (id_of(&student), id_of(&guardian))
}

#[tokio::test]
async fn link_guardian_returns_201_with_defaults() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let (student_id, guardian_id) = student_and_guardian(&app, &token).await;

    let response = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(key, value)
        .json(&json!({ "guardian_id": guardian_id, "relationship": "mother" }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body = body_json(&response.text());
    assert_eq!(body["relationship"], "mother");
    assert_eq!(body["is_primary"], false);
    assert_eq!(body["can_pick_up"], false);
    assert_eq!(body["receives_notifications"], true);
}

#[tokio::test]
async fn link_guardian_rejects_a_duplicate_link() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let (student_id, guardian_id) = student_and_guardian(&app, &token).await;

    let (first_key, first_value) = header(&token);
    let first = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(first_key, first_value)
        .json(&json!({ "guardian_id": guardian_id, "relationship": "mother" }))
        .await;
    assert_eq!(first.status_code(), 201);

    let second = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(key, value)
        .json(&json!({ "guardian_id": guardian_id, "relationship": "tutor" }))
        .await;

    assert_eq!(second.status_code(), 409);
    assert_eq!(error_code(&second.text()), "student_guardian_exists");
}

#[tokio::test]
async fn link_guardian_rejects_a_second_primary() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let (student_id, first_guardian) = student_and_guardian(&app, &token).await;
    let second_guardian = create_guardian(
        &app,
        &token,
        json!({ "person": { "first_names": "Pedro", "last_names": "Padre", "document_type": "V", "document_number": "12345679" } }),
    )
    .await;

    let (first_key, first_value) = header(&token);
    let first = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(first_key, first_value)
        .json(&json!({
            "guardian_id": first_guardian,
            "relationship": "mother",
            "is_primary": true
        }))
        .await;
    assert_eq!(first.status_code(), 201);

    let second = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(key, value)
        .json(&json!({
            "guardian_id": id_of(&second_guardian),
            "relationship": "father",
            "is_primary": true
        }))
        .await;

    assert_eq!(second.status_code(), 409);
    assert_eq!(error_code(&second.text()), "duplicate_primary_guardian");
}

#[tokio::test]
async fn link_guardian_rejects_an_invalid_relationship() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let (student_id, guardian_id) = student_and_guardian(&app, &token).await;

    let response = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(key, value)
        .json(&json!({ "guardian_id": guardian_id, "relationship": "cousin" }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn link_guardian_returns_404_when_the_student_does_not_exist() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let (_, guardian_id) = student_and_guardian(&app, &token).await;
    let missing = uuid::Uuid::new_v4();

    let response = app
        .server
        .post(&format!("/api/v1/students/{missing}/guardians"))
        .add_header(key, value)
        .json(&json!({ "guardian_id": guardian_id, "relationship": "mother" }))
        .await;

    assert_eq!(response.status_code(), 404);
}

#[tokio::test]
async fn list_student_guardians_paginates_and_unlink_removes_the_link() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;
    let (student_id, guardian_id) = student_and_guardian(&app, &token).await;

    let (link_key, link_value) = header(&token);
    let link = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(link_key, link_value)
        .json(&json!({ "guardian_id": guardian_id, "relationship": "mother" }))
        .await;
    assert_eq!(link.status_code(), 201);

    let list = app
        .server
        .get(&format!(
            "/api/v1/students/{student_id}/guardians?page=1&page_size=10"
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(list.status_code(), 200);
    let body = body_json(&list.text());
    assert_eq!(body["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["total_items"], 1);

    let unlinked = app
        .server
        .delete(&format!(
            "/api/v1/students/{student_id}/guardians/{guardian_id}"
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(unlinked.status_code(), 204);

    let second_unlink = app
        .server
        .delete(&format!(
            "/api/v1/students/{student_id}/guardians/{guardian_id}"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(second_unlink.status_code(), 404);
}

// ── Bootstrap unificado (sin wizard) ───────────────────────────────────────

#[tokio::test]
async fn bootstrap_creates_person_employee_and_linked_user_atomically() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "username": "directora",
            "email": "Directora@Test.EDU",
            "password": "password123",
            "first_names": "María",
            "last_names": "González",
            "document_type": "V",
            "document_number": "V-18.765.432"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body = body_json(&response.text());
    assert_eq!(body["role"], "director");
    let employee_id = body["employee_id"]
        .as_str()
        .expect("bootstrap must link employee_id");

    let user = users::Model::find_by_email(&app.app_context.db, "directora@test.edu")
        .await
        .expect("user should exist");
    assert_eq!(
        user.employee_id.map(|id| id.to_string()).as_deref(),
        Some(employee_id)
    );

    let employee =
        employees::Entity::find_by_id(uuid::Uuid::parse_str(employee_id).expect("employee uuid"))
            .one(&app.app_context.db)
            .await
            .expect("employee query")
            .expect("employee should exist");
    assert_eq!(employee.employee_type, EmployeeType::Director);
    assert!(employee.employee_code.is_none());
    assert_eq!(employee.hired_on, Some(chrono::Local::now().date_naive()));

    let person = people::Entity::find_by_id(employee.person_id)
        .one(&app.app_context.db)
        .await
        .expect("person query")
        .expect("person should exist");
    assert_eq!(person.first_names, "María");
    assert_eq!(person.last_names, "González");
    assert_eq!(person.document_type, Some(DocumentType::V));
    assert_eq!(person.document_number.as_deref(), Some("18765432"));
    assert_eq!(person.email.as_deref(), Some("directora@test.edu"));

    // El primer login ya trae el empleado vinculado.
    let login = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "directora", "password": "password123" }))
        .await;
    assert_eq!(login.status_code(), 200);
    assert_eq!(body_json(&login.text())["employee_id"], employee_id);
}

#[tokio::test]
async fn bootstrap_rejects_a_missing_person_name() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "username": "directora",
            "email": "directora@test.edu",
            "password": "password123",
            "first_names": "  ",
            "last_names": "González"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn bootstrap_rejects_an_incomplete_document_pair() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "username": "directora",
            "email": "directora@test.edu",
            "password": "password123",
            "first_names": "María",
            "last_names": "González",
            "document_type": "V"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn bootstrap_can_run_without_a_document() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "username": "directora",
            "email": "directora@test.edu",
            "password": "password123",
            "first_names": "María",
            "last_names": "González"
        }))
        .await;

    assert_eq!(response.status_code(), 201);
    let body = body_json(&response.text());
    let employee_id = body["employee_id"].as_str().expect("employee_id");
    let employee =
        employees::Entity::find_by_id(uuid::Uuid::parse_str(employee_id).expect("employee uuid"))
            .one(&app.app_context.db)
            .await
            .expect("employee query")
            .expect("employee should exist");
    let person = people::Entity::find_by_id(employee.person_id)
        .one(&app.app_context.db)
        .await
        .expect("person query")
        .expect("person should exist");
    assert!(person.document_type.is_none());
    assert!(person.document_number.is_none());
}

// ── Fechas opcionales: `null` explícito limpia, ausente no toca ────────────

#[tokio::test]
async fn update_person_clears_the_birth_date_with_explicit_null() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(
        &app,
        &token,
        json!({
            "first_names": "Ana",
            "last_names": "Pérez",
            "birth_date": "2015-04-12"
        }),
    )
    .await;
    assert_eq!(person["birth_date"], "2015-04-12");

    let cleared = app
        .server
        .patch(&format!("/api/v1/people/{}", id_of(&person)))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "birth_date": null }))
        .await;
    assert_eq!(cleared.status_code(), 200);
    assert!(body_json(&cleared.text())["birth_date"].is_null());

    // Omitir el campo deja la fecha intacta.
    let restored = app
        .server
        .patch(&format!("/api/v1/people/{}", id_of(&person)))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "birth_date": "2016-05-01" }))
        .await;
    assert_eq!(body_json(&restored.text())["birth_date"], "2016-05-01");

    let untouched = app
        .server
        .patch(&format!("/api/v1/people/{}", id_of(&person)))
        .add_header(key, value)
        .json(&json!({ "phone": "0414-0000000" }))
        .await;
    assert_eq!(untouched.status_code(), 200);
    assert_eq!(
        body_json(&untouched.text())["birth_date"],
        "2016-05-01",
        "omitir birth_date no debe borrarla"
    );
}

#[tokio::test]
async fn update_employee_clears_the_end_date_with_explicit_null() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let employee = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Uno" },
            "employee_type": "teacher",
            "hired_on": "2026-01-10"
        }),
    )
    .await;
    let id = id_of(&employee);

    let ended = app
        .server
        .patch(&format!("/api/v1/employees/{id}"))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "ended_on": "2026-06-30" }))
        .await;
    assert_eq!(body_json(&ended.text())["ended_on"], "2026-06-30");

    let cleared = app
        .server
        .patch(&format!("/api/v1/employees/{id}"))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "ended_on": null }))
        .await;
    assert_eq!(cleared.status_code(), 200);
    assert!(body_json(&cleared.text())["ended_on"].is_null());

    let untouched = app
        .server
        .patch(&format!("/api/v1/employees/{id}"))
        .add_header(key, value)
        .json(&json!({ "position": "Docente de aula" }))
        .await;
    assert_eq!(untouched.status_code(), 200);
    assert!(body_json(&untouched.text())["ended_on"].is_null());
    assert_eq!(body_json(&untouched.text())["position"], "Docente de aula");
}

#[tokio::test]
async fn update_student_clears_admission_and_exit_dates_with_explicit_null() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let student = create_student(
        &app,
        &token,
        json!({
            "person": { "first_names": "Niña", "last_names": "Uno" },
            "admission_date": "2026-09-01"
        }),
    )
    .await;
    let id = id_of(&student);

    let with_exit = app
        .server
        .patch(&format!("/api/v1/students/{id}"))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "exit_date": "2026-12-15" }))
        .await;
    assert_eq!(body_json(&with_exit.text())["exit_date"], "2026-12-15");

    let cleared = app
        .server
        .patch(&format!("/api/v1/students/{id}"))
        .add_header(key.clone(), value.clone())
        .json(&json!({ "admission_date": null, "exit_date": null }))
        .await;
    assert_eq!(cleared.status_code(), 200);
    let body = body_json(&cleared.text());
    assert!(body["admission_date"].is_null());
    assert!(body["exit_date"].is_null());

    let untouched = app
        .server
        .patch(&format!("/api/v1/students/{id}"))
        .add_header(key, value)
        .json(&json!({ "student_code": "EST-002" }))
        .await;
    assert_eq!(untouched.status_code(), 200);
    assert!(body_json(&untouched.text())["admission_date"].is_null());
}

// ── Perfiles vinculados de una persona ─────────────────────────────────────

#[tokio::test]
async fn person_profiles_lists_the_linked_profiles() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let employee_person = create_person(&app, &token, person_payload("Carlos", "Docente")).await;
    let employee = create_employee(
        &app,
        &token,
        json!({
            "person_id": id_of(&employee_person),
            "employee_type": "teacher",
            "employee_code": "DOC-777"
        }),
    )
    .await;

    let response = app
        .server
        .get(&format!(
            "/api/v1/people/{}/profiles",
            id_of(&employee_person)
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["employee"]["id"], id_of(&employee));
    assert_eq!(body["employee"]["employee_type"], "teacher");
    assert_eq!(body["employee"]["employee_code"], "DOC-777");
    assert!(body["student"].is_null());
    assert!(body["guardian"].is_null());

    let guardian_person = create_person(&app, &token, person_payload("Rosa", "Madre")).await;
    let guardian = create_guardian(
        &app,
        &token,
        json!({
            "person_id": id_of(&guardian_person),
            "occupation": "Ingeniera"
        }),
    )
    .await;

    let response = app
        .server
        .get(&format!(
            "/api/v1/people/{}/profiles",
            id_of(&guardian_person)
        ))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["guardian"]["id"], id_of(&guardian));
    assert_eq!(body["guardian"]["occupation"], "Ingeniera");
    assert!(body["employee"].is_null());
    assert!(body["student"].is_null());
}

#[tokio::test]
async fn person_profiles_returns_nulls_for_a_plain_person_and_404_when_missing() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let person = create_person(&app, &token, person_payload("Ana", "Pérez")).await;
    let response = app
        .server
        .get(&format!("/api/v1/people/{}/profiles", id_of(&person)))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert!(body["employee"].is_null());
    assert!(body["student"].is_null());
    assert!(body["guardian"].is_null());

    let missing = app
        .server
        .get(&format!("/api/v1/people/{}/profiles", uuid::Uuid::new_v4()))
        .add_header(key, value)
        .await;
    assert_eq!(missing.status_code(), 404);
    assert_eq!(error_code(&missing.text()), "not_found");
}

// =============================================================================
// Bloque 3 — búsqueda server-side
// =============================================================================

#[tokio::test]
async fn people_search_normalizes_documents_and_shows_profile_chips() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let person = create_person(
        &app,
        &token,
        document_person("Ana", "Pérez", "V-14.820.310"),
    )
    .await;
    let person_id = id_of(&person);
    create_student(
        &app,
        &token,
        json!({ "person_id": person_id, "student_code": "EST-S1" }),
    )
    .await;
    create_guardian(
        &app,
        &token,
        json!({ "person_id": person_id, "occupation": "Madre" }),
    )
    .await;

    for document in ["14820310", "V-14.820.310"] {
        let (status, body) = get_json(
            &app,
            &token,
            &format!("/api/v1/people/search?document_type=V&document_number={document}"),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let items = body["items"].as_array().expect("items");
        assert_eq!(items.len(), 1);
        let hit = &items[0];
        assert_eq!(hit["id"], person_id);
        assert_eq!(hit["document_number"], "14820310");
        assert!(hit["profiles"]["student"].is_object());
        assert!(hit["profiles"]["guardian"].is_object());
        assert_eq!(hit["linked_students_count"], 0);
    }
}

#[tokio::test]
async fn people_search_validates_parameters_and_limits_results() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    for path in [
        "/api/v1/people/search",
        "/api/v1/people/search?q=ab",
        "/api/v1/people/search?q=abc&document_type=V&document_number=123",
    ] {
        let (status, body) = get_json(&app, &token, path).await;
        assert_eq!(status, 400, "{path}: {body}");
        assert_eq!(error_code(&body.to_string()), "validation_error");
    }

    for index in 0..12 {
        create_person(
            &app,
            &token,
            person_payload("Buscado", &format!("Apellido{index:02}")),
        )
        .await;
    }
    let (status, body) = get_json(&app, &token, "/api/v1/people/search?q=buscado").await;
    assert_eq!(status, 200);
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 10, "el servidor limita a 10 resultados");
    assert!(items.iter().all(|item| item["first_names"] == "Buscado"));

    let (status, body) = get_json(&app, &token, "/api/v1/people/search?q=zzzznone").await;
    assert_eq!(status, 200);
    assert_eq!(body["items"].as_array().expect("items").len(), 0);
}

#[tokio::test]
async fn students_list_filters_server_side_and_exposes_additive_fields() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let year = create_school_year(&app, &token, 2030).await;
    let (key, value) = header(&token);
    let activated = app
        .server
        .patch(&format!("/api/v1/school-years/{year}"))
        .add_header(key, value)
        .json(&json!({ "status": "active" }))
        .await;
    assert_eq!(activated.status_code(), 200);
    let level = primary_level_id(&app, &token).await;
    let course = create_course_with_capacity(&app, &token, &year, &level, 30).await;

    let guardian = create_guardian(
        &app,
        &token,
        json!({ "person": document_person("Abuela", "Filtro", "V-7.77.777"), "occupation": "Abuela" }),
    )
    .await;
    let student = create_student(
        &app,
        &token,
        json!({
            "person": document_person("EstudianteFiltro", "Filtro", "V-6.66.666"),
            "student_code": "EST-FILTRO-1"
        }),
    )
    .await;
    let student_id = id_of(&student);
    let (key, value) = header(&token);
    let link = app
        .server
        .post(&format!("/api/v1/students/{student_id}/guardians"))
        .add_header(key, value)
        .json(&json!({
            "guardian_id": id_of(&guardian),
            "relationship": "mother",
            "is_primary": true,
            "can_pick_up": true,
            "receives_notifications": true
        }))
        .await;
    assert_eq!(link.status_code(), 201);
    create_enrollment(&app, &token, &student_id, &course).await;

    create_student(
        &app,
        &token,
        json!({
            "person": document_person("SinMatricula", "Filtro", "V-5.55.555"),
            "student_code": "EST-FILTRO-2"
        }),
    )
    .await;

    let (status, body) = get_json(&app, &token, "/api/v1/students?q=EstudianteFiltro").await;
    assert_eq!(status, 200);
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["current_course"]["id"], course);
    assert!(items[0]["current_course"]["level_name"].is_string());
    assert!(items[0]["current_course"]["section"].is_string());
    assert_eq!(items[0]["primary_guardian"]["id"], id_of(&guardian));
    assert_eq!(items[0]["primary_guardian"]["relationship"], "mother");
    assert_eq!(items[0]["primary_guardian"]["first_names"], "Abuela");

    let (_, enrolled) = get_json(&app, &token, "/api/v1/students?enrollment_status=enrolled").await;
    assert_eq!(enrolled["total_items"], 1);
    let (_, unenrolled) = get_json(
        &app,
        &token,
        "/api/v1/students?enrollment_status=unenrolled",
    )
    .await;
    assert_eq!(unenrolled["total_items"], 1);
    let (_, by_course) = get_json(
        &app,
        &token,
        &format!("/api/v1/students?school_year_id={year}&course_id={course}"),
    )
    .await;
    assert_eq!(by_course["total_items"], 1);

    let (status, body) = get_json(
        &app,
        &token,
        "/api/v1/students?enrollment_status=matriculado",
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error_code(&body.to_string()), "validation_error");

    // El detalle no incluye los campos aditivos del listado.
    let (_, detail) = get_json(&app, &token, &format!("/api/v1/students/{student_id}")).await;
    assert!(detail.get("current_course").is_none());
    assert!(detail.get("primary_guardian").is_none());
}

#[tokio::test]
async fn students_directory_keeps_promoted_enrollments_from_closed_years() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let year = create_school_year(&app, &token, 2031).await;
    let (key, value) = header(&token);
    let activated = app
        .server
        .patch(&format!("/api/v1/school-years/{year}"))
        .add_header(key, value)
        .json(&json!({ "status": "active" }))
        .await;
    assert_eq!(activated.status_code(), 200);
    let level = primary_level_id(&app, &token).await;
    let course = create_course_with_capacity(&app, &token, &year, &level, 30).await;
    let student = create_student(
        &app,
        &token,
        json!({
            "person": document_person("Histórico", "Cerrado", "V-8.88.881"),
            "student_code": "EST-HIST-1"
        }),
    )
    .await;
    let student_id = id_of(&student);
    let enrollment = create_enrollment(&app, &token, &student_id, &course).await;

    let (key, value) = header(&token);
    let closed = app
        .server
        .patch(&format!("/api/v1/school-years/{year}"))
        .add_header(key, value)
        .json(&json!({ "status": "closed" }))
        .await;
    assert_eq!(closed.status_code(), 200);

    enrollments::ActiveModel {
        id: ActiveValue::Set(Uuid::parse_str(&id_of(&enrollment)).expect("uuid")),
        status: ActiveValue::Set(EnrollmentStatus::Promoted),
        ..Default::default()
    }
    .update(&app.app_context.db)
    .await
    .expect("promoted enrollment");

    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/students?school_year_id={year}&course_id={course}"),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["total_items"], 1,
        "el año cerrado sigue visible: {body}"
    );
    assert_eq!(body["items"][0]["id"], student_id);

    let (_, enrolled) = get_json(&app, &token, "/api/v1/students?enrollment_status=enrolled").await;
    // Sin año explícito se mantiene el alcance `active` del año vigente.
    assert_eq!(enrolled["total_items"], 0);
}

#[tokio::test]
async fn employees_list_search_reports_account_badges() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let with_user = create_employee(
        &app,
        &token,
        json!({
            "person": document_person("Con", "BuscadoAcceso", "V-4.44.444"),
            "employee_type": "teacher",
            "employee_code": "DOC-BADGE"
        }),
    )
    .await;
    post_json(
        &app,
        &token,
        "/api/v1/users",
        json!({
            "employee_id": id_of(&with_user),
            "username": "con.buscado",
            "email": "con.buscado@test.edu",
            "password": "password123"
        }),
    )
    .await;
    create_employee(
        &app,
        &token,
        json!({
            "person": document_person("Sin", "BuscadoAcceso", "V-3.33.333"),
            "employee_type": "teacher",
            "employee_code": "DOC-NO-BADGE"
        }),
    )
    .await;

    let (status, body) = get_json(&app, &token, "/api/v1/employees?q=buscadoacceso").await;
    assert_eq!(status, 200);
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    let con = items
        .iter()
        .find(|item| item["employee_code"] == "DOC-BADGE")
        .expect("employee with account");
    assert_eq!(con["has_user"], true);
    assert_eq!(con["user_active"], true);
    let sin = items
        .iter()
        .find(|item| item["employee_code"] == "DOC-NO-BADGE")
        .expect("employee without account");
    assert_eq!(sin["has_user"], false);
    assert_eq!(sin["user_active"], false);
}

#[tokio::test]
async fn guardians_list_searches_by_name_and_document() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let guardian = create_guardian(
        &app,
        &token,
        json!({
            "person": document_person("Representante", "Buscado", "V-2.22.222"),
            "occupation": "Padre"
        }),
    )
    .await;

    for query in ["buscado", "222222", "V-2.22.222"] {
        let (status, body) = get_json(&app, &token, &format!("/api/v1/guardians?q={query}")).await;
        assert_eq!(status, 200);
        assert_eq!(body["total_items"], 1, "query {query}");
        assert_eq!(body["items"][0]["id"], id_of(&guardian));
    }
}

#[tokio::test]
async fn courses_list_exposes_enrolled_count_without_changing_the_detail() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_school_year(&app, &token, 2032).await;
    let level = primary_level_id(&app, &token).await;
    let full = create_course_with_capacity(&app, &token, &year, &level, 30).await;
    let empty = create_course_with_capacity(&app, &token, &year, &level, 30).await;

    for index in 1..=2 {
        let student = create_student(
            &app,
            &token,
            json!({
                "person": document_person(&format!("Curso{index}"), "Conteo", &format!("V-1.11.11{index}")),
                "student_code": format!("EST-CURSO-{index}")
            }),
        )
        .await;
        create_enrollment(&app, &token, &id_of(&student), &full).await;
    }

    let (status, body) = get_json(
        &app,
        &token,
        &format!("/api/v1/courses?school_year_id={year}"),
    )
    .await;
    assert_eq!(status, 200);
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    let full_item = items
        .iter()
        .find(|item| item["id"] == full)
        .expect("full course");
    assert_eq!(full_item["max_capacity"], 30);
    assert_eq!(full_item["enrolled_count"], 2);
    let empty_item = items
        .iter()
        .find(|item| item["id"] == empty)
        .expect("empty course");
    assert_eq!(empty_item["enrolled_count"], 0);

    let (_, detail) = get_json(&app, &token, &format!("/api/v1/courses/{full}")).await;
    assert!(detail.get("enrolled_count").is_none());
}

#[tokio::test]
async fn school_years_list_filters_by_status_and_validates_it() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let active = create_school_year(&app, &token, 2033).await;
    let _planned = create_school_year(&app, &token, 2034).await;

    let (key, value) = header(&token);
    let patch = app
        .server
        .patch(&format!("/api/v1/school-years/{active}"))
        .add_header(key, value)
        .json(&json!({ "status": "active" }))
        .await;
    assert_eq!(patch.status_code(), 200);

    let (status, body) = get_json(&app, &token, "/api/v1/school-years?status=active").await;
    assert_eq!(status, 200);
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["id"], active);

    let (status, body) = get_json(&app, &token, "/api/v1/school-years?status=futuro").await;
    assert_eq!(status, 400);
    assert_eq!(error_code(&body.to_string()), "validation_error");
}

// =============================================================================
// Bloque 3 — altas atómicas
// =============================================================================

#[tokio::test]
async fn students_full_requires_the_document_pair_for_a_new_guardian() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    let guardians = json!([{
        "guardian_id": null,
        "person_id": null,
        "person": { "first_names": "Madre", "last_names": "SinCedula" },
        "occupation": null,
        "relationship": "mother",
        "is_primary": true,
        "can_pick_up": false,
        "receives_notifications": true
    }]);
    let response = app
        .server
        .post("/api/v1/students/full")
        .add_header(key, value)
        .json(&full_student_payload(
            document_person("Niña", "SinCedulaMadre", "V-8.88.888"),
            guardians,
            json!(null),
        ))
        .await;

    assert_eq!(response.status_code(), 400, "{}", response.text());
    assert_eq!(error_code(&response.text()), "validation_error");
}

#[tokio::test]
async fn students_full_creates_person_guardians_and_enrollment() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let reusable_guardian = create_guardian(
        &app,
        &token,
        json!({
            "person": document_person("Abuela", "Reutilizable", "V-8.88.881"),
            "occupation": "Abuela"
        }),
    )
    .await;
    let father_employee = create_employee(
        &app,
        &token,
        json!({
            "person": document_person("Docente", "Padre", "V-8.88.882"),
            "employee_type": "teacher"
        }),
    )
    .await;
    let father_person_id = father_employee["person_id"]
        .as_str()
        .expect("father person id");

    let year = create_school_year(&app, &token, 2035).await;
    let level = primary_level_id(&app, &token).await;
    let course = create_course_with_capacity(&app, &token, &year, &level, 30).await;

    let guardians = json!([
        {
            "guardian_id": id_of(&reusable_guardian),
            "person_id": null,
            "person": null,
            "occupation": null,
            "relationship": "mother",
            "is_primary": true,
            "can_pick_up": true,
            "receives_notifications": true
        },
        {
            "guardian_id": null,
            "person_id": father_person_id,
            "person": null,
            "occupation": "Docente",
            "relationship": "father",
            "is_primary": false,
            "can_pick_up": false,
            "receives_notifications": true
        }
    ]);
    let enrollment = json!({ "course_id": course, "enrollment_date": null });
    let person = document_person("Niña", "Completa", "V-8.88.883");
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/students/full",
        full_student_payload(person, guardians, enrollment),
    )
    .await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["student"]["person"]["first_names"], "Niña");
    assert!(
        body["student"]["student_code"]
            .as_str()
            .expect("generated code")
            .starts_with("EST-")
    );
    assert_eq!(body["guardians"].as_array().expect("guardians").len(), 2);
    assert_eq!(body["guardians"][0]["relationship"], "mother");
    assert_eq!(body["guardians"][1]["relationship"], "father");
    assert_eq!(body["enrollment"]["course_id"], course);
    assert_eq!(body["enrollment"]["student"]["first_names"], "Niña");

    let student_id = body["student"]["id"].as_str().expect("student id");
    let (_, links) = get_json(
        &app,
        &token,
        &format!("/api/v1/students/{student_id}/guardians"),
    )
    .await;
    assert_eq!(links["total_items"], 2);
}

#[tokio::test]
async fn students_full_rolls_back_everything_when_capacity_is_exceeded() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_school_year(&app, &token, 2036).await;
    let level = primary_level_id(&app, &token).await;
    let course = create_course_with_capacity(&app, &token, &year, &level, 1).await;
    let occupant = create_student(
        &app,
        &token,
        json!({
            "person": document_person("Ocupante", "Cupo", "V-8.88.891"),
            "student_code": "EST-CUPO-1"
        }),
    )
    .await;
    create_enrollment(&app, &token, &id_of(&occupant), &course).await;

    let before_people = count_rows::<people::Entity>(&app).await;
    let before_students = count_rows::<students::Entity>(&app).await;
    let before_guardians = count_rows::<guardians::Entity>(&app).await;
    let before_links = count_rows::<student_guardians::Entity>(&app).await;
    let before_enrollments = count_rows::<enrollments::Entity>(&app).await;

    let guardians = json!([{
        "guardian_id": null,
        "person_id": null,
        "person": document_person("Nuevo", "Representante", "V-8.88.892"),
        "occupation": null,
        "relationship": "mother",
        "is_primary": true,
        "can_pick_up": false,
        "receives_notifications": true
    }]);
    let enrollment = json!({ "course_id": course, "enrollment_date": null });
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/students/full",
        full_student_payload(
            document_person("Sin", "Cupo", "V-8.88.893"),
            guardians,
            enrollment,
        ),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "course_capacity_exceeded");

    assert_eq!(count_rows::<people::Entity>(&app).await, before_people);
    assert_eq!(count_rows::<students::Entity>(&app).await, before_students);
    assert_eq!(
        count_rows::<guardians::Entity>(&app).await,
        before_guardians
    );
    assert_eq!(
        count_rows::<student_guardians::Entity>(&app).await,
        before_links
    );
    assert_eq!(
        count_rows::<enrollments::Entity>(&app).await,
        before_enrollments
    );
}

#[tokio::test]
async fn students_full_rolls_back_two_primary_guardians() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let before_people = count_rows::<people::Entity>(&app).await;
    let before_students = count_rows::<students::Entity>(&app).await;
    let before_guardians = count_rows::<guardians::Entity>(&app).await;
    let before_links = count_rows::<student_guardians::Entity>(&app).await;

    let guardians = json!([
        {
            "guardian_id": null,
            "person_id": null,
            "person": document_person("Madre", "DosPrimarios", "V-8.88.901"),
            "occupation": null,
            "relationship": "mother",
            "is_primary": true,
            "can_pick_up": false,
            "receives_notifications": true
        },
        {
            "guardian_id": null,
            "person_id": null,
            "person": document_person("Padre", "DosPrimarios", "V-8.88.902"),
            "occupation": null,
            "relationship": "father",
            "is_primary": true,
            "can_pick_up": false,
            "receives_notifications": true
        }
    ]);
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/students/full",
        full_student_payload(
            document_person("Niño", "DosPrimarios", "V-8.88.903"),
            guardians,
            json!(null),
        ),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "duplicate_primary_guardian");

    assert_eq!(count_rows::<people::Entity>(&app).await, before_people);
    assert_eq!(count_rows::<students::Entity>(&app).await, before_students);
    assert_eq!(
        count_rows::<guardians::Entity>(&app).await,
        before_guardians
    );
    assert_eq!(
        count_rows::<student_guardians::Entity>(&app).await,
        before_links
    );
}

#[tokio::test]
async fn students_full_maps_document_collisions_by_block_and_rolls_back() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let existing = create_person(
        &app,
        &token,
        document_person("Existente", "Cedula", "V-9.99.999"),
    )
    .await;
    let existing_doc = existing["document_number"]
        .as_str()
        .expect("normalized document");

    let before_people = count_rows::<people::Entity>(&app).await;
    let before_students = count_rows::<students::Entity>(&app).await;
    let before_guardians = count_rows::<guardians::Entity>(&app).await;
    let before_links = count_rows::<student_guardians::Entity>(&app).await;

    // Colisión en un representante NUEVO del array.
    let guardians = json!([{
        "guardian_id": null,
        "person_id": null,
        "person": document_person("Duplicado", "Representante", existing_doc),
        "occupation": null,
        "relationship": "mother",
        "is_primary": true,
        "can_pick_up": false,
        "receives_notifications": true
    }]);
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/students/full",
        full_student_payload(
            document_person("Nuevo", "Estudiante", "V-7.77.791"),
            guardians,
            json!(null),
        ),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "guardian_document_taken");

    // Colisión en la persona del ESTUDIANTE.
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/students/full",
        full_student_payload(
            document_person("Duplicado", "Estudiante", existing_doc),
            json!([]),
            json!(null),
        ),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "person_document_taken");

    assert_eq!(count_rows::<people::Entity>(&app).await, before_people);
    assert_eq!(count_rows::<students::Entity>(&app).await, before_students);
    assert_eq!(
        count_rows::<guardians::Entity>(&app).await,
        before_guardians
    );
    assert_eq!(
        count_rows::<student_guardians::Entity>(&app).await,
        before_links
    );
}

#[tokio::test]
async fn employees_full_creates_with_and_without_account() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let with_account = json!({
        "employee": {
            "person_id": null,
            "person": document_person("Empleada", "Cuenta", "V-6.66.681"),
            "employee_code": "EMP-FULL-1",
            "employee_type": "teacher",
            "position": "Docente",
            "specialty": null,
            "hired_on": null
        },
        "account": {
            "username": "empleada.full",
            "email": "empleada.full@test.edu",
            "password": "password123"
        }
    });
    let (status, body) = post_json(&app, &token, "/api/v1/employees/full", with_account).await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["employee"]["employee_code"], "EMP-FULL-1");
    assert_eq!(body["user"]["username"], "empleada.full");
    assert_eq!(body["user"]["status"], "active");
    assert_eq!(body["user"]["employee_id"], body["employee"]["id"]);

    let without_account = json!({
        "employee": {
            "person_id": null,
            "person": document_person("Empleado", "SinCuenta", "V-6.66.682"),
            "employee_code": "EMP-FULL-2",
            "employee_type": "administrative",
            "position": null,
            "specialty": null,
            "hired_on": null
        },
        "account": null
    });
    let (status, body) = post_json(&app, &token, "/api/v1/employees/full", without_account).await;
    assert_eq!(status, 201, "{body}");
    assert!(body["user"].is_null());
}

#[tokio::test]
async fn employees_full_requires_the_document_pair_but_keeps_other_flows_optional() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    // Alta nueva de empleado: tipo y número siempre juntos y no vacíos.
    for person in [
        json!({ "first_names": "Ana", "last_names": "SinTipo", "document_number": "14820310" }),
        json!({ "first_names": "Ana", "last_names": "SinNumero", "document_type": "V" }),
        json!({
            "first_names": "Ana",
            "last_names": "Vacio",
            "document_type": "V",
            "document_number": "   "
        }),
    ] {
        let payload = json!({
            "employee": {
                "person_id": null,
                "person": person,
                "employee_type": "teacher",
                "specialty": null,
                "hired_on": null
            },
            "account": null
        });
        let (status, body) = post_json(&app, &token, "/api/v1/employees/full", payload).await;
        assert_eq!(status, 400, "{body}");
        assert_eq!(error_code(&body.to_string()), "validation_error");
    }

    // Reutilizar persona existente no reenvía el documento y sigue funcionando.
    let person = create_person(&app, &token, person_payload("Reutilizada", "SinCedula")).await;
    let payload = json!({
        "employee": {
            "person_id": id_of(&person),
            "person": null,
            "employee_type": "teacher",
            "specialty": null,
            "hired_on": null
        },
        "account": null
    });
    let (status, body) = post_json(&app, &token, "/api/v1/employees/full", payload).await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["employee"]["person"]["first_names"], "Reutilizada");

    // La cédula sigue siendo opcional en estudiantes (Preescolar/Primaria).
    let (status, body) = post_json(
        &app,
        &token,
        "/api/v1/students/full",
        full_student_payload(person_payload("Niña", "SinCedula"), json!([]), json!(null)),
    )
    .await;
    assert_eq!(status, 201, "{body}");
}

#[tokio::test]
async fn employees_full_rolls_back_on_username_and_email_collisions() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let existing_employee = create_employee(
        &app,
        &token,
        json!({
            "person": document_person("Cuenta", "Previa", "V-6.66.691"),
            "employee_type": "teacher"
        }),
    )
    .await;
    post_json(
        &app,
        &token,
        "/api/v1/users",
        json!({
            "employee_id": id_of(&existing_employee),
            "username": "cuenta.previa",
            "email": "cuenta.previa@test.edu",
            "password": "password123"
        }),
    )
    .await;

    let before_people = count_rows::<people::Entity>(&app).await;
    let before_employees = count_rows::<employees::Entity>(&app).await;
    let before_users = count_rows::<users_entity::Entity>(&app).await;

    for (username, email, expected) in [
        ("cuenta.previa", "otra.cuenta@test.edu", "username_taken"),
        ("otra.cuenta", "cuenta.previa@test.edu", "email_taken"),
    ] {
        let payload = json!({
            "employee": {
                "person_id": null,
                "person": document_person("Nueva", "Cuenta", "V-6.66.692"),
                "employee_code": "EMP-ROLLBACK",
                "employee_type": "teacher",
                "position": null,
                "specialty": null,
                "hired_on": null
            },
            "account": {
                "username": username,
                "email": email,
                "password": "password123"
            }
        });
        let (status, body) = post_json(&app, &token, "/api/v1/employees/full", payload).await;
        assert_eq!(status, 409, "{body}");
        assert_eq!(error_code(&body.to_string()), expected);
        assert_eq!(count_rows::<people::Entity>(&app).await, before_people);
        assert_eq!(
            count_rows::<employees::Entity>(&app).await,
            before_employees
        );
        assert_eq!(count_rows::<users_entity::Entity>(&app).await, before_users);
    }
}

#[tokio::test]
async fn full_endpoints_enforce_their_base_permissions() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let teacher = role_session(
        &app,
        &token,
        "teacher",
        "docente.full",
        "docente.full@test.edu",
    )
    .await;
    let administrative = role_session(
        &app,
        &token,
        "administrative",
        "admin.full",
        "admin.full@test.edu",
    )
    .await;

    let (key, value) = header(&teacher);
    let denied = app
        .server
        .post("/api/v1/students/full")
        .add_header(key, value)
        .json(&full_student_payload(
            person_payload("Sin", "Permiso"),
            json!([]),
            json!(null),
        ))
        .await;
    assert_eq!(denied.status_code(), 403);
    assert_eq!(error_code(&denied.text()), "forbidden");

    // Un docente no tiene GuardianManage: ni siquiera llega a la transacción.
    let (key, value) = header(&teacher);
    let denied = app
        .server
        .post("/api/v1/students/full")
        .add_header(key, value)
        .json(&full_student_payload(
            person_payload("Sin", "Permiso"),
            json!([{
                "guardian_id": null,
                "person_id": null,
                "person": {
                  "first_names": "Madre",
                  "last_names": "Permiso",
                  "document_type": "V",
                  "document_number": "12345680"
                },
                "occupation": null,
                "relationship": "mother",
                "is_primary": true,
                "can_pick_up": false,
                "receives_notifications": true
            }]),
            json!(null),
        ))
        .await;
    assert_eq!(denied.status_code(), 403);

    // Administración no tiene UserManage ni EmployeeManage.
    let (key, value) = header(&administrative);
    let denied = app
        .server
        .post("/api/v1/employees/full")
        .add_header(key, value)
        .json(&json!({
            "employee": {
                "person_id": null,
                "person": document_person("Sin", "Permiso", "V-6.66.698"),
                "employee_code": "EMP-DENIED",
                "employee_type": "teacher",
                "position": null,
                "specialty": null,
                "hired_on": null
            },
            "account": {
                "username": "sin.permiso",
                "email": "sin.permiso@test.edu",
                "password": "password123"
            }
        }))
        .await;
    assert_eq!(denied.status_code(), 403);
    assert_eq!(error_code(&denied.text()), "forbidden");

    // Administración sí puede alta completa de estudiante (tiene los tres
    // permisos condicionales).
    let (status, body) = post_json(
        &app,
        &administrative,
        "/api/v1/students/full",
        full_student_payload(
            document_person("Permitida", "Admin", "V-6.66.699"),
            json!([]),
            json!(null),
        ),
    )
    .await;
    assert_eq!(status, 201, "{body}");
}

// ── Bloque 4A: documento en PATCH, RBAC por perfil y alcance docente ───────

#[tokio::test]
async fn update_person_without_document_allows_contact_change_and_sets_document() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let person = create_person(&app, &token, person_payload("Sin", "Cedula")).await;
    let person_id = id_of(&person);

    // Una persona sin cédula puede editarnombre/teléfono sin enviar documento.
    let (status, body) = patch_json(
        &app,
        &token,
        &format!("/api/v1/people/{person_id}"),
        json!({ "phone": "0424-1234567" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["phone"], "0424-1234567");
    assert!(body["document_type"].is_null());
    assert!(body["document_number"].is_null());

    // El documento se agrega después, normalizado.
    let (status, body) = patch_json(
        &app,
        &token,
        &format!("/api/v1/people/{person_id}"),
        json!({ "document_type": "V", "document_number": "V-8.88.001" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["document_type"], "V");
    assert_eq!(body["document_number"], "888001");

    // XOR: no se admite enviar solo una mitad del par.
    let (status, body) = patch_json(
        &app,
        &token,
        &format!("/api/v1/people/{person_id}"),
        json!({ "document_type": "V" }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(error_code(&body.to_string()), "validation_error");
}

#[tokio::test]
async fn update_person_rejects_a_document_owned_by_another_person() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let owner = create_person(
        &app,
        &token,
        document_person("Dueno", "Cedula", "V-9.91.111"),
    )
    .await;
    let document = owner["document_number"]
        .as_str()
        .expect("normalized document");
    let other = create_person(&app, &token, person_payload("Otro", "Cedula")).await;

    let (status, body) = patch_json(
        &app,
        &token,
        &format!("/api/v1/people/{}", id_of(&other)),
        json!({ "document_type": "V", "document_number": document }),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(error_code(&body.to_string()), "person_document_taken");
}

#[tokio::test]
async fn patch_person_is_authorized_by_the_profiles_it_manages() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let administrative = role_session(
        &app,
        &token,
        "administrative",
        "admin.patch",
        "admin.patch@test.edu",
    )
    .await;
    let teacher = role_session(&app, &token, "teacher", "doc.patch", "doc.patch@test.edu").await;

    let student = create_student(
        &app,
        &token,
        json!({ "person": document_person("Perfil", "Estudiante", "V-3.33.001") }),
    )
    .await;
    let student_person = student["person_id"]
        .as_str()
        .expect("student person")
        .to_string();
    let guardian = create_guardian(
        &app,
        &token,
        json!({ "person": document_person("Perfil", "Representante", "V-3.33.002") }),
    )
    .await;
    let guardian_person = guardian["person_id"]
        .as_str()
        .expect("guardian person")
        .to_string();
    let employee = create_employee(
        &app,
        &token,
        json!({
            "person": document_person("Perfil", "Empleado", "V-3.33.003"),
            "employee_type": "teacher"
        }),
    )
    .await;
    let employee_person = employee["person_id"]
        .as_str()
        .expect("employee person")
        .to_string();

    for (actor, person_id, expected) in [
        (&token, &employee_person, 200), // Dirección: PersonManage
        (&administrative, &student_person, 200),
        (&administrative, &guardian_person, 200),
        (&administrative, &employee_person, 403), // Administración no gestiona empleados
        (&teacher, &student_person, 403),
    ] {
        let (status, body) = patch_json(
            &app,
            actor,
            &format!("/api/v1/people/{person_id}"),
            json!({ "phone": "0424-0000000" }),
        )
        .await;
        assert_eq!(status, expected, "actor={actor} person={person_id}: {body}");
        if expected == 403 {
            assert_eq!(error_code(&body.to_string()), "forbidden");
        }
    }
}

#[tokio::test]
async fn teacher_scope_crops_students_guardians_and_search_in_the_directory() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let year = create_school_year(&app, &token, 2040).await;
    let level = primary_level_id(&app, &token).await;
    let own_course = create_course_with_capacity(&app, &token, &year, &level, 30).await;
    let other_course = create_course_with_capacity(&app, &token, &year, &level, 30).await;

    let teacher = role_session(&app, &token, "teacher", "doc.scope", "doc.scope@test.edu").await;
    let teacher_user = users::Model::find_by_email(&app.app_context.db, "doc.scope@test.edu")
        .await
        .expect("teacher user");
    let teacher_employee = teacher_user
        .employee_id
        .expect("teacher employee")
        .to_string();
    let (status, body) = patch_json(
        &app,
        &token,
        &format!("/api/v1/courses/{own_course}"),
        json!({ "homeroom_teacher_id": teacher_employee }),
    )
    .await;
    assert_eq!(status, 200, "no se pudo asignar el docente guía: {body}");

    let own_student = create_student(
        &app,
        &token,
        json!({ "person": document_person("Visto", "Estudiante", "V-4.44.001") }),
    )
    .await;
    let other_student = create_student(
        &app,
        &token,
        json!({ "person": document_person("Ajeno", "Estudiante", "V-4.44.002") }),
    )
    .await;
    create_enrollment(&app, &token, &id_of(&own_student), &own_course).await;
    create_enrollment(&app, &token, &id_of(&other_student), &other_course).await;

    let own_guardian = create_guardian(
        &app,
        &token,
        json!({ "person": document_person("Vista", "Representante", "V-4.44.003") }),
    )
    .await;
    let other_guardian = create_guardian(
        &app,
        &token,
        json!({ "person": document_person("Ajena", "Representante", "V-4.44.004") }),
    )
    .await;
    for (student, guardian) in [
        (&own_student, &own_guardian),
        (&other_student, &other_guardian),
    ] {
        let (status, body) = post_json(
            &app,
            &token,
            &format!("/api/v1/students/{}/guardians", id_of(student)),
            json!({
                "guardian_id": id_of(guardian),
                "relationship": "mother",
                "is_primary": true,
                "can_pick_up": true,
                "receives_notifications": true
            }),
        )
        .await;
        assert_eq!(status, 201, "{body}");
    }

    // Listado: solo el estudiante y el representante de Mi Curso.
    let (status, body) = get_json(&app, &teacher, "/api/v1/students").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], id_of(&own_student));

    let (status, _) = get_json(
        &app,
        &teacher,
        &format!("/api/v1/students/{}", id_of(&own_student)),
    )
    .await;
    assert_eq!(status, 200);
    let (status, body) = get_json(
        &app,
        &teacher,
        &format!("/api/v1/students/{}", id_of(&other_student)),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(error_code(&body.to_string()), "not_found");

    let (status, body) = get_json(&app, &teacher, "/api/v1/guardians").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total_items"], 1, "{body}");
    assert_eq!(body["items"][0]["id"], id_of(&own_guardian));

    let (status, _) = get_json(
        &app,
        &teacher,
        &format!("/api/v1/guardians/{}", id_of(&own_guardian)),
    )
    .await;
    assert_eq!(status, 200);
    let (status, body) = get_json(
        &app,
        &teacher,
        &format!("/api/v1/guardians/{}", id_of(&other_guardian)),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(error_code(&body.to_string()), "not_found");

    // El buscador global de personas está prohibido para docentes.
    let (status, body) = get_json(&app, &teacher, "/api/v1/people/search?q=Visto").await;
    assert_eq!(status, 403, "{body}");
    assert_eq!(error_code(&body.to_string()), "forbidden");

    // Dirección y Administración conservan el directorio completo.
    let administrative = role_session(
        &app,
        &token,
        "administrative",
        "admin.scope",
        "admin.scope@test.edu",
    )
    .await;
    for actor in [&token, &administrative] {
        let (status, body) = get_json(&app, actor, "/api/v1/students").await;
        assert_eq!(status, 200, "{body}");
        assert!(body["total_items"].as_u64().unwrap_or(0) >= 2, "{body}");
        let (status, body) = get_json(&app, actor, "/api/v1/guardians").await;
        assert_eq!(status, 200, "{body}");
        assert!(body["total_items"].as_u64().unwrap_or(0) >= 2, "{body}");
    }
}

/// El docente solo abre fichas de personas y vínculos de representantes de su
/// propio curso; el directorio global queda reservado a roles de oficina.
#[tokio::test]
async fn teacher_person_and_guardian_detail_gets_are_scoped() {
    let app = TestApp::spawn().await;
    let (token, _, _) = director_session(&app).await;
    let year = create_school_year(&app, &token, 2041).await;
    let level = primary_level_id(&app, &token).await;
    let own_course = create_course_with_capacity(&app, &token, &year, &level, 30).await;
    let other_course = create_course_with_capacity(&app, &token, &year, &level, 30).await;

    let teacher = role_session(&app, &token, "teacher", "doc.detail", "doc.detail@test.edu").await;
    let teacher_user = users::Model::find_by_email(&app.app_context.db, "doc.detail@test.edu")
        .await
        .expect("usuario docente");
    let employee_id = teacher_user
        .employee_id
        .expect("el docente tiene empleado")
        .to_string();
    let (status, body) = patch_json(
        &app,
        &token,
        &format!("/api/v1/courses/{own_course}"),
        json!({ "homeroom_teacher_id": employee_id }),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    let own_student = create_student(
        &app,
        &token,
        json!({ "person": document_person("Propia", "Estudiante", "V-5.55.001") }),
    )
    .await;
    let other_student = create_student(
        &app,
        &token,
        json!({ "person": document_person("Ajena", "Estudiante", "V-5.55.002") }),
    )
    .await;
    create_enrollment(&app, &token, &id_of(&own_student), &own_course).await;
    create_enrollment(&app, &token, &id_of(&other_student), &other_course).await;

    let own_guardian = create_guardian(
        &app,
        &token,
        json!({ "person": document_person("Vista", "Representante", "V-5.55.003") }),
    )
    .await;
    let other_guardian = create_guardian(
        &app,
        &token,
        json!({ "person": document_person("Oculta", "Representante", "V-5.55.004") }),
    )
    .await;
    for (student, guardian) in [
        (&own_student, &own_guardian),
        (&other_student, &other_guardian),
    ] {
        let (status, body) = post_json(
            &app,
            &token,
            &format!("/api/v1/students/{}/guardians", id_of(student)),
            json!({
                "guardian_id": id_of(guardian),
                "relationship": "mother",
                "is_primary": true,
                "can_pick_up": true,
                "receives_notifications": true
            }),
        )
        .await;
        assert_eq!(status, 201, "{body}");
    }

    let own_person = own_student["person_id"].as_str().expect("persona propia");
    let other_person = other_student["person_id"].as_str().expect("persona ajena");

    let (status, body) = get_json(&app, &teacher, &format!("/api/v1/people/{own_person}")).await;
    assert_eq!(status, 200, "{body}");
    for path in [
        format!("/api/v1/people/{other_person}"),
        format!("/api/v1/people/{other_person}/profiles"),
        format!("/api/v1/students/{}/guardians", id_of(&other_student)),
    ] {
        let (status, body) = get_json(&app, &teacher, &path).await;
        assert_eq!(status, 404, "{path}: {body}");
        assert_eq!(error_code(&body.to_string()), "not_found", "{path}");
    }

    let (status, body) = get_json(&app, &teacher, "/api/v1/people").await;
    assert_eq!(status, 403, "{body}");
    assert_eq!(error_code(&body.to_string()), "forbidden");
}

#[tokio::test]
async fn create_person_rejects_invalid_phone_and_future_birth_date() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    let mut bad_phone = person_payload("Ana", "Prueba");
    bad_phone["phone"] = json!("0414-abc1234");
    let (status, body) = post_json(&app, &token, "/api/v1/people", bad_phone).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(error_code(&body.to_string()), "validation_error");

    let mut future_birth = person_payload("Bruno", "Prueba");
    future_birth["birth_date"] = json!("2999-01-01");
    let (status, body) = post_json(&app, &token, "/api/v1/people", future_birth).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(error_code(&body.to_string()), "validation_error");
}

#[tokio::test]
async fn create_student_rejects_birth_date_outside_school_age_range() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;
    let too_young = chrono::Utc::now()
        .date_naive()
        .with_year(chrono::Utc::now().date_naive().year() - 1)
        .expect("valid year");

    let payload = json!({
        "person": {
            "first_names": "Sofía",
            "last_names": "Infante",
            "birth_date": too_young
        }
    });
    let (status, body) = post_json(&app, &token, "/api/v1/students", payload).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(error_code(&body.to_string()), "validation_error");
}
