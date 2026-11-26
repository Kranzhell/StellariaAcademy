//! Tests HTTP de administración de cuentas de usuario (`/api/v1/users`).
//!
//! Cubren el alta de la cuenta de un empleado existente (Journey 12.5), la
//! normalización/validación de credenciales, los conflictos de unicidad, el
//! reset administrativo de contraseña y el gating RBAC.

use axum::http::{HeaderName, HeaderValue};
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait};
use serde_json::{Value, json};
use stellaria_core::models::{
    _entities::sea_orm_active_enums::UserStatus,
    users::{self, RegisterParams},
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

fn header(token: &str) -> (HeaderName, HeaderValue) {
    prepare_data::auth_header(token)
}

async fn director_session(app: &TestApp) -> (String, HeaderName, HeaderValue) {
    let login = prepare_data::init_user_login(app).await;
    let (key, value) = header(&login.token);
    (login.token, key, value)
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

async fn create_user(app: &TestApp, token: &str, payload: Value) -> Value {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/users")
        .add_header(key, value)
        .json(&payload)
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create user failed ({status}): {body}");
    serde_json::from_str(&body).expect("user response should be valid JSON")
}

async fn get_users(
    app: &TestApp,
    path: &str,
    key: &HeaderName,
    value: &HeaderValue,
) -> (u16, Value) {
    let response = app
        .server
        .get(path)
        .add_header(key.clone(), value.clone())
        .await;
    let status = response.status_code().as_u16();
    let text = response.text();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn set_status(app: &TestApp, user_id: &str, status: UserStatus) {
    let id: uuid::Uuid = user_id.parse().expect("valid user uuid");
    let user = users::Entity::find_by_id(id)
        .one(&app.app_context.db)
        .await
        .expect("user lookup")
        .expect("user exists");
    let mut active: users::ActiveModel = user.into();
    active.status = ActiveValue::Set(status);
    active
        .update(&app.app_context.db)
        .await
        .expect("status update");
}

/// Contraseña final usada por los tests tras completar el cambio obligatorio.
const ACTIVATED_PASSWORD: &str = "clave-activada-123";

fn user_payload(employee_id: &str, username: &str, email: &str) -> Value {
    json!({
        "employee_id": employee_id,
        "username": username,
        "email": email,
    })
}

/// Extrae y valida el formato de la clave temporal devuelta una sola vez.
fn temporary_password(body: &Value) -> String {
    let password = body["temporary_password"]
        .as_str()
        .expect("temporary_password in response")
        .to_string();
    assert!(
        password.len() == 12
            && password
                .chars()
                .all(|c| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | '1' | 'I' | 'l')),
        "formato inválido de clave temporal: {password}"
    );
    password
}

/// Completa el cambio obligatorio con el JWT que se acaba de emitir.
async fn change_password(app: &TestApp, token: &str, current: &str, new: &str) -> u16 {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/auth/change-password")
        .add_header(key, value)
        .json(&json!({ "current_password": current, "new_password": new }))
        .await;
    response.status_code().as_u16()
}

/// Crea la cuenta, entra con la clave temporal y deja la cuenta activada.
async fn activate_account(app: &TestApp, identifier: &str, temporary: &str) {
    let login = prepare_data::login(app, identifier, temporary).await;
    assert_eq!(
        change_password(app, &login.token, temporary, ACTIVATED_PASSWORD).await,
        200
    );
}

#[tokio::test]
async fn create_user_links_an_employee_and_normalizes_credentials() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let employee = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "María", "last_names": "González" },
            "employee_type": "teacher",
            "employee_code": "DOC-100"
        }),
    )
    .await;
    let employee_id = employee["id"].as_str().expect("employee id");

    let created = create_user(
        &app,
        &token,
        user_payload(employee_id, "  Maria.Gonzalez ", "  Docente@Test.EDU "),
    )
    .await;

    assert_eq!(created["username"], "maria.gonzalez");
    assert_eq!(created["email"], "docente@test.edu");
    assert_eq!(created["status"], "active");
    assert_eq!(created["employee_id"], employee_id);
    assert!(created["created_at"].is_string());
    assert_eq!(created["must_change_password"], true);
    assert!(created.get("password_hash").is_none());
    let temporary = temporary_password(&created);
    activate_account(&app, "maria.gonzalez", &temporary).await;

    // El rol efectivo se deriva del empleado al iniciar sesión, ya con la
    // contraseña definitiva elegida por el usuario.
    let login = prepare_data::login(&app, "maria.gonzalez", ACTIVATED_PASSWORD).await;
    assert_eq!(login.user.email, "docente@test.edu");

    let users = app
        .server
        .get(&format!("/api/v1/users?employee_id={employee_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(users.status_code(), 200);
    let body = body_json(&users.text());
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["username"], "maria.gonzalez");
    assert_eq!(body["items"][0]["must_change_password"], false);
    // La clave temporal nunca se expone en el listado ni en el detalle.
    assert!(body["items"][0].get("temporary_password").is_none());
}

