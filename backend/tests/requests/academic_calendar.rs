use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{Value, json};
use stellaria_core::models::{_entities::sea_orm_active_enums::AcademicStage, academic_levels};

use crate::common::TestApp;

use super::prepare_data;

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
    assert_eq!(levels.len(), 15, "los 15 niveles sembrados");

    assert_eq!(levels[0]["stage"], "preschool");
    assert_eq!(levels[0]["grading_regime"], "descriptive");
    assert_eq!(levels[0]["is_active"], true);

    let high_school = levels
        .iter()
        .find(|level| level["stage"] == "high_school")
        .expect("high_school level");
    assert_eq!(high_school["grading_regime"], "quantitative_1_20");
    assert_eq!(
        high_school["is_active"], false,
        "Bachillerato se lista deshabilitado"
    );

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
async fn high_school_levels_are_locked_to_inactive() {
    let app = TestApp::spawn().await;
    let token = login_token(&app).await;

    let (status, levels) = get_json(&app, "/api/v1/academic-levels", &token).await;
    assert_eq!(status, 200);
    let levels = levels.as_array().expect("levels array");
    let high_school = levels
        .iter()
        .find(|level| level["stage"] == "high_school")
        .expect("high_school level");
    assert_eq!(
        high_school["is_active"], false,
        "Bachillerato se lista siempre deshabilitado"
    );
    // El apagado vive en la base desde m0004: no hay normalización en memoria.
    let persisted = academic_levels::Entity::find()
        .filter(academic_levels::Column::Stage.eq(AcademicStage::HighSchool))
        .filter(academic_levels::Column::IsActive.eq(true))
        .all(&app.app_context.db)
        .await
        .expect("high school levels query");
    assert!(
        persisted.is_empty(),
        "m0004 debe sembrar Bachillerato inactivo en la base"
    );
    let level_id = high_school["id"].as_str().expect("level id");

    let (status, body) = patch_json(
        &app,
        &format!("/api/v1/academic-levels/{level_id}"),
        &token,
        json!({ "is_active": true }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"], "high_school_stage_disabled");

    let (status, level) =
        get_json(&app, &format!("/api/v1/academic-levels/{level_id}"), &token).await;
    assert_eq!(status, 200);
    assert_eq!(
        level["is_active"], false,
        "el detalle también fuerza is_active = false"
    );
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
