//! Tests HTTP de la identidad del plantel (Etapa 12): singleton sembrado,
//! permiso exclusivo de la Dirección, validación real de imagen y caché ETag.

use axum::body::Bytes;
use axum::http::{HeaderName, HeaderValue};
use serde_json::{Value, json};

use crate::common::TestApp;

use super::prepare_data;

const PNG_1X1: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

fn body_json(text: &str) -> Value {
    serde_json::from_str(text).expect("respuesta JSON válida")
}

fn error_code(text: &str) -> String {
    body_json(text)["error"]
        .as_str()
        .expect("código de error")
        .to_string()
}

fn header(token: &str) -> (HeaderName, HeaderValue) {
    prepare_data::auth_header(token)
}

async fn director_token(app: &TestApp) -> String {
    prepare_data::init_user_login(app).await.token
}

/// Crea un empleado de un rol y su cuenta, y devuelve el token de sesión.
async fn role_token(app: &TestApp, director: &str, employee_type: &str, suffix: &str) -> String {
    let (key, value) = header(director);
    let employee = app
        .server
        .post("/api/v1/employees")
        .add_header(key.clone(), value.clone())
        .json(&json!({
            "person": { "first_names": "Perfil", "last_names": employee_type },
            "employee_type": employee_type
        }))
        .await;
    assert_eq!(employee.status_code(), 201, "{}", employee.text());
    let employee_id = body_json(&employee.text())["id"]
        .as_str()
        .expect("employee id")
        .to_string();

    let email = format!("{suffix}@test.edu");
    let user = app
        .server
        .post("/api/v1/users")
        .add_header(key, value)
        .json(&json!({
            "employee_id": employee_id,
            "username": suffix,
            "email": email
        }))
        .await;
    assert_eq!(user.status_code(), 201, "{}", user.text());
    let temporary = body_json(&user.text())["temporary_password"]
        .as_str()
        .expect("temporary password")
        .to_string();

    let first_login = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": email, "password": temporary }))
        .await;
    assert_eq!(first_login.status_code(), 200, "{}", first_login.text());
    let first_token = body_json(&first_login.text())["token"]
        .as_str()
        .expect("token")
        .to_string();

    // Se completa el cambio obligatorio para que el token sirva en el resto
    // de la API (los permisos RBAC se comprueban sin el bloqueo de clave).
    let (first_key, first_value) = header(&first_token);
    let change = app
        .server
        .post("/api/v1/auth/change-password")
        .add_header(first_key, first_value)
        .json(&json!({
            "current_password": temporary,
            "new_password": "password123"
        }))
        .await;
    assert_eq!(change.status_code(), 200, "{}", change.text());

    let login = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": email, "password": "password123" }))
        .await;
    assert_eq!(login.status_code(), 200, "{}", login.text());
    body_json(&login.text())["token"]
        .as_str()
        .expect("token")
        .to_string()
}

fn multipart_logo(bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        b"--STLR_BOUNDARY\r\nContent-Disposition: form-data; name=\"file\"; filename=\"logo.png\"\r\nContent-Type: image/png\r\n\r\n",
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n--STLR_BOUNDARY--\r\n");
    body
}

async fn upload_logo(app: &TestApp, token: &str, bytes: &[u8]) -> (u16, String) {
    let (key, value) = header(token);
    let response = app
        .server
        .put("/api/v1/school-profile/logo")
        .add_header(key, value)
        .content_type("multipart/form-data; boundary=STLR_BOUNDARY")
        .bytes(Bytes::from(multipart_logo(bytes)))
        .await;
    (response.status_code().as_u16(), response.text())
}

#[tokio::test]
async fn profile_is_seeded_and_any_authenticated_user_can_read_it() {
    let app = TestApp::spawn().await;
    let director = director_token(&app).await;
    let teacher = role_token(&app, &director, "teacher", "docenteperfil").await;

    let (key, value) = header(&teacher);
    let response = app
        .server
        .get("/api/v1/school-profile")
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    let body = body_json(&response.text());
    assert_eq!(body["country_header"], "República Bolivariana de Venezuela");
    assert_eq!(
        body["ministry_header"],
        "Inscrita en el Ministerio del Poder Popular para la Educación"
    );
    assert!(body["school_name"].is_null());
    assert_eq!(body["has_logo"], false);
    assert!(body["updated_at"].is_string());
    assert!(body.get("logo_bytes").is_none());
}

