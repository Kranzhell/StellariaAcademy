mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{ConfigOverrides, spawn_app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn extract_error_code(body_bytes: &[u8]) -> String {
    let json: Value = serde_json::from_slice(body_bytes).expect("test assertion");
    json["error"].as_str().expect("test assertion").to_string()
}

fn auth_header(token: &str) -> (&'static str, String) {
    ("Authorization", format!("Bearer {token}"))
}

async fn create_school_year(
    app: &common::TestApp,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let status = resp.status();
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    (status, json)
}

// AC-1: Crear un año escolar válido responde 201 y genera name/code a partir de year_start.
#[tokio::test]
async fn create_school_year_should_return_201_and_generate_name_code() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({ "year_start": 2026 });
    let (status, json) = create_school_year(&app, &token, body).await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["name"], "2026-2027");
    assert_eq!(json["code"], "SY2026");
    assert_eq!(json["start_date"], "2026-09-01");
    assert_eq!(json["end_date"], "2027-07-31");
}

// AC-2: Crear un año escolar auto-crea los 3 lapsos oficiales VE.
#[tokio::test]
async fn create_school_year_should_auto_create_three_terms() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({ "year_start": 2026 });
    let (status, year_json) = create_school_year(&app, &token, body).await;
    assert_eq!(status, StatusCode::CREATED);
    let year_id = year_json["id"].as_str().expect("test assertion");

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}/terms", year_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 3, "should auto-create exactly 3 lapsos");

    // El listado viene ordenado por `created_at DESC`. Lo reordenamos por
    // `term_number` para validar fechas por lapso.
    let mut sorted = items.clone();
    sorted.sort_by_key(|t| t["term_number"].as_i64().expect("test assertion"));

    let numbers: Vec<i64> = sorted
        .iter()
        .map(|t| t["term_number"].as_i64().expect("test assertion"))
        .collect();
    assert_eq!(numbers, vec![1, 2, 3]);
    for item in items {
        assert_eq!(item["is_default"], true);
        assert_eq!(item["is_open"], false);
    }
    // Lapso 1: 1 sep → 15 dic; Lapso 2: 5 ene → 17 abr; Lapso 3: 20 abr → 31 jul
    assert_eq!(sorted[0]["start_date"], "2026-09-01");
    assert_eq!(sorted[0]["end_date"], "2026-12-15");
    assert_eq!(sorted[1]["start_date"], "2027-01-05");
    assert_eq!(sorted[1]["end_date"], "2027-04-17");
    assert_eq!(sorted[2]["start_date"], "2027-04-20");
    assert_eq!(sorted[2]["end_date"], "2027-07-31");
}

// AC-3: year_start fuera de rango devuelve 400 validation_error.
#[tokio::test]
async fn create_school_year_should_return_400_when_year_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({ "year_start": 1990 });
    let (status, json) = create_school_year(&app, &token, body).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(extract_error_code(json.to_string().as_bytes()), "validation_error");
}

// AC-4: Fechas personalizadas respetan start_date / end_date.
#[tokio::test]
async fn create_school_year_should_respect_custom_dates() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({
        "year_start": 2026,
        "start_date": "2026-10-01",
        "end_date": "2027-06-30",
        "override_is_current": false
    });
    let (status, json) = create_school_year(&app, &token, body).await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["start_date"], "2026-10-01");
    assert_eq!(json["end_date"], "2027-06-30");
    assert_eq!(json["is_current"], false);
}

// AC-5: Solapamiento de fechas entre años responde 409 school_year_overlap.
#[tokio::test]
async fn create_school_year_should_return_409_when_dates_overlap() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    // Primer año con rango personalizado (1 mar 2026 → 28 feb 2027)
    let (status1, _) = create_school_year(
        &app,
        &token,
        json!({
            "year_start": 2026,
            "start_date": "2026-03-01",
            "end_date": "2027-02-28",
            "override_is_current": false
        }),
    )
    .await;
    assert_eq!(status1, StatusCode::CREATED);

    // Segundo año que solapa (1 ene 2027 → 31 dic 2027)
    let (status2, json2) = create_school_year(
        &app,
        &token,
        json!({
            "year_start": 2027,
            "start_date": "2027-01-01",
            "end_date": "2027-12-31",
            "override_is_current": false
        }),
    )
    .await;
    assert_eq!(status2, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(json2.to_string().as_bytes()),
        "school_year_overlap"
    );
}

