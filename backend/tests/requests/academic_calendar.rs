use sea_orm::{ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::{
        enrollments as enrollment_entity,
        sea_orm_active_enums::{AcademicStage, EnrollmentStatus, QualitativeEbra},
        term_subject_results,
    },
    academic_levels, academic_terms, course_subjects,
    users::{self, RegisterParams},
};
use uuid::Uuid;

use crate::common::TestApp;

use super::{
    grading::{
        add_course_subject, body_json, create_course, create_employee, create_enrollment,
        create_evaluation, create_primary_subject, create_student, create_subject, id_of,
        level_by_number, publish, put_ebra, teacher_session_with_id, terms_of_year,
    },
    prepare_data,
};

async fn login_token(app: &TestApp) -> String {
    prepare_data::init_user_login(app).await.token
}

async fn post_json(app: &TestApp, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (name, value) = prepare_data::auth_header(token);
    let response = app
        .server
        .post(path)
        .add_header(name, value)
        .json(&body)
        .await;
    let status = response.status_code().as_u16();
    let text = response.text();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn patch_json(app: &TestApp, path: &str, token: &str, body: Value) -> (u16, Value) {
    let (name, value) = prepare_data::auth_header(token);
    let response = app
        .server
        .patch(path)
        .add_header(name, value)
        .json(&body)
        .await;
    let status = response.status_code().as_u16();
    let text = response.text();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn get_json(app: &TestApp, path: &str, token: &str) -> (u16, Value) {
    let (name, value) = prepare_data::auth_header(token);
    let response = app.server.get(path).add_header(name, value).await;
    let status = response.status_code().as_u16();
    let text = response.text();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn create_year(app: &TestApp, token: &str, body: Value) -> Value {
    let (status, created) = post_json(app, "/api/v1/school-years", token, body).await;
    assert_eq!(status, 201, "create school year failed: {created}");
    created
}

// ── School years ───────────────────────────────────────────────────────────

#[tokio::test]
async fn create_school_year_generates_code_name_and_three_terms() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;

    let created = create_year(&app, &token, json!({ "year_start": 2026 })).await;

    assert_eq!(created["code"], "2026-2027");
    assert_eq!(created["name"], "Año Escolar 2026-2027");
    assert_eq!(created["start_date"], "2026-09-01");
    assert_eq!(created["end_date"], "2027-07-31");
    assert_eq!(created["status"], "planned");

    let year_id = created["id"].as_str().expect("year id");
    let (status, terms) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms"),
        &token,
    )
    .await;
    assert_eq!(status, 200);
    let terms = terms.as_array().expect("terms array");
    assert_eq!(terms.len(), 3, "los 3 lapsos se crean con el año");

    assert_eq!(terms[0]["term_number"], 1);
    assert_eq!(terms[0]["name"], "Primer Lapso");
    assert_eq!(terms[0]["start_date"], "2026-09-01");
    assert_eq!(terms[0]["end_date"], "2026-12-15");
    assert_eq!(terms[0]["is_open"], false);
    assert_eq!(terms[0]["force_open"], false);

    assert_eq!(terms[1]["term_number"], 2);
    assert_eq!(terms[1]["start_date"], "2027-01-07");
    assert_eq!(terms[1]["end_date"], "2027-04-15");

    assert_eq!(terms[2]["term_number"], 3);
    assert_eq!(terms[2]["start_date"], "2027-04-16");
    assert_eq!(terms[2]["end_date"], "2027-07-15");
}

#[tokio::test]
async fn create_school_year_rejects_duplicate_code_and_overlap() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    create_year(&app, &token, json!({ "year_start": 2026 })).await;

    let (status, body) = post_json(
        &app,
        "/api/v1/school-years",
        &token,
        json!({ "year_start": 2026 }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_code_taken");

    let (status, body) = post_json(
        &app,
        "/api/v1/school-years",
        &token,
        json!({
            "year_start": 2027,
            "start_date": "2027-01-01",
            "end_date": "2027-12-31"
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_overlap");
}

#[tokio::test]
async fn list_school_years_is_paginated_and_recent_first() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    create_year(&app, &token, json!({ "year_start": 2024 })).await;
    create_year(&app, &token, json!({ "year_start": 2025 })).await;

    let (status, body) = get_json(&app, "/api/v1/school-years?page=1&page_size=1", &token).await;
    assert_eq!(status, 200);
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 1);
    assert_eq!(body["total_items"], 2);
    assert_eq!(body["total_pages"], 2);
    assert_eq!(body["items"].as_array().expect("items").len(), 1);
    assert_eq!(body["items"][0]["code"], "2025-2026");
}

#[tokio::test]
async fn school_year_responses_report_term_counts_and_open_terms() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;

    let empty = create_year(&app, &token, json!({ "year_start": 2036 })).await;
    let empty_id = empty["id"].as_str().expect("year id").to_string();
    let empty_uuid = Uuid::parse_str(&empty_id).expect("valid year uuid");
    academic_terms::Entity::delete_many()
        .filter(academic_terms::Column::SchoolYearId.eq(empty_uuid))
        .exec(&app.app_context.db)
        .await
        .expect("terms should be removable in the fixture");

    let full = create_year(&app, &token, json!({ "year_start": 2037 })).await;
    let full_id = full["id"].as_str().expect("year id").to_string();
    let full_uuid = Uuid::parse_str(&full_id).expect("valid year uuid");
    let mut terms = academic_terms::Entity::find()
        .filter(academic_terms::Column::SchoolYearId.eq(full_uuid))
        .all(&app.app_context.db)
        .await
        .expect("terms should load");
    terms.sort_by_key(|term| term.term_number);
    assert_eq!(terms.len(), 3);
    for term in terms.iter().take(2) {
        let mut active: academic_terms::ActiveModel = term.clone().into();
        active.is_open = ActiveValue::Set(true);
        active
            .update(&app.app_context.db)
            .await
            .expect("term should open");
    }

    let (status, detail) =
        get_json(&app, &format!("/api/v1/school-years/{empty_id}"), &token).await;
    assert_eq!(status, 200, "{detail}");
    assert_eq!(detail["term_count"], 0);
    assert_eq!(detail["open_terms"], 0);

    let (status, detail) = get_json(&app, &format!("/api/v1/school-years/{full_id}"), &token).await;
    assert_eq!(status, 200, "{detail}");
    assert_eq!(detail["term_count"], 3);
    assert_eq!(detail["open_terms"], 2);

    let (status, body) = get_json(&app, "/api/v1/school-years?page=1&page_size=100", &token).await;
    assert_eq!(status, 200, "{body}");
    let items = body["items"].as_array().expect("items");
    let empty_item = items
        .iter()
        .find(|item| item["id"] == empty_id)
        .expect("empty year in list");
    assert_eq!(empty_item["term_count"], 0);
    assert_eq!(empty_item["open_terms"], 0);
    let full_item = items
        .iter()
        .find(|item| item["id"] == full_id)
        .expect("full year in list");
    assert_eq!(full_item["term_count"], 3);
    assert_eq!(full_item["open_terms"], 2);
}

#[tokio::test]
async fn closing_a_school_year_freezes_the_subject_name_snapshot() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2031 })).await;
    let year_id = id_of(&year);
    assert_eq!(
        patch_json(
            &app,
            &format!("/api/v1/school-years/{year_id}"),
            &token,
            json!({ "status": "active" })
        )
        .await
        .0,
        200
    );

    let level = level_by_number(&app, &token, "primary", 3).await;
    let guide = create_employee(&app, &token, "DOC-SNAPSHOT", "teacher").await;
    let course = create_course(&app, &token, &year_id, &level, Some(&guide)).await;
    let subject = create_subject(&app, &token, "Historia Original", false).await;
    let added = add_course_subject(&app, &token, &course, &subject, None).await;

    assert_eq!(
        patch_json(
            &app,
            &format!("/api/v1/school-years/{year_id}"),
            &token,
            json!({ "status": "closed" })
        )
        .await
        .0,
        200
    );

    let stored =
        course_subjects::Entity::find_by_id(Uuid::parse_str(&added.id).expect("course subject id"))
            .one(&app.app_context.db)
            .await
            .expect("consulta del snapshot")
            .expect("materia de curso persistida");
    assert_eq!(
        stored.subject_name_snapshot.as_deref(),
        Some("Historia Original")
    );

    // El catálogo puede renombrarse después: la fila histórica conserva el nombre.
    assert_eq!(
        patch_json(
            &app,
            &format!("/api/v1/subjects/{subject}"),
            &token,
            json!({ "name": "Historia Nueva" })
        )
        .await
        .0,
        200
    );
    let stored =
        course_subjects::Entity::find_by_id(Uuid::parse_str(&added.id).expect("course subject id"))
            .one(&app.app_context.db)
            .await
            .expect("consulta del snapshot")
            .expect("materia de curso persistida");
    assert_eq!(
        stored.subject_name_snapshot.as_deref(),
        Some("Historia Original")
    );

    // Las lecturas por curso siguen mostrando el nombre congelado, aunque el
    // catálogo ya diga otra cosa (listado de materias y planilla/`my-scope`).
    let (status, listed) = get_json(
        &app,
        &format!("/api/v1/courses/{course}/subjects?page=1&page_size=10"),
        &token,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(listed["items"][0]["subject"]["name"], "Historia Original");
}