#[tokio::test]
async fn director_updates_texts_with_trim_and_normalization() {
    let app = TestApp::spawn().await;
    let director = director_token(&app).await;
    let (key, value) = header(&director);
    let response = app
        .server
        .patch("/api/v1/school-profile")
        .add_header(key, value)
        .json(&json!({
            "school_name": "  Escuela Demo  ",
            "tax_id": " RIF. J-302629969 ",
            "dea_code": "   ",
            "location": "Caracas"
        }))
        .await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    let body = body_json(&response.text());
    assert_eq!(body["school_name"], "Escuela Demo");
    assert_eq!(body["tax_id"], "J-302629969");
    assert!(body["dea_code"].is_null());
    assert_eq!(body["location"], "Caracas");

    // Opcional vacío y obligatorio vacío: comportamiento distinto.
    let (key, value) = header(&director);
    let invalid = app
        .server
        .patch("/api/v1/school-profile")
        .add_header(key, value)
        .json(&json!({ "country_header": "   " }))
        .await;
    assert_eq!(invalid.status_code(), 400);
    assert_eq!(error_code(&invalid.text()), "validation_error");
}

#[tokio::test]
async fn only_director_can_manage_school_profile() {
    let app = TestApp::spawn().await;
    let director = director_token(&app).await;
    for (employee_type, suffix) in [
        ("coordinator", "coordinadorperfil"),
        ("administrative", "administrativoperfil"),
        ("teacher", "docenteperfil2"),
    ] {
        let token = role_token(&app, &director, employee_type, suffix).await;
        let (key, value) = header(&token);
        let patch = app
            .server
            .patch("/api/v1/school-profile")
            .add_header(key.clone(), value.clone())
            .json(&json!({ "school_name": "No permitido" }))
            .await;
        assert_eq!(patch.status_code(), 403, "{employee_type}");
        assert_eq!(error_code(&patch.text()), "forbidden");

        let upload = upload_logo(&app, &token, &PNG_1X1).await;
        assert_eq!(upload.0, 403, "{employee_type}");
    }
}

#[tokio::test]
async fn logo_upload_validates_real_image_and_etag_returns_304() {
    let app = TestApp::spawn().await;
    let director = director_token(&app).await;

    let uploaded = upload_logo(&app, &director, &PNG_1X1).await;
    assert_eq!(uploaded.0, 200, "{}", uploaded.1);
    assert_eq!(body_json(&uploaded.1)["has_logo"], true);

    let (key, value) = header(&director);
    let logo = app
        .server
        .get("/api/v1/school-profile/logo")
        .add_header(key, value)
        .await;
    assert_eq!(logo.status_code(), 200);
    assert_eq!(logo.content_type(), "image/png");
    assert_eq!(logo.as_bytes().as_ref(), PNG_1X1);
    let etag = logo
        .header("etag")
        .to_str()
        .expect("ETag ASCII")
        .to_string();
    assert!(etag.starts_with("\"sp-"));
    assert_eq!(
        logo.header("cache-control")
            .to_str()
            .expect("cache-control"),
        "private, must-revalidate"
    );

    let (key, value) = header(&director);
    let conditional = app
        .server
        .get("/api/v1/school-profile/logo")
        .add_header(key, value)
        .add_header("if-none-match", etag.clone())
        .await;
    assert_eq!(conditional.status_code(), 304);
    assert!(conditional.as_bytes().is_empty());

    let (key, value) = header(&director);
    let stale = app
        .server
        .get("/api/v1/school-profile/logo")
        .add_header(key, value)
        .add_header("if-none-match", "\"sp-stale\"")
        .await;
    assert_eq!(stale.status_code(), 200);

    // SVG y PNG truncado se rechazan antes de persistir.
    let svg = upload_logo(
        &app,
        &director,
        b"<svg xmlns='http://www.w3.org/2000/svg'/>",
    )
    .await;
    assert_eq!(svg.0, 400);
    assert_eq!(error_code(&svg.1), "validation_error");
    let truncated = upload_logo(&app, &director, &PNG_1X1[..40]).await;
    assert_eq!(truncated.0, 400);
    let oversized = upload_logo(&app, &director, &vec![0_u8; 1_000_001]).await;
    assert_eq!(oversized.0, 400);

    // El logo válido anterior sigue disponible: los rechazos no lo borraron.
    let (key, value) = header(&director);
    let still_there = app
        .server
        .get("/api/v1/school-profile/logo")
        .add_header(key, value)
        .await;
    assert_eq!(still_there.status_code(), 200);

    let (key, value) = header(&director);
    let deleted = app
        .server
        .delete("/api/v1/school-profile/logo")
        .add_header(key, value)
        .await;
    assert_eq!(deleted.status_code(), 200);
    assert_eq!(body_json(&deleted.text())["has_logo"], false);

    let (key, value) = header(&director);
    let missing = app
        .server
        .get("/api/v1/school-profile/logo")
        .add_header(key, value)
        .await;
    assert_eq!(missing.status_code(), 404);
    assert_eq!(error_code(&missing.text()), "not_found");
}