#[tokio::test]
async fn create_user_rejects_duplicates_invalid_payloads_and_missing_employee() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let first = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Uno" },
            "employee_type": "teacher"
        }),
    )
    .await;
    let second = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Beto", "last_names": "Dos" },
            "employee_type": "teacher"
        }),
    )
    .await;
    let third = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Carla", "last_names": "Tres" },
            "employee_type": "teacher"
        }),
    )
    .await;

    let first_id = first["id"].as_str().expect("first id");
    create_user(
        &app,
        &token,
        user_payload(first_id, "ana.uno", "ana@test.edu"),
    )
    .await;

    let duplicate_employee = app
        .server
        .post("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .json(&user_payload(first_id, "otra.cuenta", "otra@test.edu"))
        .await;
    assert_eq!(duplicate_employee.status_code(), 409);
    assert_eq!(
        error_code(&duplicate_employee.text()),
        "employee_already_has_user"
    );

    let duplicate_username = app
        .server
        .post("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .json(&user_payload(
            second["id"].as_str().expect("second id"),
            "ANA.UNO",
            "beto@test.edu",
        ))
        .await;
    assert_eq!(duplicate_username.status_code(), 409);
    assert_eq!(error_code(&duplicate_username.text()), "username_taken");

    let duplicate_email = app
        .server
        .post("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .json(&user_payload(
            third["id"].as_str().expect("third id"),
            "carla.tres",
            "ANA@test.edu",
        ))
        .await;
    assert_eq!(duplicate_email.status_code(), 409);
    assert_eq!(error_code(&duplicate_email.text()), "email_taken");

    let invalid_username = app
        .server
        .post("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .json(&user_payload(
            third["id"].as_str().expect("third id"),
            "1invalido",
            "carla@test.edu",
        ))
        .await;
    assert_eq!(invalid_username.status_code(), 400);
    assert_eq!(error_code(&invalid_username.text()), "validation_error");

    let invalid_email = app
        .server
        .post("/api/v1/users")
        .add_header(key.clone(), value.clone())
        .json(&user_payload(
            third["id"].as_str().expect("third id"),
            "carla.tres",
            "correo-invalido",
        ))
        .await;
    assert_eq!(invalid_email.status_code(), 400);
    assert_eq!(error_code(&invalid_email.text()), "validation_error");

    let missing_employee = app
        .server
        .post("/api/v1/users")
        .add_header(key, value)
        .json(&user_payload(
            &uuid::Uuid::new_v4().to_string(),
            "nadie.aqui",
            "nadie@test.edu",
        ))
        .await;
    assert_eq!(missing_employee.status_code(), 404);
    assert_eq!(error_code(&missing_employee.text()), "not_found");
}

#[tokio::test]
async fn reset_password_issues_a_temporary_password_and_locks_the_api() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let employee = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Rita", "last_names": "Reset" },
            "employee_type": "teacher"
        }),
    )
    .await;
    let user = create_user(
        &app,
        &token,
        user_payload(
            employee["id"].as_str().expect("employee id"),
            "rita.reset",
            "rita@test.edu",
        ),
    )
    .await;
    let user_id = user["user_id"].as_str().expect("user id");
    let initial_temporary = temporary_password(&user);
    activate_account(&app, "rita.reset", &initial_temporary).await;

    // El reset no recibe contraseña: el backend genera otra clave temporal.
    let reset = app
        .server
        .post(&format!("/api/v1/users/{user_id}/reset-password"))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(reset.status_code(), 200, "{}", reset.text());
    let reset_body = body_json(&reset.text());
    let temporary = temporary_password(&reset_body);
    assert_eq!(reset_body["must_change_password"], true);
    assert_ne!(temporary, initial_temporary);

    let old_password = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "rita.reset", "password": ACTIVATED_PASSWORD }))
        .await;
    assert_eq!(old_password.status_code(), 401);

    let login = app
        .server
        .post("/api/v1/auth/login")
        .json(&json!({ "identifier": "rita.reset", "password": temporary }))
        .await;
    assert_eq!(login.status_code(), 200);
    let login_body = body_json(&login.text());
    assert_eq!(login_body["must_change_password"], true);
    let jwt = login_body["token"].as_str().expect("token").to_string();
    let (user_key, user_value) = header(&jwt);

    // Whitelist exacta: current y change-password pasan, el resto no.
    let current = app
        .server
        .get("/api/v1/auth/current")
        .add_header(user_key.clone(), user_value.clone())
        .await;
    assert_eq!(current.status_code(), 200);
    let protected = app
        .server
        .get("/api/v1/users")
        .add_header(user_key.clone(), user_value.clone())
        .await;
    assert_eq!(protected.status_code(), 403, "{}", protected.text());
    assert_eq!(
        error_code(&protected.text()),
        "password_change_required",
        "{}",
        protected.text()
    );

    let changed = change_password(&app, &jwt, &temporary, ACTIVATED_PASSWORD).await;
    assert_eq!(changed, 200);

    // El MISMO JWT queda habilitado en cuanto se limpia el flag en BD.
    // Se usa una ruta legible por `teacher` para no confundir el 403 de RBAC
    // con el bloqueo de clave pendiente.
    let protected = app
        .server
        .get("/api/v1/school-profile")
        .add_header(user_key, user_value)
        .await;
    assert_eq!(protected.status_code(), 200, "{}", protected.text());

    // El administrador no puede resetearse a sí mismo y bloquearse.
    let current = app
        .server
        .get("/api/v1/auth/current")
        .add_header(key.clone(), value.clone())
        .await;
    let current_body = body_json(&current.text());
    let director_id = current_body["user_id"].as_str().expect("director id");
    let self_reset = app
        .server
        .post(&format!("/api/v1/users/{director_id}/reset-password"))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(self_reset.status_code(), 400, "{}", self_reset.text());
    assert_eq!(error_code(&self_reset.text()), "cannot_reset_own_password");

    let missing = app
        .server
        .post(&format!(
            "/api/v1/users/{}/reset-password",
            uuid::Uuid::new_v4()
        ))
        .add_header(key, value)
        .await;
    assert_eq!(missing.status_code(), 404);
}