#[tokio::test]
async fn school_year_status_transitions_are_unidirectional() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let id = year["id"].as_str().expect("year id");

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], "active");

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{id}"),
        &token,
        json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], "closed");

    // Reabrir un año cerrado no está permitido.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_state_immutable");

    // planned -> closed directo tampoco.
    let second = create_year(&app, &token, json!({ "year_start": 2030 })).await;
    let second_id = second["id"].as_str().expect("year id");
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{second_id}"),
        &token,
        json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_state_immutable");
}

#[tokio::test]
async fn only_one_school_year_can_be_active() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let first = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let second = create_year(&app, &token, json!({ "year_start": 2030 })).await;

    let first_id = first["id"].as_str().expect("year id");
    let second_id = second["id"].as_str().expect("year id");

    let (status, _) = patch_json(
        &app,
        &format!("/api/v1/school-years/{first_id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 200);

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{second_id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_active_exists");
}

#[tokio::test]
async fn closing_a_school_year_closes_its_open_terms() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let year_id = year["id"].as_str().expect("year id");

    let (_, terms) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms"),
        &token,
    )
    .await;
    let term_id = terms[0]["id"].as_str().expect("term id").to_string();

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        &token,
        json!({ "is_open": true, "force_open": true }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["is_open"], true);
    assert_eq!(body["force_open"], true);

    let (status, _) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 200);

    let (_, terms) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms"),
        &token,
    )
    .await;
    for term in terms.as_array().expect("terms array") {
        assert_eq!(term["is_open"], false);
        assert_eq!(term["force_open"], false);
    }

    // Un año cerrado ya no admite edición de lapsos.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        &token,
        json!({ "is_open": true }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_closed");
}

