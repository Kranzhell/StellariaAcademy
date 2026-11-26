use axum::body::Bytes;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::{
        employees as employee_entity,
        sea_orm_active_enums::{EmployeeType, UserStatus},
    },
    users::{self, RegisterParams},
};

use crate::common::TestApp;

use super::prepare_data;

#[tokio::test]
async fn can_login_and_read_current_user() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    let (auth_key, auth_value) = prepare_data::auth_header(&login.token);
    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(auth_key, auth_value)
        .await;

    assert_eq!(response.status_code(), 200, "current should succeed");

    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["email"], prepare_data::USER_EMAIL);
    assert_eq!(body["username"], prepare_data::USER_USERNAME);
    assert_eq!(body["role"], "director");
    assert_eq!(body["user_id"], login.user.id.to_string());
    assert_eq!(
        body["employee_id"].as_str().expect("employee_id"),
        login
            .user
            .employee_id
            .expect("bootstrap links employee_id")
            .to_string()
    );
}

#[tokio::test]
async fn login_with_invalid_password_is_rejected() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": prepare_data::USER_EMAIL,
            "password": "wrong-password"
        }))
        .await;

    assert_eq!(response.status_code(), 401);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "invalid_credentials");
}

#[tokio::test]
async fn login_with_unknown_email_is_rejected() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": "nobody@stellaria.local",
            "password": "password123"
        }))
        .await;

    assert_eq!(response.status_code(), 401);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "invalid_credentials");
}

#[tokio::test]
async fn can_recover_password() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    let forgot_response = app
        .server
        .post("/api/v1/auth/forgot")
        .json(&serde_json::json!({ "email": prepare_data::USER_EMAIL }))
        .await;
    assert_eq!(forgot_response.status_code(), 200);

    let user = users::Model::find_by_email(&app.app_context.db, prepare_data::USER_EMAIL)
        .await
        .expect("user should exist");
    assert!(user.reset_token.is_some(), "reset token should be set");
    assert!(user.reset_sent_at.is_some(), "reset sent_at should be set");

    let deliveries = app
        .app_context
        .mailer
        .as_ref()
        .expect("mailer must be configured in tests")
        .deliveries();
    assert_eq!(deliveries.count, 1, "one email should be sent");

    let new_password = "new-password-123";
    let reset_response = app
        .server
        .post("/api/v1/auth/reset")
        .json(&serde_json::json!({
            "token": user.reset_token,
            "password": new_password
        }))
        .await;
    assert_eq!(reset_response.status_code(), 200);

    let reloaded = users::Model::find_by_email(&app.app_context.db, prepare_data::USER_EMAIL)
        .await
        .expect("user should exist");
    assert!(
        reloaded.reset_token.is_none(),
        "reset token must be cleared"
    );
    assert!(reloaded.verify_password(new_password));

    let relogin = app
        .server
        .post("/api/v1/auth/login")
        .json(&serde_json::json!({
            "identifier": prepare_data::USER_EMAIL,
            "password": new_password
        }))
        .await;
    assert_eq!(relogin.status_code(), 200);
}

#[tokio::test]
async fn reset_rejects_short_password() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    app.server
        .post("/api/v1/auth/forgot")
        .json(&serde_json::json!({ "email": prepare_data::USER_EMAIL }))
        .await;

    let user = users::Model::find_by_email(&app.app_context.db, prepare_data::USER_EMAIL)
        .await
        .expect("user should exist");

    let response = app
        .server
        .post("/api/v1/auth/reset")
        .json(&serde_json::json!({
            "token": user.reset_token,
            "password": "short"
        }))
        .await;

    assert_eq!(response.status_code(), 400);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "validation_error");
}

#[tokio::test]
async fn current_requires_a_token() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/api/v1/auth/current").await;
    assert_eq!(response.status_code(), 401);
}

