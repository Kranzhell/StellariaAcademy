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

// AC-1: Crear un año escolar válido responde 201.
#[tokio::test]
async fn create_school_year_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({
        "code": "2026-2027",
        "name": "Año escolar 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15",
        "is_current": true
    });

    let (hk, hv) = auth_header(&token);
    let resp = app
        .router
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

    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["code"], "2026-2027");
    assert_eq!(json["is_current"], true);
}

// AC-2: Solapamiento de fechas entre años responde 409 school_year_overlap.
#[tokio::test]
async fn create_school_year_should_return_409_when_dates_overlap() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    // Crear primer año
    let body1 = json!({
        "code": "2026-2027",
        "name": "Año 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body1.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);

    // Crear año solapado
    let body2 = json!({
        "code": "2026B",
        "name": "Año solapado",
        "start_date": "2027-01-01",
        "end_date": "2027-08-01"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body2.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&body), "school_year_overlap");
}

// AC-3: code duplicado responde 409 school_year_code_taken.
#[tokio::test]
async fn create_school_year_should_return_409_when_code_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let body1 = json!({
        "code": "DUP",
        "name": "Año 1",
        "start_date": "2026-01-01",
        "end_date": "2026-06-30"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body1.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);

    let body2 = json!({
        "code": "DUP",
        "name": "Año 2",
        "start_date": "2026-09-01",
        "end_date": "2027-06-30"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body2.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&body), "school_year_code_taken");
}

// AC-4: Crear un lapso válido responde 201.
#[tokio::test]
async fn create_academic_term_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    // Crear año
    let year_body = json!({
        "code": "2026-2027",
        "name": "Año 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(year_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let year_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let year_id = year_json["id"].as_str().expect("test assertion");

    // Crear lapso
    let term_body = json!({
        "term_number": 1,
        "name": "Primer Lapso",
        "start_date": "2026-09-15",
        "end_date": "2026-12-15"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/school-years/{year_id}/terms"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(term_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["term_number"], 1);
}

// AC-5: term_number fuera de 1-6 responde 400 validation_error.
#[tokio::test]
async fn create_academic_term_should_return_400_when_term_number_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let year_body = json!({
        "code": "2026-2027",
        "name": "Año 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(year_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let year_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let year_id = year_json["id"].as_str().expect("test assertion");

    let term_body = json!({
        "term_number": 7,
        "start_date": "2026-09-15",
        "end_date": "2026-12-15"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/school-years/{year_id}/terms"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(term_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&body), "validation_error");
}

// AC-6: level_number duplicado responde 409 level_number_taken.
#[tokio::test]
async fn create_academic_level_should_return_409_when_level_number_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let level_body = json!({
        "level_number": 1,
        "name": "Primer grado",
        "stage": "primary",
        "default_grading_scale": "quantitative_0_20"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/academic-levels")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(level_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/academic-levels")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(level_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&body), "level_number_taken");
}

// AC-7: Sin token de autorización, las rutas protegidas responden 401.
#[tokio::test]
async fn create_school_year_should_return_401_when_no_auth() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let body = json!({
        "code": "2026-2027",
        "name": "Año 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

// AC-8: Listar años escolares sin permiso de escritura pero autenticado responde 200.
#[tokio::test]
async fn list_school_years_should_return_200_when_authenticated() {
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
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/school-years")
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
}

// AC-9: Un token con rol "teacher" puede listar (200) pero no crear (403).
#[tokio::test]
async fn teacher_can_read_but_not_write_academic_calendar() {
    let app = spawn_app(ConfigOverrides::default()).await;
    // El bootstrap crea un director; usamos sus claves JWT para mintar un
    // token con rol "teacher" que el extractor aceptará por la firma.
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
    let body = json!({
        "code": "2026-2027",
        "name": "Año 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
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
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&body), "forbidden");
}

// AC-11: GET /api/v1/school-years retorna Page<SchoolYearResponse> con items y next_cursor null.
#[tokio::test]
async fn list_school_years_should_return_page_with_items_and_cursor() {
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
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/school-years")
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert!(json["items"].is_array(), "response must have 'items' array");
    assert!(
        json["next_cursor"].is_null(),
        "next_cursor must be null when empty"
    );
}

// AC-12: GET /api/v1/school-years?limit=2&cursor=… retorna la página siguiente.
#[tokio::test]
async fn list_school_years_should_paginate_with_cursor() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    // Crear 3 años escolares
    for i in 0..3 {
        let body = json!({
            "code": common::short_code("Y"),
            "name": format!("Year {}", i),
            "start_date": format!("202{}-09-01", i),
            "end_date": format!("202{}-07-15", i + 1)
        });
        let resp = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/school-years")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
        assert_eq!(resp.status(), StatusCode::CREATED);
    }

    // Primera página con limit=2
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
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 2);
    assert!(
        json["next_cursor"].is_string(),
        "next_cursor must be present when there are more items"
    );
    let cursor = json["next_cursor"].as_str().expect("test assertion");

    // Segunda página con cursor
    let resp = app
        .router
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
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 1);
    assert!(
        json["next_cursor"].is_null(),
        "next_cursor must be null when no more items"
    );
}

// AC-13: GET /school-years/{id}/terms retorna 404 cuando el año no existe.
#[tokio::test]
async fn list_academic_terms_should_return_404_when_school_year_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let fake_id = uuid::Uuid::new_v4();
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}/terms", fake_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// AC-13b: GET /school-years/{id}/terms retorna Page<AcademicTermResponse> paginado.
#[tokio::test]
async fn list_academic_terms_should_return_page_paginated() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    // Crear un año
    let year_body = json!({
        "code": "2026-2027",
        "name": "Año 2026-2027",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(year_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let year_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let year_id = year_json["id"].as_str().expect("test assertion");

    // Listar términos del año vacío
    let resp = app
        .router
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
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert!(json["items"].is_array());
    assert!(json["next_cursor"].is_null());
}

// AC-14: GET /api/v1/academic-levels retorna Page<AcademicLevelResponse> paginado.
#[tokio::test]
async fn list_academic_levels_should_return_page_paginated() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    // Crear 2 niveles
    for i in [1, 2] {
        let body = json!({
            "level_number": i,
            "name": format!("Level {}", i),
            "stage": "primary",
            "default_grading_scale": "quantitative_0_20"
        });
        let resp = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/academic-levels")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
        assert_eq!(resp.status(), StatusCode::CREATED);
    }

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/academic-levels")
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 2);
    assert!(json["next_cursor"].is_null());
}

// AC-15a: GET /school-years/{id} retorna 200 y el año escolar.
#[tokio::test]
async fn get_school_year_should_return_200_when_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let body = json!({
        "code": common::short_code("Y"),
        "name": "Año específico",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let year_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let year_id = year_json["id"].as_str().expect("test assertion");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}", year_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["id"].as_str().expect("test assertion"), year_id);
}

// AC-15b: GET /school-years/{id} retorna 404 cuando no existe.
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
    let fake_id = uuid::Uuid::new_v4();
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{}", fake_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// AC-15c: GET /school-years/{id}/terms/{termId} retorna 200 y el término.
#[tokio::test]
async fn get_academic_term_should_return_200_when_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let year_body = json!({
        "code": common::short_code("Y"),
        "name": "Año con término",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(year_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let year_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let year_id = year_json["id"].as_str().expect("test assertion");

    let term_body = json!({
        "term_number": 1,
        "name": "Primer Lapso",
        "start_date": "2026-09-15",
        "end_date": "2026-12-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/school-years/{}/terms", year_id))
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(term_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let term_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let term_id = term_json["id"].as_str().expect("test assertion");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/v1/school-years/{}/terms/{}",
                    year_id, term_id
                ))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["id"].as_str().expect("test assertion"), term_id);
}

// AC-15d: GET /school-years/{id}/terms/{termId} retorna 404 cuando el término no existe.
#[tokio::test]
async fn get_academic_term_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let year_body = json!({
        "code": common::short_code("Y"),
        "name": "Año para 404",
        "start_date": "2026-09-15",
        "end_date": "2027-07-15"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(year_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let year_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let year_id = year_json["id"].as_str().expect("test assertion");

    let fake_term_id = uuid::Uuid::new_v4();
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/v1/school-years/{}/terms/{}",
                    year_id, fake_term_id
                ))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// AC-15e: GET /academic-levels/{id} retorna 200 y el nivel académico.
#[tokio::test]
async fn get_academic_level_should_return_200_when_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);

    let body = json!({
        "level_number": 3,
        "name": "Tercer Grado",
        "stage": "primary",
        "default_grading_scale": "quantitative_0_20"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/academic-levels")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let level_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let level_id = level_json["id"].as_str().expect("test assertion");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/academic-levels/{}", level_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(json["id"].as_str().expect("test assertion"), level_id);
    assert_eq!(json["level_number"], 3);
}

// AC-15f: GET /academic-levels/{id} retorna 404 cuando no existe.
#[tokio::test]
async fn get_academic_level_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = auth_header(&token);
    let fake_id = uuid::Uuid::new_v4();
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/academic-levels/{}", fake_id))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// AC-16: Cursor malformado responde 400 validation_error.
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
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(extract_error_code(&body), "validation_error");
}