#[tokio::test]
async fn school_year_dates_only_change_while_planned() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let id = year["id"].as_str().expect("year id");

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["status"], "active");

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{id}"),
        &token,
        json!({ "end_date": "2027-08-15" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "school_year_dates_immutable");
}

// ── Academic terms ─────────────────────────────────────────────────────────

#[tokio::test]
async fn term_dates_are_validated_against_year_and_siblings() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let year_id = year["id"].as_str().expect("year id");
    let (_, terms) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms"),
        &token,
    )
    .await;
    let term_id = terms[0]["id"].as_str().expect("term id");

    // Cierre dentro del lapso: permitido.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        &token,
        json!({ "end_date": "2026-12-20" }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["end_date"], "2026-12-20");

    // Solape con el segundo lapso (2027-01-07).
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        &token,
        json!({ "end_date": "2027-01-10" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "term_overlap");

    // Fuera del rango del año.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        &token,
        json!({ "start_date": "2026-08-01" }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "term_out_of_school_year");

    // Rango invertido.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        &token,
        json!({ "start_date": "2026-12-20", "end_date": "2026-12-01" }),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"], "validation_error");
}

// ── Academic levels ────────────────────────────────────────────────────────

#[tokio::test]
async fn academic_levels_are_listed_seeded_and_toggleable() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;

    let (status, levels) = get_json(&app, "/api/v1/academic-levels", &token).await;
    assert_eq!(status, 200);
    let levels = levels.as_array().expect("levels array");
    assert_eq!(
        levels.len(),
        9,
        "solo Preescolar y Primaria están en el alcance"
    );
    assert!(
        levels.iter().all(|level| level["stage"] != "high_school"),
        "Bachillerato queda fuera del contrato (ADR-0021)"
    );

    assert_eq!(levels[0]["stage"], "preschool");
    assert_eq!(levels[0]["grading_regime"], "descriptive");
    assert_eq!(levels[0]["is_active"], true);

    let level_id = levels[0]["id"].as_str().expect("level id");
    let (status, updated) = patch_json(
        &app,
        &format!("/api/v1/academic-levels/{level_id}"),
        &token,
        json!({ "is_active": false }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(updated["is_active"], false);

    let (_, level) = get_json(&app, &format!("/api/v1/academic-levels/{level_id}"), &token).await;
    assert_eq!(level["is_active"], false);
}

#[tokio::test]
async fn high_school_levels_are_hidden_and_not_editable() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;

    let (status, levels) = get_json(&app, "/api/v1/academic-levels", &token).await;
    assert_eq!(status, 200);
    let levels = levels.as_array().expect("levels array");
    assert!(levels.iter().all(|level| level["stage"] != "high_school"));

    // Las filas siguen en la base (m0002) pero apagadas (m0004) y fuera del
    // contrato: ni se listan ni se pueden activar por URL.
    let persisted = academic_levels::Entity::find()
        .filter(academic_levels::Column::Stage.eq(AcademicStage::HighSchool))
        .all(&app.app_context.db)
        .await
        .expect("high school levels query");
    assert_eq!(persisted.len(), 6);
    assert!(persisted.iter().all(|level| !level.is_active));
    let level_id = persisted[0].id.to_string();

    let (status, _) = patch_json(
        &app,
        &format!("/api/v1/academic-levels/{level_id}"),
        &token,
        json!({ "is_active": true }),
    )
    .await;
    assert_eq!(status, 404);

    let (status, _) = get_json(&app, &format!("/api/v1/academic-levels/{level_id}"), &token).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn academic_levels_cannot_be_created_or_deleted() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let (name, value) = prepare_data::auth_header(&token);

    let created = app
        .server
        .post("/api/v1/academic-levels")
        .add_header(name.clone(), value.clone())
        .json(&json!({ "level_number": 9, "name": "Inventado", "stage": "primary" }))
        .await;
    assert_eq!(created.status_code(), 405);

    let (_, levels) = get_json(&app, "/api/v1/academic-levels", &token).await;
    let level_id = levels[0]["id"].as_str().expect("level id");
    let deleted = app
        .server
        .delete(&format!("/api/v1/academic-levels/{level_id}"))
        .add_header(name, value)
        .await;
    assert_eq!(deleted.status_code(), 405);
}

