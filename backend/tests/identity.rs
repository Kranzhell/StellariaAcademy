mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{ConfigOverrides, spawn_app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

// AC-1: bootstrap crea el primer usuario y responde 201.
#[tokio::test]
async fn bootstrap_should_return_201_when_no_users_exist() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let body = json!({
        "first_names": "Maria Elena",
        "last_names": "Gonzalez Lopez",
        "email": "maria.gonzalez@instituto.edu.ve",
        "password": "una-contrasenia-segura-2026",
        "document_type": "V",
        "document_number": "12345678",
        "gender": "female",
        "position": "Director"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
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
    assert!(json["user_id"].is_string());
    assert!(json["employee_id"].is_string());
    assert!(json["person_id"].is_string());
    assert_eq!(json["email"], "maria.gonzalez@instituto.edu.ve");
}

// AC-2: un segundo bootstrap responde 409 bootstrap_done.
#[tokio::test]
async fn bootstrap_should_return_409_when_user_already_exists() {
    let app = spawn_app(ConfigOverrides::default()).await;
    common::bootstrap_and_login(&app.router, "admin@test.edu", "una-contrasenia-segura-2026").await;

    let body = json!({
        "first_names": "Otro",
        "last_names": "Usuario",
        "email": "otro@test.edu",
        "password": "una-contrasenia-segura-2026"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "bootstrap_done");
}

// AC-3: login exitoso devuelve un token y el rol.
#[tokio::test]
async fn login_should_return_token_and_role_when_credentials_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({
        "email": "director@test.edu",
        "password": "una-contrasenia-segura-2026"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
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
    assert!(json["token"].is_string());
    assert!(json["expires_at"].is_string());
    assert_eq!(json["role"], "director");
    assert!(json["employee_id"].is_string());
}

// AC-4: credenciales incorrectas responde 401 invalid_credentials sin distinguir
// usuario inexistente de password errónea.
#[tokio::test]
async fn login_should_return_401_when_password_wrong() {
    let app = spawn_app(ConfigOverrides::default()).await;
    common::bootstrap_and_login(&app.router, "user@test.edu", "una-contrasenia-segura-2026").await;

    let body = json!({
        "email": "user@test.edu",
        "password": "password-incorrecta-12345"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "invalid_credentials");
}

#[tokio::test]
async fn login_should_return_401_when_user_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let body = json!({
        "email": "noexist@test.edu",
        "password": "una-contrasenia-segura-2026"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "invalid_credentials");
}

// AC-5: password menor a 8 caracteres responde 400 validation_error.
#[tokio::test]
async fn bootstrap_should_return_400_when_password_too_short() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let body = json!({
        "first_names": "Maria",
        "last_names": "Gonzalez",
        "email": "short@test.edu",
        "password": "sevench"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "validation_error");
}

// AC-5b: password de exactamente 8 caracteres cumple el mínimo y responde 201.
#[tokio::test]
async fn bootstrap_should_return_201_when_password_has_8_characters() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let body = json!({
        "first_names": "Maria",
        "last_names": "Gonzalez",
        "email": "min-len@test.edu",
        "password": "12345678"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CREATED);
}

// AC-6: bootstrap con BOOTSTRAP_TOKEN configurado exige el header.
#[tokio::test]
async fn bootstrap_should_return_404_when_token_configured_but_missing() {
    let app = spawn_app(ConfigOverrides {
        bootstrap_token: Some("secret-bootstrap-token".into()),
    })
    .await;

    let body = json!({
        "first_names": "Maria",
        "last_names": "Gonzalez",
        "email": "token@test.edu",
        "password": "una-contrasenia-segura-2026"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "not_found");
}

// AC-7: bootstrap con token correcto responde 201.
#[tokio::test]
async fn bootstrap_should_return_201_when_token_matches() {
    let app = spawn_app(ConfigOverrides {
        bootstrap_token: Some("secret-bootstrap-token".into()),
    })
    .await;

    let body = json!({
        "first_names": "Maria",
        "last_names": "Gonzalez",
        "email": "token-ok@test.edu",
        "password": "una-contrasenia-segura-2026"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .header("X-Bootstrap-Token", "secret-bootstrap-token")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CREATED);
}

// AC-8: sin BOOTSTRAP_TOKEN, el bootstrap remoto sigue disponible (404 solo aplica
// cuando hay token configurado).
#[tokio::test]
async fn bootstrap_should_return_201_when_no_token_configured() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let body = json!({
        "first_names": "Maria",
        "last_names": "Gonzalez",
        "email": "notoken@test.edu",
        "password": "una-contrasenia-segura-2026"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CREATED);
}

// ── Case-insensitive email regression tests ──────────────────────────────────

// AC-X: login exitoso con email en mayúsculas cuando se registró en minúsculas.
#[tokio::test]
async fn login_should_succeed_when_email_uppercase_after_lowercase_registration() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let email_lowercase = "alice@test.edu";
    let password = "una-contrasenia-segura-2026";

    common::bootstrap_and_login(&app.router, email_lowercase, password).await;

    let body = json!({
        "email": "ALICE@TEST.EDU",
        "password": password
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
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
    assert!(json["token"].is_string());
    assert_eq!(json["role"], "director");
}

// AC-X: login exitoso con email en minúsculas cuando se registró en mayúsculas.
#[tokio::test]
async fn login_should_succeed_when_email_lowercase_after_uppercase_registration() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let email_uppercase = "BOB@TEST.EDU";
    let password = "una-contrasenia-segura-2026";

    common::bootstrap_and_login(&app.router, email_uppercase, password).await;

    let body = json!({
        "email": "bob@test.edu",
        "password": password
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
}