#[tokio::test]
async fn current_rejects_invalid_token() {
    let app = TestApp::spawn().await;

    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(
            axum::http::HeaderName::from_static("authorization"),
            axum::http::HeaderValue::from_static("Bearer not-a-jwt"),
        )
        .await;
    assert_eq!(response.status_code(), 401);
}

// --- Contexto público del asistente de configuración -----------------------

const PNG_1X1: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

fn multipart_logo(bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        b"--STLR_BOUNDARY\r\nContent-Disposition: form-data; name=\"file\"; filename=\"logo.png\"\r\nContent-Type: image/png\r\n\r\n",
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n--STLR_BOUNDARY--\r\n");
    body
}

#[tokio::test]
async fn public_context_of_a_fresh_app_reports_setup_available() {
    let app = TestApp::spawn().await;

    let response = app.server.get("/api/v1/auth/public-context").await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");

    assert_eq!(body["initialized"], false);
    // config/test.yaml usa mailer stub: nunca se reporta SMTP como configurado.
    assert_eq!(body["smtp_configured"], false);
    // El encabezado neutral sembrado no tiene nombre, pero el campo se expone.
    assert!(body.get("school_name").is_some());
    assert!(body["school_name"].is_null());
    assert!(body["logo_etag"].is_null());
    assert!(body["logo_url"].is_null());
    assert_eq!(body["setup_available"], true);
}

#[tokio::test]
async fn public_context_closes_setup_once_bootstrap_ran() {
    let app = TestApp::spawn().await;
    let _ = prepare_data::init_user_login(&app).await;

    let response = app.server.get("/api/v1/auth/public-context").await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");

    assert_eq!(body["initialized"], true);
    assert_eq!(body["setup_available"], false);
}

#[tokio::test]
async fn public_logo_is_404_without_logo_and_cached_with_etag_when_set() {
    let app = TestApp::spawn().await;

    let missing = app.server.get("/api/v1/auth/public-logo").await;
    assert_eq!(missing.status_code(), 404);
    let body: Value = serde_json::from_str(&missing.text()).expect("valid JSON body");
    assert_eq!(body["error"], "not_found");

    let director = prepare_data::init_user_login(&app).await.token;
    let (key, value) = prepare_data::auth_header(&director);
    let upload = app
        .server
        .put("/api/v1/school-profile/logo")
        .add_header(key, value)
        .content_type("multipart/form-data; boundary=STLR_BOUNDARY")
        .bytes(Bytes::from(multipart_logo(&PNG_1X1)))
        .await;
    assert_eq!(upload.status_code(), 200, "{}", upload.text());

    // Sin token: el logo público es legible y usa caché pública.
    let logo = app.server.get("/api/v1/auth/public-logo").await;
    assert_eq!(logo.status_code(), 200, "{}", logo.text());
    assert_eq!(logo.content_type(), "image/png");
    assert_eq!(logo.as_bytes().as_ref(), PNG_1X1);
    assert_eq!(
        logo.header("cache-control")
            .to_str()
            .expect("cache-control ASCII"),
        "public, max-age=86400, must-revalidate"
    );
    let etag = logo
        .header("etag")
        .to_str()
        .expect("etag ASCII")
        .to_string();
    assert!(etag.starts_with("\"sp-"));

    let conditional = app
        .server
        .get("/api/v1/auth/public-logo")
        .add_header("if-none-match", etag.clone())
        .await;
    assert_eq!(conditional.status_code(), 304);
    assert!(conditional.as_bytes().is_empty());

    // El contexto público anuncia el logo y su ETag sin devolver los bytes.
    let context = app.server.get("/api/v1/auth/public-context").await;
    let body: Value = serde_json::from_str(&context.text()).expect("valid JSON body");
    assert_eq!(body["logo_url"], "/api/v1/auth/public-logo");
    assert_eq!(body["logo_etag"], etag);
}