#[tokio::test]
async fn academic_calendar_requires_authentication() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/api/v1/school-years").await;
    assert_eq!(response.status_code(), 401);
}

// ── Close impact (Bloque 5) ─────────────────────────────────────────────────

/// Año + lapso abierto + curso de Primaria con una sola materia.
async fn primary_fixture(app: &TestApp, token: &str) -> (String, String, String, String, String) {
    let year = create_year(app, token, json!({ "year_start": 2026 })).await;
    let year_id = year["id"].as_str().expect("year id").to_string();
    let term_id = terms_of_year(app, token, &year_id).await[0]["id"]
        .as_str()
        .expect("term id")
        .to_string();
    let level = level_by_number(app, token, "primary", 3).await;
    let teacher = create_employee(app, token, "DOC-IMPACT", "teacher").await;
    let subject = create_subject(app, token, "Matemática", false).await;
    let course = create_course(app, token, &year_id, &level, Some(&teacher)).await;
    let course_subject = add_course_subject(app, token, &course, &subject, None).await;
    let (status, _) = patch_json(
        app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
        token,
        json!({ "is_open": true }),
    )
    .await;
    assert_eq!(status, 200, "open term failed");
    (year_id, term_id, course_subject.id, course, teacher)
}

/// Primera materia heredada por un curso (la propagación la crea sola).
async fn first_course_subject(app: &TestApp, token: &str, course_id: &str) -> String {
    let (key, value) = prepare_data::auth_header(token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses/{course_id}/subjects?page=1&page_size=100"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    let body = body_json(&response.text());
    body["items"][0]["id"]
        .as_str()
        .expect("inherited course subject")
        .to_string()
}

/// Usuario vinculado a un empleado de un rol concreto, con sesión HTTP.
async fn session_for(app: &TestApp, employee_id: &str, email: &str) -> String {
    let user = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: email
                .split('@')
                .next()
                .unwrap_or("empleado")
                .replace('-', "_"),
            email: email.to_string(),
            password: prepare_data::USER_PASSWORD.to_string(),
        },
    )
    .await
    .expect("user should be created");
    let mut active: users::ActiveModel = user.into();
    active.employee_id = ActiveValue::Set(Some(
        Uuid::parse_str(employee_id).expect("valid employee uuid"),
    ));
    active
        .update(&app.app_context.db)
        .await
        .expect("user should be linked to the employee");
    prepare_data::login(app, email, prepare_data::USER_PASSWORD)
        .await
        .token
}