// AC-6: override_is_current=true desmarca el año vigente previo atómicamente.
#[tokio::test]
async fn create_school_year_should_atomic_switch_when_override_current() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    // Primer año con override current=true
    let (status1, json1) = create_school_year(
        &app,
        &token,
        json!({
            "year_start": 2025,
            "start_date": "2025-01-01",
            "end_date": "2025-12-31",
            "override_is_current": true
        }),
    )
    .await;
    assert_eq!(status1, StatusCode::CREATED);
    assert_eq!(json1["is_current"], true);

    // Segundo año con override current=true debe reemplazar el primero
    let (status2, json2) = create_school_year(
        &app,
        &token,
        json!({
            "year_start": 2026,
            "override_is_current": true
        }),
    )
    .await;
    assert_eq!(status2, StatusCode::CREATED);
    assert_eq!(json2["is_current"], true);

    // El primer año debe haber perdido el flag
    let first_id = json1["id"].as_str().expect("test assertion");
    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}", first_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let first: Value = serde_json::from_slice(&bytes).expect("test assertion");
    assert_eq!(first["is_current"], false);
}

// AC-7: Crear un cuarto lapso manual responde 400 validation_error.
#[tokio::test]
async fn create_academic_term_should_return_400_when_term_number_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, year_json) = create_school_year(&app, &token, json!({ "year_start": 2026 })).await;
    assert_eq!(status, StatusCode::CREATED);
    let year_id = year_json["id"].as_str().expect("test assertion");

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/school-years/{}/terms", year_id))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({
                        "term_number": 4,
                        "start_date": "2027-08-01",
                        "end_date": "2027-09-01"
                    })
                    .to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&bytes), "validation_error");
}

// AC-8: GET /academic-levels devuelve los 14 niveles canónicos (3 + 6 + 5).
#[tokio::test]
async fn list_academic_levels_should_return_14_seeded_levels() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/academic-levels?limit=50")
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 14, "seeding must produce 14 canonical levels");

    // Distribución esperada por etapa
    let preschool: usize = items
        .iter()
        .filter(|l| l["stage"] == "preschool")
        .count();
    let primary: usize = items.iter().filter(|l| l["stage"] == "primary").count();
    let high_school: usize = items
        .iter()
        .filter(|l| l["stage"] == "high_school")
        .count();
    assert_eq!(preschool, 3);
    assert_eq!(primary, 6);
    assert_eq!(high_school, 5);

    // Verifica una asignación específica de escala
    let preescolar_1 = items
        .iter()
        .find(|l| l["stage"] == "preschool" && l["level_number"] == 1)
        .expect("test assertion");
    assert_eq!(preescolar_1["default_grading_scale"], "qualitative_letters_a_e");
    let year_1 = items
        .iter()
        .find(|l| l["stage"] == "high_school" && l["level_number"] == 1)
        .expect("test assertion");
    assert_eq!(year_1["default_grading_scale"], "quantitative_1_20");
}

// AC-9: POST /academic-levels con stage inválido devuelve 400.
#[tokio::test]
async fn create_academic_level_should_return_400_when_stage_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/academic-levels")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({
                        "level_number": 1,
                        "name": "Invalid",
                        "stage": "middle_general",
                        "default_grading_scale": "quantitative_1_20"
                    })
                    .to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&bytes), "validation_error");
}