#[tokio::test]
async fn bootstrap_is_forbidden_when_disabled() {
    let app = TestApp::spawn_with_settings(json!({ "bootstrap_enabled": false })).await;

    let response = app
        .server
        .post("/api/v1/auth/bootstrap")
        .json(&json!({
            "username": "director_test",
            "email": prepare_data::USER_EMAIL,
            "password": prepare_data::USER_PASSWORD,
            "first_names": "Director",
            "last_names": "Prueba",
        }))
        .await;
    assert_eq!(response.status_code(), 403, "{}", response.text());
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["error"], "bootstrap_disabled");

    // Sin alta: el contexto público lo refleja aunque initialized sea false.
    let context = app.server.get("/api/v1/auth/public-context").await;
    let body: Value = serde_json::from_str(&context.text()).expect("valid JSON body");
    assert_eq!(body["initialized"], false);
    assert_eq!(body["setup_available"], false);
}

// --- Cambio de contraseña propio (Bloque 4A) -------------------------------

async fn change_password(app: &TestApp, token: &str, current: &str, new: &str) -> (u16, Value) {
    let (key, value) = prepare_data::auth_header(token);
    let response = app
        .server
        .post("/api/v1/auth/change-password")
        .add_header(key, value)
        .json(&json!({ "current_password": current, "new_password": new }))
        .await;
    let status = response.status_code().into();
    (
        status,
        serde_json::from_str(&response.text()).expect("valid JSON body"),
    )
}

#[tokio::test]
async fn change_password_rehashes_and_does_not_invalidate_the_jwt() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    let (status, body) = change_password(
        &app,
        &login.token,
        prepare_data::USER_PASSWORD,
        "nueva-clave-456",
    )
    .await;
    assert_eq!(status, 200, "{body}");

    // La contraseña nueva autentica; la antigua deja de hacerlo.
    let relogin = prepare_data::login(&app, prepare_data::USER_EMAIL, "nueva-clave-456").await;
    assert!(!relogin.token.is_empty());
    let old = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({
            "identifier": prepare_data::USER_EMAIL,
            "password": prepare_data::USER_PASSWORD
        }))
        .await;
    assert_eq!(old.status_code(), 401);

    // El JWT emitido antes del cambio sigue siendo válido.
    let (key, value) = prepare_data::auth_header(&login.token);
    let current = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key, value)
        .await;
    assert_eq!(current.status_code(), 200);
}

#[tokio::test]
async fn change_password_with_wrong_current_is_400_not_401() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    let (status, body) =
        change_password(&app, &login.token, "clave-incorrecta", "nueva-clave-456").await;
    assert_eq!(
        status, 400,
        "un 401 cerraría la sesión en el frontend: {body}"
    );
    assert_eq!(body["error"], "invalid_current_password");

    // La contraseña original sigue vigente.
    let still =
        prepare_data::login(&app, prepare_data::USER_EMAIL, prepare_data::USER_PASSWORD).await;
    assert!(!still.token.is_empty());
}

#[tokio::test]
async fn change_password_rejects_same_and_short_new_password() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    let (status, body) = change_password(
        &app,
        &login.token,
        prepare_data::USER_PASSWORD,
        prepare_data::USER_PASSWORD,
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"], "password_not_changed");

    let (status, body) =
        change_password(&app, &login.token, prepare_data::USER_PASSWORD, "corta").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"], "validation_error");
}