#[tokio::test]
async fn close_impact_counts_only_draft_evaluations_of_the_term() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let (year_id, term_id, course_subject_id, _, teacher) = primary_fixture(&app, &token).await;
    let writer = session_for(&app, &teacher, "doc-impact@test.edu").await;

    for title in ["Borrador 1", "Borrador 2"] {
        create_evaluation(&app, &writer, &course_subject_id, &term_id, title, None).await;
    }
    let published = create_evaluation(
        &app,
        &writer,
        &course_subject_id,
        &term_id,
        "Publicada",
        None,
    )
    .await;
    publish(
        &app,
        &writer,
        published["id"].as_str().expect("evaluation id"),
    )
    .await;

    let (status, body) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}/close-impact"),
        &token,
    )
    .await;
    assert_eq!(status, 200, "close-impact: {body}");
    assert_eq!(body["draft_evaluations"], 2, "solo los borradores: {body}");
}

#[tokio::test]
async fn close_impact_reports_primary_scope_and_missing_enrollment_results() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let (year_id, term_id, course_subject_id, course_id, _) = primary_fixture(&app, &token).await;

    let with_result = create_student(&app, &token, "EST-CI-1").await;
    let without_result = create_student(&app, &token, "EST-CI-2").await;
    let enrollment_with = create_enrollment(&app, &token, &with_result, &course_id).await;
    let _enrollment_without = create_enrollment(&app, &token, &without_result, &course_id).await;

    // Solo una de las dos matrículas tiene ya su resultado consolidado.
    term_subject_results::ActiveModel {
        enrollment_id: ActiveValue::Set(Uuid::parse_str(&enrollment_with).expect("uuid")),
        course_subject_id: ActiveValue::Set(Uuid::parse_str(&course_subject_id).expect("uuid")),
        term_id: ActiveValue::Set(Uuid::parse_str(&term_id).expect("uuid")),
        qualitative_ebra: ActiveValue::Set(Some(QualitativeEbra::B)),
        ..Default::default()
    }
    .insert(&app.app_context.db)
    .await
    .expect("term subject result should be inserted");

    let (status, body) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms/{term_id}/close-impact"),
        &token,
    )
    .await;
    assert_eq!(status, 200, "close-impact: {body}");
    assert!(
        body["primary_subjects_to_consolidate"]
            .as_u64()
            .expect("primary subjects count")
            > 0,
        "la materia de Primaria cuenta: {body}"
    );
    assert_eq!(
        body["enrollments_without_result"], 1,
        "falta una fila: {body}"
    );
}

#[tokio::test]
async fn close_impact_requires_academic_calendar_manage_permission() {
    let app = TestApp::spawn().await;
    let director = login_token(&app).await;
    let year = create_year(&app, &director, json!({ "year_start": 2026 })).await;
    let year_id = year["id"].as_str().expect("year id");
    let term_id = terms_of_year(&app, &director, year_id).await[0]["id"]
        .as_str()
        .expect("term id")
        .to_string();
    let path = format!("/api/v1/school-years/{year_id}/terms/{term_id}/close-impact");

    let coordinator = create_employee(&app, &director, "COORD-CI", "coordinator").await;
    let teacher = create_employee(&app, &director, "DOC-CI-RBAC", "teacher").await;
    let administrative = create_employee(&app, &director, "ADM-CI", "administrative").await;

    for (label, employee, email, expected) in [
        ("director", None, "director-ci@test.edu", 200),
        (
            "coordinator",
            Some(coordinator.as_str()),
            "coordinator-ci@test.edu",
            200,
        ),
        (
            "teacher",
            Some(teacher.as_str()),
            "teacher-ci@test.edu",
            403,
        ),
        (
            "administrative",
            Some(administrative.as_str()),
            "administrative-ci@test.edu",
            403,
        ),
    ] {
        let token = match employee {
            Some(employee) => session_for(&app, employee, email).await,
            None => director.clone(),
        };
        let (status, body) = get_json(&app, &path, &token).await;
        assert_eq!(status, expected, "{label}: {body}");
        if expected == 403 {
            assert_eq!(body["error"], "forbidden", "{label}: {body}");
        }
    }
}

#[tokio::test]
async fn close_impact_returns_not_found_for_unknown_year_or_term() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let year_id = year["id"].as_str().expect("year id");
    let term_id = terms_of_year(&app, &token, year_id).await[0]["id"]
        .as_str()
        .expect("term id")
        .to_string();

    let unknown = Uuid::new_v4();
    for (label, path) in [
        (
            "año inexistente",
            format!("/api/v1/school-years/{unknown}/terms/{term_id}/close-impact"),
        ),
        (
            "lapso inexistente",
            format!("/api/v1/school-years/{year_id}/terms/{unknown}/close-impact"),
        ),
    ] {
        let (status, body) = get_json(&app, &path, &token).await;
        assert_eq!(status, 404, "{label}: {body}");
    }
}