// AC-10: POST /academic-levels con stage+level_number ya sembrado devuelve 409.
#[tokio::test]
async fn create_academic_level_should_return_409_when_stage_level_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/academic-levels")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({
                        "level_number": 1,
                        "name": "1° grado duplicado",
                        "stage": "primary",
                        "default_grading_scale": "quantitative_1_20"
                    })
                    .to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&bytes), "academic_level_taken");
}

// AC-11: PATCH /school-years/{id} actualiza fechas.
#[tokio::test]
async fn update_school_year_should_change_dates() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, year_json) = create_school_year(&app, &token, json!({ "year_start": 2026 })).await;
    assert_eq!(status, StatusCode::CREATED);
    let year_id = year_json["id"].as_str().expect("test assertion");

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/school-years/{}", year_id))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({
                        "start_date": "2026-10-15",
                        "end_date": "2027-06-30"
                    })
                    .to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    assert_eq!(json["start_date"], "2026-10-15");
    assert_eq!(json["end_date"], "2027-06-30");
}

// AC-12: PATCH /school-years/{id}/terms/{termId} actualiza fechas del lapso.
#[tokio::test]
async fn update_academic_term_should_change_dates() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, year_json) = create_school_year(&app, &token, json!({ "year_start": 2026 })).await;
    assert_eq!(status, StatusCode::CREATED);
    let year_id = year_json["id"].as_str().expect("test assertion");

    // Listar lapsos y elegir el primero por número de lapso (orden estable).
    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}/terms", year_id))
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let terms: Value = serde_json::from_slice(&bytes).expect("test assertion");
    let mut items = terms["items"].as_array().expect("test assertion").clone();
    items.sort_by_key(|t| t["term_number"].as_i64().expect("test assertion"));
    let term_id = items[0]["id"].as_str().expect("test assertion");
    let term_number = items[0]["term_number"]
        .as_i64()
        .expect("test assertion");

    // Fechas estrechas dentro del rango original del primer lapso.
    let new_start = "2026-09-05";
    let new_end = "2026-12-10";

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!(
                    "/api/v1/school-years/{}/terms/{}",
                    year_id, term_id
                ))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({
                        "start_date": new_start,
                        "end_date": new_end
                    })
                    .to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    assert_eq!(json["term_number"], term_number);
    assert_eq!(json["start_date"], new_start);
    assert_eq!(json["end_date"], new_end);
}

// AC-13: GET /school-years/{id} retorna 404 cuando no existe.
#[tokio::test]
async fn get_school_year_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}", uuid::Uuid::new_v4()))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// AC-14: Sin token de autorización, las rutas protegidas responden 401.
#[tokio::test]
async fn create_school_year_should_return_401_when_no_auth() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "year_start": 2026 }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

// AC-15: Un token con rol "teacher" puede listar (200) pero no crear (403).
#[tokio::test]
async fn teacher_can_read_but_not_write_academic_calendar() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let _ = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let teacher_token = common::mint_token(
        &app.state,
        uuid::Uuid::new_v4(),
        "teacher@test.edu",
        "teacher",
    );
    let (hk, hv) = auth_header(&teacher_token);

    // GET → 200
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/school-years")
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);

    // POST → 403
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "year_start": 2026 }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

// AC-16: Paginación cursor-based funciona con varios años.
#[tokio::test]
async fn list_school_years_should_paginate_with_cursor() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    for year in [2025, 2026, 2027] {
        let (status, _) = create_school_year(
            &app,
            &token,
            json!({
                "year_start": year,
                "override_is_current": false
            }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/school-years?limit=2")
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 2);
    assert!(json["next_cursor"].is_string());
    let cursor = json["next_cursor"].as_str().expect("test assertion");

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years?limit=2&cursor={}", cursor))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 1);
    assert!(json["next_cursor"].is_null());
}

// AC-17: Cursor malformado responde 400 validation_error.
#[tokio::test]
async fn list_school_years_should_return_400_when_cursor_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/school-years?cursor=not-valid-base64!")
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&bytes), "validation_error");
}