#[tokio::test]
async fn current_exposes_the_real_legal_and_job_profile() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    let (key, value) = prepare_data::auth_header(&login.token);
    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200);
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["first_names"], "Director");
    assert_eq!(body["last_names"], "Prueba");
    assert_eq!(body["employee_type"], "director");
    assert!(body["document_type"].is_null());
    assert!(body["document_number"].is_null());
    assert!(body["specialty"].is_null());

    // Un docente con persona documentada, cargo y especialidad reales.
    let (director_key, director_value) = prepare_data::auth_header(&login.token);
    let created = app
        .server
        .post("/api/v1/employees/full")
        .add_header(director_key, director_value)
        .json(&json!({
            "employee": {
                "person_id": null,
                "person": {
                    "first_names": "Ana",
                    "last_names": "Especialista",
                    "document_type": "V",
                    "document_number": "V-14.820.310"
                },
                "employee_code": "EMP-ESP-CURRENT",
                "employee_type": "teacher",
                "position": "Docente de aula",
                "specialty": "Matemática",
                "hired_on": null
            },
            "account": {
                "username": "esp.current",
                "email": "esp.current@test.edu"
            }
        }))
        .await;
    assert_eq!(created.status_code(), 201, "{}", created.text());
    let created_body: Value = serde_json::from_str(&created.text()).expect("valid JSON body");
    let temporary = created_body["temporary_password"]
        .as_str()
        .expect("temporary password")
        .to_string();
    assert!(
        temporary.len() == 12
            && temporary
                .chars()
                .all(|c| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | '1' | 'I' | 'l')),
        "formato inválido de clave temporal: {temporary}"
    );

    let teacher = prepare_data::login(&app, "esp.current@test.edu", &temporary).await;
    let (key, value) = prepare_data::auth_header(&teacher.token);
    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    let body: Value = serde_json::from_str(&response.text()).expect("valid JSON body");
    assert_eq!(body["must_change_password"], true);
    assert_eq!(body["first_names"], "Ana");
    assert_eq!(body["last_names"], "Especialista");
    assert_eq!(body["document_type"], "V");
    assert_eq!(body["document_number"], "14820310");
    assert_eq!(body["employee_type"], "teacher");
    assert_eq!(body["position"], "Docente de aula");
    assert_eq!(body["specialty"], "Matemática");
}

// --- Bloqueo por cambio de contraseña pendiente (Etapa 14) -----------------

#[tokio::test]
async fn password_change_required_allows_only_whitelisted_routes() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;

    // Se fuerza el flag directamente para probar el gate con un JWT ya emitido:
    // si el flag viviera en el token, este escenario no lo detectaría.
    let mut active: users::ActiveModel = login.user.into();
    active.must_change_password = ActiveValue::Set(true);
    active
        .update(&app.app_context.db)
        .await
        .expect("flag update");
    let (key, value) = prepare_data::auth_header(&login.token);

    let current = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(current.status_code(), 200, "{}", current.text());
    let current_body: Value = serde_json::from_str(&current.text()).expect("valid JSON body");
    assert_eq!(current_body["must_change_password"], true);

    let protected = app
        .server
        .get("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(protected.status_code(), 403, "{}", protected.text());
    let error: Value = serde_json::from_str(&protected.text()).expect("valid JSON body");
    assert_eq!(error["error"], "password_change_required");
    // El contrato de errores es `error`, nunca `code`: el interceptor de la SPA
    // depende de esta clave exacta.
    assert!(error.get("code").is_none());

    let (status, body) = change_password(
        &app,
        &login.token,
        prepare_data::USER_PASSWORD,
        "clave-definitiva-456",
    )
    .await;
    assert_eq!(status, 200, "{body}");

    let protected = app.server.get("/api/v1/users").add_header(key, value).await;
    assert_eq!(protected.status_code(), 200, "{}", protected.text());
}