#[tokio::test]
async fn year_close_impact_reports_drafts_unresolved_and_projected_resolutions() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2027 })).await;
    let year_id = year["id"].as_str().expect("year id").to_string();
    patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;

    let terms = terms_of_year(&app, &token, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        let (status, body) = patch_json(
            &app,
            &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
            &token,
            json!({ "is_open": true }),
        )
        .await;
        assert_eq!(status, 200, "abrir lapso: {body}");
    }

    let teacher = create_employee(&app, &token, "DOC-CIERA", "teacher").await;
    let level = level_by_number(&app, &token, "primary", 3).await;
    let subject = create_subject(&app, &token, "Impacto Cierre", false).await;
    let course = create_course(&app, &token, &year_id, &level, Some(&teacher)).await;
    let course_subject = add_course_subject(&app, &token, &course, &subject, None).await;
    let course_subject_id = course_subject.id.to_string();
    let (teacher_token, _) = teacher_session_with_id(&app, &teacher, "doc-cierra@test.edu").await;

    let without_notes = create_student(&app, &token, "EST-CIERA-SIN").await;
    let without_notes_enrollment = create_enrollment(&app, &token, &without_notes, &course).await;
    let with_notes = create_student(&app, &token, "EST-CIERA-CON").await;
    let with_notes_enrollment = create_enrollment(&app, &token, &with_notes, &course).await;

    for term_id in &term_ids {
        let evaluation = create_evaluation(
            &app,
            &teacher_token,
            &course_subject_id,
            term_id,
            "Indicador de cierre",
            None,
        )
        .await;
        publish(&app, &teacher_token, &id_of(&evaluation)).await;
        let (status, body) = put_ebra(
            &app,
            &teacher_token,
            &id_of(&evaluation),
            &with_notes_enrollment,
            "E",
        )
        .await;
        assert_eq!(status, 200, "nota EBRA: {body}");
    }
    create_evaluation(
        &app,
        &teacher_token,
        &course_subject_id,
        &term_ids[0],
        "Borrador visible",
        None,
    )
    .await;

    let (status, body) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/close-impact"),
        &token,
    )
    .await;
    assert_eq!(status, 200, "close-impact de año: {body}");
    assert_eq!(body["open_terms"], 3, "{body}");
    assert_eq!(body["draft_evaluations"], 1, "{body}");
    assert_eq!(body["primary_without_integral"], 1, "{body}");
    assert_eq!(body["total_unresolved"], 1, "{body}");
    assert_eq!(body["projected"]["promoted"], 1, "{body}");
    assert_eq!(body["projected"]["repeating"], 1, "{body}");
    assert_eq!(body["projected"]["graduated"], 0, "{body}");
    assert_eq!(body["projected"]["unresolved"], 1, "{body}");
    assert_eq!(
        body["unresolved_enrollments"][0]["enrollment_id"],
        without_notes_enrollment
    );
    assert_eq!(
        body["unresolved_enrollments"][0]["reason"],
        "missing_term_results"
    );
}

#[tokio::test]
async fn year_close_impact_requires_academic_calendar_manage_permission() {
    let app = TestApp::spawn().await;
    let director = login_token(&app).await;
    let year = create_year(&app, &director, json!({ "year_start": 2028 })).await;
    let year_id = year["id"].as_str().expect("year id");
    let path = format!("/api/v1/school-years/{year_id}/close-impact");

    let coordinator = create_employee(&app, &director, "COORD-CIERA", "coordinator").await;
    let teacher = create_employee(&app, &director, "DOC-CIERA-RBAC", "teacher").await;
    let administrative = create_employee(&app, &director, "ADM-CIERA", "administrative").await;
    for (label, employee, email, expected) in [
        ("director", None, "director-ciera@test.edu", 200),
        (
            "coordinator",
            Some(coordinator.as_str()),
            "coordinator-ciera@test.edu",
            200,
        ),
        (
            "teacher",
            Some(teacher.as_str()),
            "teacher-ciera@test.edu",
            403,
        ),
        (
            "administrative",
            Some(administrative.as_str()),
            "administrative-ciera@test.edu",
            403,
        ),
    ] {
        let token = match employee {
            Some(employee) => session_for(&app, employee, email).await,
            None => director.clone(),
        };
        let (status, body) = get_json(&app, &path, &token).await;
        assert_eq!(status, expected, "{label}: {body}");
    }
}

