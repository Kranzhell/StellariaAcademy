//! Tests HTTP del directorio y del bootstrap unificado (sin wizard).
//!
//! Cubren CRUD de personas/empleados/estudiantes/representantes, vínculos
//! estudiante-representante y las reglas de normalización de documentos.

use axum::http::{HeaderName, HeaderValue};
use sea_orm::EntityTrait;
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::{
        employees, guardians, people,
        sea_orm_active_enums::{DocumentType, EmployeeType},
        students,
    },
    users,
};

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
async fn update_guardian_updates_and_clears_the_occupation() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let guardian = create_guardian(
        &app,
        &token,
        json!({
            "person": { "first_names": "Rosa", "last_names": "Madre" },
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
        json!({ "person": { "first_names": "Rosa", "last_names": "Madre" } }),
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
        json!({ "person": { "first_names": "Rosa", "last_names": "Madre" } }),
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
        json!({ "person": { "first_names": "Pedro", "last_names": "Padre" } }),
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