#[tokio::test]
async fn list_users_paginates_and_get_user_requires_authentication() {
    let app = TestApp::spawn().await;

    let unauthorized = app.server.get("/api/v1/users").await;
    assert_eq!(unauthorized.status_code(), 401);

    let (_token, key, value) = director_session(&app).await;
    let response = app
        .server
        .get("/api/v1/users?page=1&page_size=1")
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(response.status_code(), 200);
    let body = body_json(&response.text());
    assert_eq!(body["page"], 1);
    assert_eq!(body["page_size"], 1);
    assert!(body["total_items"].as_u64().unwrap_or(0) >= 1);

    let user_id = body["items"][0]["user_id"]
        .as_str()
        .expect("user id")
        .to_string();
    let detail = app
        .server
        .get(&format!("/api/v1/users/{user_id}"))
        .add_header(key.clone(), value.clone())
        .await;
    assert_eq!(detail.status_code(), 200);
    assert_eq!(body_json(&detail.text())["user_id"], user_id);

    let missing = app
        .server
        .get(&format!("/api/v1/users/{}", uuid::Uuid::new_v4()))
        .add_header(key, value)
        .await;
    assert_eq!(missing.status_code(), 404);
    assert_eq!(error_code(&missing.text()), "not_found");
}

#[tokio::test]
async fn teacher_and_administrative_cannot_manage_users() {
    let app = TestApp::spawn().await;
    let (token, _key, _value) = director_session(&app).await;

    for (employee_type, username, email) in [
        ("teacher", "docente.usuarios", "docente.usuarios@test.edu"),
        (
            "administrative",
            "admin.usuarios",
            "admin.usuarios@test.edu",
        ),
    ] {
        let employee = create_employee(
            &app,
            &token,
            json!({
                "person": { "first_names": "Perfil", "last_names": employee_type },
                "employee_type": employee_type
            }),
        )
        .await;
        let created = create_user(
            &app,
            &token,
            user_payload(
                employee["id"].as_str().expect("employee id"),
                username,
                email,
            ),
        )
        .await;
        let temporary = temporary_password(&created);
        activate_account(&app, email, &temporary).await;

        let login = prepare_data::login(&app, email, ACTIVATED_PASSWORD).await;
        let role_token = login.token;
        let (role_key, role_value) = header(&role_token);

        let list = app
            .server
            .get("/api/v1/users")
            .add_header(role_key.clone(), role_value.clone())
            .await;
        assert_eq!(
            list.status_code(),
            403,
            "{employee_type} no debe leer usuarios"
        );

        let create = app
            .server
            .post("/api/v1/users")
            .add_header(role_key, role_value)
            .json(&user_payload(
                employee["id"].as_str().expect("employee id"),
                "otra.cuenta",
                "otra.cuenta@test.edu",
            ))
            .await;
        assert_eq!(
            create.status_code(),
            403,
            "{employee_type} no debe crear usuarios"
        );
    }
}

