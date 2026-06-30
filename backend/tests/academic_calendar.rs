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