#[tokio::test]
async fn login_rate_limits_failures_and_recovers_after_the_window() {
    use std::time::Duration;

    let app = TestApp::spawn_with_settings(json!({
        "bootstrap_enabled": true,
        "login_attempt_limit": 2,
        "login_ip_attempt_limit": 0,
        "login_window_secs": 1
    }))
    .await;
    prepare_data::bootstrap(
        &app,
        prepare_data::USER_USERNAME,
        prepare_data::USER_EMAIL,
        prepare_data::USER_PASSWORD,
    )
    .await;

    async fn attempt(app: &TestApp, password: &str) -> (u16, Value) {
        let response = app
            .server
            .post("/api/v1/auth/login")
            .json(&json!({
                "identifier": prepare_data::USER_EMAIL,
                "password": password
            }))
            .await;
        let status = response.status_code().as_u16();
        (
            status,
            serde_json::from_str(&response.text()).expect("JSON de error"),
        )
    }

    for _ in 0..2 {
        let (status, _) = attempt(&app, "clave-erronea").await;
        assert_eq!(status, 401);
    }

    let (status, body) = attempt(&app, "clave-erronea").await;
    assert_eq!(status, 429, "{body}");
    assert_eq!(body["error"], "too_many_requests");

    // Ni siquiera la credencial correcta atraviesa la ventana activa.
    let (status, _) = attempt(&app, prepare_data::USER_PASSWORD).await;
    assert_eq!(status, 429);

    tokio::time::sleep(Duration::from_millis(1_200)).await;
    let (status, _) = attempt(&app, prepare_data::USER_PASSWORD).await;
    assert_eq!(status, 200, "la ventana expiró y el login debe recuperarse");

    // El éxito limpió el contador: un fallo suelto ya no basta para bloquear.
    let (status, _) = attempt(&app, "clave-erronea").await;
    assert_eq!(status, 401);
    let (status, _) = attempt(&app, prepare_data::USER_PASSWORD).await;
    assert_eq!(
        status, 200,
        "un login correcto reinicia el contador de la cuenta"
    );
}

#[tokio::test]
async fn a_role_downgrade_is_honoured_by_an_existing_token() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;
    let employee_id = login
        .user
        .employee_id
        .expect("bootstrap vincula el empleado");
    let employee = employee_entity::Entity::find_by_id(employee_id)
        .one(&app.app_context.db)
        .await
        .expect("empleado del director")
        .expect("empleado existe");
    let mut active: employee_entity::ActiveModel = employee.into();
    active.employee_type = ActiveValue::Set(EmployeeType::Teacher);
    active
        .update(&app.app_context.db)
        .await
        .expect("cambio de rol");

    let (key, value) = prepare_data::auth_header(&login.token);
    let forbidden = app
        .server
        .get("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(forbidden.status_code(), 403, "{}", forbidden.text());

    let current = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key, value)
        .await;
    assert_eq!(current.status_code(), 200, "{}", current.text());
    let body: Value = serde_json::from_str(&current.text()).expect("JSON válido");
    assert_eq!(body["role"], "teacher", "el rol se resuelve vivo desde BD");
}

#[tokio::test]
async fn a_blocked_account_cannot_keep_using_its_token() {
    let app = TestApp::spawn().await;
    let login = prepare_data::init_user_login(&app).await;
    let mut active: users::ActiveModel = login.user.into();
    active.status = ActiveValue::Set(UserStatus::Blocked);
    active
        .update(&app.app_context.db)
        .await
        .expect("bloqueo de la cuenta");

    let (key, value) = prepare_data::auth_header(&login.token);
    let response = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 403, "{}", response.text());
    let body: Value = serde_json::from_str(&response.text()).expect("JSON válido");
    assert_eq!(body["error"], "inactive_user");
}

#[tokio::test]
async fn a_user_without_employee_cannot_login() {
    let app = TestApp::spawn().await;
    users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: "huerfano".to_owned(),
            email: "huerfano@test.edu".to_owned(),
            password: prepare_data::USER_PASSWORD.to_owned(),
        },
    )
    .await
    .expect("cuenta sin empleado");

    let response = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({
            "identifier": "huerfano@test.edu",
            "password": prepare_data::USER_PASSWORD
        }))
        .await;
    assert_eq!(response.status_code(), 401, "{}", response.text());
    let body: Value = serde_json::from_str(&response.text()).expect("JSON válido");
    assert_eq!(body["error"], "invalid_token", "fail-closed sin empleado");
}