#[tokio::test]
async fn closing_a_school_year_resolves_every_active_enrollment() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2029 })).await;
    let year_id = year["id"].as_str().expect("year id").to_string();
    patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;

    let terms = terms_of_year(&app, &token, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        let (status, body) = patch_json(
            &app,
            &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
            &token,
            json!({ "is_open": true }),
        )
        .await;
        assert_eq!(status, 200, "abrir lapso: {body}");
    }

    let teacher_pre = create_employee(&app, &token, "DOC-RES-PRE", "teacher").await;
    let teacher_g3 = create_employee(&app, &token, "DOC-RES-G3", "teacher").await;
    let teacher_g6 = create_employee(&app, &token, "DOC-RES-G6", "teacher").await;
    let (teacher_g3_token, _) =
        teacher_session_with_id(&app, &teacher_g3, "doc-res-g3@test.edu").await;
    let (teacher_g6_token, _) =
        teacher_session_with_id(&app, &teacher_g6, "doc-res-g6@test.edu").await;
    let preschool_level = level_by_number(&app, &token, "preschool", 1).await;
    let grade3_level = level_by_number(&app, &token, "primary", 3).await;
    let grade6_level = level_by_number(&app, &token, "primary", 6).await;
    let _preschool_subject = create_subject(&app, &token, "Resolver Preescolar", false).await;
    let _primary_subject = create_primary_subject(&app, &token, "Resolver Primaria", false).await;
    let preschool_course =
        create_course(&app, &token, &year_id, &preschool_level, Some(&teacher_pre)).await;
    let grade3_course =
        create_course(&app, &token, &year_id, &grade3_level, Some(&teacher_g3)).await;
    let grade6_course =
        create_course(&app, &token, &year_id, &grade6_level, Some(&teacher_g6)).await;
    let _preschool_cs = first_course_subject(&app, &token, &preschool_course).await;
    let grade3_cs = first_course_subject(&app, &token, &grade3_course).await;
    let grade6_cs = first_course_subject(&app, &token, &grade6_course).await;

    let preschool_student = create_student(&app, &token, "EST-RES-PRE").await;
    let grade3_approved = create_student(&app, &token, "EST-RES-3AP").await;
    let grade3_without = create_student(&app, &token, "EST-RES-3SIN").await;
    let grade6_approved = create_student(&app, &token, "EST-RES-6AP").await;
    let withdrawn_student = create_student(&app, &token, "EST-RES-RET").await;

    let preschool_enrollment =
        create_enrollment(&app, &token, &preschool_student, &preschool_course).await;
    let grade3_approved_enrollment =
        create_enrollment(&app, &token, &grade3_approved, &grade3_course).await;
    let grade3_without_enrollment =
        create_enrollment(&app, &token, &grade3_without, &grade3_course).await;
    let grade6_approved_enrollment =
        create_enrollment(&app, &token, &grade6_approved, &grade6_course).await;
    let withdrawn_enrollment =
        create_enrollment(&app, &token, &withdrawn_student, &grade3_course).await;

    enrollment_entity::ActiveModel {
        id: ActiveValue::Unchanged(Uuid::parse_str(&withdrawn_enrollment).expect("uuid")),
        status: ActiveValue::Set(EnrollmentStatus::Withdrawn),
        withdrawal_date: ActiveValue::Set(Some(chrono::Local::now().date_naive())),
        ..Default::default()
    }
    .update(&app.app_context.db)
    .await
    .expect("withdrawn enrollment");

    for (course_subject, enrollment, writer) in [
        (&grade3_cs, &grade3_approved_enrollment, &teacher_g3_token),
        (&grade6_cs, &grade6_approved_enrollment, &teacher_g6_token),
    ] {
        for term_id in &term_ids {
            let evaluation = create_evaluation(
                &app,
                writer,
                course_subject,
                term_id,
                "Indicador de resolución",
                None,
            )
            .await;
            publish(&app, writer, &id_of(&evaluation)).await;
            let (status, body) = put_ebra(&app, writer, &id_of(&evaluation), enrollment, "E").await;
            assert_eq!(status, 200, "nota EBRA: {body}");
        }
    }

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 200, "cerrar año: {body}");

    for (label, enrollment, expected) in [
        ("preescolar", &preschool_enrollment, "promoted"),
        ("primaria aprobado", &grade3_approved_enrollment, "promoted"),
        (
            "primaria sin notas",
            &grade3_without_enrollment,
            "repeating",
        ),
        ("6.º aprobado", &grade6_approved_enrollment, "graduated"),
        ("retirada", &withdrawn_enrollment, "withdrawn"),
    ] {
        let (status, detail) =
            get_json(&app, &format!("/api/v1/enrollments/{enrollment}"), &token).await;
        assert_eq!(status, 200, "{label}: {detail}");
        assert_eq!(detail["status"], expected, "{label}: {detail}");
    }

    // El cierre es idempotente: repetir la petición no muta estados.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 200, "reintento: {body}");
    let (_, detail) = get_json(
        &app,
        &format!("/api/v1/enrollments/{grade3_without_enrollment}"),
        &token,
    )
    .await;
    assert_eq!(detail["status"], "repeating");
}