#[tokio::test]
async fn list_users_q_matches_username_email_and_employee_names_case_insensitively() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let maria = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "María", "last_names": "González" },
            "employee_type": "teacher"
        }),
    )
    .await;
    let pedro = create_employee(
        &app,
        &token,
        json!({
            "person": { "first_names": "Pedro", "last_names": "Pérez" },
            "employee_type": "coordinator"
        }),
    )
    .await;
    let maria_user = create_user(
        &app,
        &token,
        user_payload(
            maria["id"].as_str().expect("employee id"),
            "maria.gonzalez",
            "maria@test.edu",
        ),
    )
    .await;
    create_user(
        &app,
        &token,
        user_payload(
            pedro["id"].as_str().expect("employee id"),
            "pedro.perez",
            "pedro@test.edu",
        ),
    )
    .await;
    let maria_id = maria_user["user_id"].as_str().expect("user id");

    // El alias y el email se normalizan en minúsculas; la búsqueda ignora la
    // capitalización del usuario.
    for term in ["MaRiA.GoNzAlEz", "MARIA@TEST.EDU"] {
        let (status, body) =
            get_users(&app, &format!("/api/v1/users?q={term}"), &key, &value).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["total_items"], 1, "q={term}: {body}");
        assert_eq!(body["items"][0]["user_id"], maria_id);
        assert_eq!(body["items"][0]["employee_name"], "María González");
        assert_eq!(body["items"][0]["role"], "teacher");
    }

    // Nombre y apellido del empleado se buscan a través de employees→people.
    for term in ["mArIa", "GONZ", "pEdRo"] {
        let (status, body) =
            get_users(&app, &format!("/api/v1/users?q={term}"), &key, &value).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["total_items"], 1, "q={term}: {body}");
        assert_eq!(
            body["items"][0]["employee_id"].as_str(),
            if term == "pEdRo" {
                pedro["id"].as_str()
            } else {
                maria["id"].as_str()
            }
        );
    }

    // El detalle también expone nombre y rol del empleado.
    let (status, detail) =
        get_users(&app, &format!("/api/v1/users/{maria_id}"), &key, &value).await;
    assert_eq!(status, 200);
    assert_eq!(detail["employee_name"], "María González");
    assert_eq!(detail["role"], "teacher");
}

#[tokio::test]
async fn list_users_filters_by_status_and_rejects_invalid_values() {
    let app = TestApp::spawn().await;
    let (token, key, value) = director_session(&app).await;

    let mut accounts = Vec::new();
    for (name, status) in [
        ("inactiva", UserStatus::Inactive),
        ("bloqueada", UserStatus::Blocked),
    ] {
        let employee = create_employee(
            &app,
            &token,
            json!({
                "person": { "first_names": name, "last_names": "Estado" },
                "employee_type": "teacher"
            }),
        )
        .await;
        let user = create_user(
            &app,
            &token,
            user_payload(
                employee["id"].as_str().expect("employee id"),
                &format!("usuario.{name}"),
                &format!("{name}@test.edu"),
            ),
        )
        .await;
        let user_id = user["user_id"].as_str().expect("user id").to_string();
        set_status(&app, &user_id, status).await;
        accounts.push(user_id);
    }

    let (status, body) = get_users(&app, "/api/v1/users?status=inactive", &key, &value).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["user_id"], accounts[0]);

    let (status, body) = get_users(&app, "/api/v1/users?status=blocked", &key, &value).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total_items"], 1);
    assert_eq!(body["items"][0]["user_id"], accounts[1]);

    let (status, body) = get_users(&app, "/api/v1/users?status=active", &key, &value).await;
    assert_eq!(status, 200, "{body}");
    assert!(body["total_items"].as_u64().expect("total") >= 1);
    assert!(
        body["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|item| item["status"] == "active")
    );

    let (status, body) = get_users(&app, "/api/v1/users?status=bad", &key, &value).await;
    assert_eq!(status, 400);
    assert_eq!(error_code(&body.to_string()), "validation_error");
}

#[tokio::test]
async fn list_users_includes_accounts_without_an_employee() {
    let app = TestApp::spawn().await;
    let (_token, key, value) = director_session(&app).await;

    // Las cuentas creadas fuera del alta de empleados (bootstrap, por ejemplo)
    // tienen employee_id NULL y deben seguir apareciendo en el listado.
    let orphan = users::Model::create_with_password(
        &app.app_context.db,
        &RegisterParams {
            username: "sin.empleado".to_string(),
            email: "sin.empleado@test.edu".to_string(),
            password: "password123".to_string(),
        },
    )
    .await
    .expect("orphan user should be created");

    let (status, body) = get_users(
        &app,
        &format!("/api/v1/users?q={}", orphan.username),
        &key,
        &value,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total_items"], 1);
    let item = &body["items"][0];
    assert_eq!(item["user_id"], orphan.id.to_string());
    assert!(item["employee_id"].is_null());
    assert!(item["employee_name"].is_null());
    assert!(item["role"].is_null());
}