#[tokio::test]
async fn closing_a_school_year_consolidates_open_terms_then_annual_results() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;
    let year = create_year(&app, &token, json!({ "year_start": 2026 })).await;
    let year_id = year["id"].as_str().expect("year id").to_string();
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "active" }),
    )
    .await;
    assert_eq!(status, 200, "activar año: {body}");

    let terms = terms_of_year(&app, &token, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        let (status, body) = patch_json(
            &app,
            &format!("/api/v1/school-years/{year_id}/terms/{term_id}"),
            &token,
            json!({ "is_open": true, "force_open": true }),
        )
        .await;
        assert_eq!(status, 200, "abrir lapso: {body}");
    }

    let teacher = create_employee(&app, &token, "DOC-YEAR", "teacher").await;
    let (teacher_token, _) = teacher_session_with_id(&app, &teacher, "doc-year@test.edu").await;
    let level = level_by_number(&app, &token, "primary", 3).await;
    create_primary_subject(&app, &token, "Matemática", false).await;
    let course = create_course(&app, &token, &year_id, &level, Some(&teacher)).await;
    // La materia se propaga sola al curso de su etapa: se reutiliza el
    // `course_subject` heredado en vez de darlo de alta dos veces.
    let (key, value) = prepare_data::auth_header(&token);
    let response = app
        .server
        .get(&format!(
            "/api/v1/courses/{course}/subjects?page=1&page_size=100"
        ))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    let course_subject_id = body["items"][0]["id"]
        .as_str()
        .expect("inherited course subject")
        .to_string();
    let student = create_student(&app, &token, "EST-YEAR").await;
    let enrollment = create_enrollment(&app, &token, &student, &course).await;

    for (index, term_id) in term_ids.iter().enumerate() {
        let evaluation = create_evaluation(
            &app,
            &teacher_token,
            &course_subject_id,
            term_id,
            &format!("Indicador {}", index + 1),
            None,
        )
        .await;
        publish(&app, &teacher_token, &id_of(&evaluation)).await;
        let (status, body) =
            put_ebra(&app, &teacher_token, &id_of(&evaluation), &enrollment, "E").await;
        assert_eq!(status, 200, "nota EBRA: {body}");
    }

    // El último lapso sigue abierto: el hook debe consolidarlo antes de leer
    // los tres lapsos para la definitiva anual, dentro de la misma transacción.
    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/school-years/{year_id}"),
        &token,
        json!({ "status": "closed" }),
    )
    .await;
    assert_eq!(status, 200, "cerrar año: {body}");

    let (_, terms_after) = get_json(
        &app,
        &format!("/api/v1/school-years/{year_id}/terms"),
        &token,
    )
    .await;
    for term in terms_after.as_array().expect("terms array") {
        assert_eq!(term["is_open"], false);
    }

    let (status, annuals) = get_json(
        &app,
        &format!(
            "/api/v1/course-subjects/{}/annual-results",
            course_subject_id
        ),
        &token,
    )
    .await;
    assert_eq!(status, 200, "resultados anuales: {annuals}");
    let items = annuals["items"].as_array().expect("annual items");
    assert_eq!(items.len(), 1, "una fila por materia y estudiante");
    assert_eq!(items[0]["final_letter"], "A");
    assert_eq!(items[0]["status"], "passed");

    // El endpoint de oficina es idempotente y funciona con el año cerrado.
    let path = format!("/api/v1/school-years/{year_id}/annual-results/calculate");
    let (first_status, first) = post_json(&app, &path, &token, json!({})).await;
    assert_eq!(first_status, 200, "consolidar: {first}");
    assert!(first["calculated"].is_number());
    assert!(first["skipped"].is_number());
    let (second_status, second) = post_json(&app, &path, &token, json!({})).await;
    assert_eq!(second_status, 200);
    assert_eq!(second["calculated"], first["calculated"]);
    assert_eq!(second["skipped"], first["skipped"]);
}
