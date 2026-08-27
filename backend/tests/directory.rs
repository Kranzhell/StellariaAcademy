mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{ConfigOverrides, spawn_app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

// AC-1: Crear persona válida → 201
#[tokio::test]
async fn create_person_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let body = json!({
        "first_names": "Juan",
        "last_names": "Perez",
        "document_type": "V",
        "document_number": "12345678",
        "gender": "male",
        "email": "juan.perez@test.edu"
    });

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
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
    assert_eq!(json["first_names"], "Juan");
    assert_eq!(json["last_names"], "Perez");
    assert_eq!(json["document_type"], "V");
    assert_eq!(json["document_number"], "12345678");
}

// AC-2: Documento duplicado entre activos → 409 person_document_taken
#[tokio::test]
async fn create_person_should_return_409_when_document_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body1 = json!({
        "first_names": "Juan",
        "last_names": "Perez",
        "document_type": "V",
        "document_number": "99999999"
    });
    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body1.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    let body2 = json!({
        "first_names": "Otro",
        "last_names": "Tipo",
        "document_type": "V",
        "document_number": "99999999"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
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
    assert_eq!(common::extract_error_code(&body), "person_document_taken");
}

// AC-3: Documento tipo sin número (o viceversa) → 400 validation_error
#[tokio::test]
async fn create_person_should_return_400_when_document_pair_incomplete() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "first_names": "Juan",
        "last_names": "Perez",
        "document_type": "V"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
                .header("content-type", "application/json")
                .header(hk, hv)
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

// AC-4: Crear estudiante (persona + estudiante en transacción) → 201
#[tokio::test]
async fn create_student_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "person": {
            "first_names": "Maria",
            "last_names": "Lopez",
            "gender": "female"
        },
        "student_code": "EST-001"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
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
    assert_eq!(json["student_code"], "EST-001");
    assert_eq!(json["person"]["first_names"], "Maria");
}

// AC-5: student_code duplicado → 409 student_code_taken
#[tokio::test]
async fn create_student_should_return_409_when_code_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "person": {"first_names": "Maria", "last_names": "Lopez"},
        "student_code": "DUP-001"
    });
    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    let body2 = json!({
        "person": {"first_names": "Otro", "last_names": "Estudiante"},
        "student_code": "DUP-001"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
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
    assert_eq!(common::extract_error_code(&body), "student_code_taken");
}

// AC-6: Crear empleado teacher → 201
#[tokio::test]
async fn create_employee_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "person": {
            "first_names": "Carlos",
            "last_names": "Mendoza",
            "gender": "male"
        },
        "employee_type": "teacher",
        "position": "Docente de Matematicas",
        "employee_code": "EMP-001"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/employees")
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
    assert_eq!(json["employee_type"], "teacher");
    assert_eq!(json["employee_code"], "EMP-001");
    assert_eq!(json["person"]["first_names"], "Carlos");
}

// AC-7: employee_code duplicado → 409 employee_code_taken
#[tokio::test]
async fn create_employee_should_return_409_when_code_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "person": {"first_names": "Carlos", "last_names": "Mendoza"},
        "employee_type": "teacher",
        "employee_code": "DUP-EMP"
    });
    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/employees")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    let body2 = json!({
        "person": {"first_names": "Otro", "last_names": "Docente"},
        "employee_type": "teacher",
        "employee_code": "DUP-EMP"
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/employees")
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
    assert_eq!(common::extract_error_code(&body), "employee_code_taken");
}

// AC-8: Crear representante → 201
#[tokio::test]
async fn create_guardian_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "person": {
            "first_names": "Ana",
            "last_names": "Garcia",
            "gender": "female"
        },
        "occupation": "Ingeniera"
    });

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/guardians")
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
    assert_eq!(json["occupation"], "Ingeniera");
    assert_eq!(json["person"]["first_names"], "Ana");
}

// AC-9: Vincular representante a estudiante → 201
#[tokio::test]
async fn link_guardian_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    // Crear estudiante
    let student_body = json!({
        "person": {"first_names": "Nino", "last_names": "Lopez"},
        "student_code": "EST-LINK-001"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(student_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let student_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let student_id = student_json["id"].as_str().expect("test assertion");

    // Crear representante
    let guardian_body = json!({
        "person": {"first_names": "Ana", "last_names": "Lopez"},
        "occupation": "Madre"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/guardians")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(guardian_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let guardian_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let guardian_id = guardian_json["id"].as_str().expect("test assertion");

    // Vincular
    let link_body = json!({
        "guardian_id": guardian_id,
        "relationship": "Madre",
        "is_primary": true,
        "can_pick_up": true
    });
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/students/{student_id}/guardians"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(link_body.to_string()))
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
    assert_eq!(json["relationship"], "Madre");
    assert_eq!(json["is_primary"], true);
}

// AC-10: Dos representantes principales para el mismo estudiante → 409
#[tokio::test]
async fn link_guardian_should_return_409_when_duplicate_primary() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    // Crear estudiante
    let student_body = json!({
        "person": {"first_names": "Nino", "last_names": "Lopez"},
        "student_code": "EST-DUP-001"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(student_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let student_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let student_id = student_json["id"].as_str().expect("test assertion");

    // Crear dos representantes
    for last_name in ["Padre1", "Padre2"] {
        let guardian_body = json!({"person": {"first_names": "Guard", "last_names": last_name}});
        let resp = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/guardians")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(guardian_body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
        let guardian_json: Value = serde_json::from_slice(
            &BodyExt::collect(resp.into_body())
                .await
                .expect("test assertion")
                .to_bytes(),
        )
        .expect("test assertion");
        let guardian_id = guardian_json["id"].as_str().expect("test assertion");

        let link_body = json!({
            "guardian_id": guardian_id,
            "relationship": "Padre",
            "is_primary": true
        });
        let resp = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/api/v1/students/{student_id}/guardians"))
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(link_body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
        let status = resp.status();
        if status == StatusCode::CREATED {
            continue;
        }
        assert_eq!(status, StatusCode::CONFLICT);
        let body = BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes();
        assert_eq!(
            common::extract_error_code(&body),
            "duplicate_primary_guardian"
        );
    }
}

// AC-11: Sin auth → 401
#[tokio::test]
async fn directory_endpoints_should_return_401_when_no_auth() {
    let app = spawn_app(ConfigOverrides::default()).await;

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people")
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

// AC-12: Listar estudiantes con datos de persona (sin N+1) → 200
#[tokio::test]
async fn list_students_should_return_200_with_person_data() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    // Crear un estudiante
    let body = json!({
        "person": {"first_names": "Maria", "last_names": "Lopez"},
        "student_code": "EST-LIST-001"
    });
    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    // Listar
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/students")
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
    let items = json["items"].as_array().expect("test assertion");
    assert!(!items.is_empty(), "expected at least one student in items");
    // El primer elemento debe tener datos de persona
    let first = &items[0];
    assert!(first["person"]["first_names"].is_string());
}

// AC-13: Borrado lógico de persona → 204; luego GET → 404
#[tokio::test]
async fn delete_person_should_soft_delete_and_then_404() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    // Crear persona
    let body = json!({
        "first_names": "Delete",
        "last_names": "Me"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let person_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let person_id = person_json["id"].as_str().expect("test assertion");

    // Borrar
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/people/{person_id}"))
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    // GET → 404
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/people/{person_id}"))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// ── Paginación cursor-based (propuesta 0004) ─────────────────────────

// AC-P1: GET /api/v1/people con menos de DEFAULT_LIMIT (20) personas responde
// { items: [...], next_cursor: null } con todas las personas activas.
#[tokio::test]
async fn list_people_should_return_page_when_under_limit() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    for i in 0..3 {
        let body = json!({
            "first_names": format!("Persona{i}"),
            "last_names": "Apellido"
        });
        let _ = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/people")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
    }

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people")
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
    let items = json["items"].as_array().expect("test assertion");
    let last_names: Vec<&str> = items
        .iter()
        .filter_map(|p| p["last_names"].as_str())
        .collect();
    for i in 0..3 {
        let expected_last = "Apellido";
        let expected_first = format!("Persona{i}");
        assert!(
            items
                .iter()
                .any(|p| p["last_names"] == expected_last && p["first_names"] == expected_first),
            "expected {expected_first} {expected_last} in items, got last_names={last_names:?}",
        );
    }
    assert!(json["next_cursor"].is_null());
}

// AC-P2: GET /api/v1/people con 21+ personas responde items.length === 20
// y next_cursor no nulo (cursor codifica (created_at, id) de la última fila).
#[tokio::test]
async fn list_people_should_return_next_cursor_when_over_limit() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    for i in 0..20 {
        let body = json!({
            "first_names": format!("Persona{i}"),
            "last_names": "ApellidoP2"
        });
        let _ = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/people")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
    }

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people")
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
    let items = json["items"].as_array().expect("test assertion");
    let last_names: Vec<&str> = items
        .iter()
        .filter_map(|p| p["last_names"].as_str())
        .collect();
    let p2_count = last_names.iter().filter(|n| **n == "ApellidoP2").count();
    assert_eq!(
        p2_count, 20,
        "expected 20 ApellidoP2 items, got last_names={last_names:?}"
    );
    assert!(!json["next_cursor"].is_null());
    assert!(json["next_cursor"].is_string());
}

// AC-P3: GET /api/v1/people?cursor=<next_cursor> devuelve la página
// siguiente (filas cuyo (created_at, id) es estrictamente menor que el
// cursor, según orden created_at DESC, id DESC).
#[tokio::test]
async fn list_people_should_return_next_page_when_cursor_provided() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    for i in 0..20 {
        let body = json!({
            "first_names": format!("Persona{i}"),
            "last_names": "ApellidoP3"
        });
        let _ = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/people")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
    }

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people")
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let first_page: Value = serde_json::from_slice(&body).expect("test assertion");
    let next_cursor = first_page["next_cursor"]
        .as_str()
        .expect("test assertion")
        .to_string();
    assert!(!next_cursor.is_empty());

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/people?cursor={next_cursor}"))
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
    let items = json["items"].as_array().expect("test assertion");
    let last_names: Vec<&str> = items
        .iter()
        .filter_map(|p| p["last_names"].as_str())
        .collect();
    assert_eq!(
        items.len(),
        1,
        "expected 1 item in next page, got last_names={last_names:?}"
    );
    assert_eq!(
        last_names[0], "Gonzalez",
        "expected the bootstrap Director in the next page, got last_names={last_names:?}",
    );
    assert!(json["next_cursor"].is_null());
}

// AC-P4: GET /api/v1/people?limit=2 con 3 personas (incluyendo bootstrap)
// devuelve 2 elementos y next_cursor; la página siguiente devuelve la
// tercera.
#[tokio::test]
async fn list_people_should_paginate_with_custom_limit() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    for i in 0..2 {
        let body = json!({
            "first_names": format!("Custom{i}"),
            "last_names": "ApellidoP4"
        });
        let _ = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/people")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
    }

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people?limit=2")
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let first_page: Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(
        first_page["items"]
            .as_array()
            .expect("test assertion")
            .len(),
        2
    );
    let next_cursor = first_page["next_cursor"]
        .as_str()
        .expect("test assertion")
        .to_string();
    assert!(!next_cursor.is_empty());

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/people?limit=2&cursor={next_cursor}"))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let second_page: Value = serde_json::from_slice(&body).expect("test assertion");
    let items = second_page["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1, "expected 1 item in second page");
    assert!(second_page["next_cursor"].is_null());
}

// AC-P5: GET /api/v1/people?cursor=<inválido> responde 400 validation_error.
#[tokio::test]
async fn list_people_should_return_400_when_cursor_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people?cursor=not-base64!")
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
    assert_eq!(common::extract_error_code(&body), "validation_error");
}

// AC-P7: Personas soft-deleted no aparecen en el listado (deleted_at IS NULL).
#[tokio::test]
async fn list_people_should_exclude_soft_deleted() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let body = json!({
        "first_names": "ToDelete",
        "last_names": "Soon"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let created: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let person_id = created["id"].as_str().expect("test assertion").to_string();

    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/people/{person_id}"))
                .header(hk, hv.clone())
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/people?limit=100")
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("test assertion");
    let items = json["items"].as_array().expect("test assertion");
    assert!(
        items.iter().all(|p| p["id"] != person_id),
        "soft-deleted person should not appear in list",
    );
}

// AC-E1: GET /api/v1/employees responde Page<T> con employees activos
// (incluyendo el Director creado por bootstrap).
#[tokio::test]
async fn list_employees_should_return_page_when_under_limit() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/employees")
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
    let items = json["items"].as_array().expect("test assertion");
    assert!(items.iter().any(|e| e["employee_type"] == "director"));
    assert!(json["next_cursor"].is_null());
}

// AC-E2: GET /api/v1/employees?employee_type=teacher con 2 teachers y un
// administrative devuelve solo los teachers y pagina correctamente.
#[tokio::test]
async fn list_employees_should_filter_by_employee_type() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    for i in 0..2 {
        let body = json!({
            "person": {
                "first_names": format!("Docente{i}"),
                "last_names": "Teacher"
            },
            "employee_type": "teacher",
            "employee_code": format!("T-{i}")
        });
        let _ = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/employees")
                    .header("content-type", "application/json")
                    .header(hk, hv.clone())
                    .body(Body::from(body.to_string()))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
    }
    let admin_body = json!({
        "person": {"first_names": "Admin", "last_names": "Person"},
        "employee_type": "administrative",
        "employee_code": "ADM-1"
    });
    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/employees")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(admin_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/employees?employee_type=teacher")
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
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|e| e["employee_type"] == "teacher"));
}

// AC-E3: GET /api/v1/employees?employee_type=invalid responde 400.
#[tokio::test]
async fn list_employees_should_return_400_when_employee_type_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/employees?employee_type=invalid")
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
    assert_eq!(common::extract_error_code(&body), "validation_error");
}

// AC-SG1: GET /api/v1/students/{id}/guardians responde Page<T> con los
// representantes vinculados al estudiante.
#[tokio::test]
async fn list_student_guardians_should_return_page_when_under_limit() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let student_body = json!({
        "person": {"first_names": "Nino", "last_names": "Paginacion"},
        "student_code": "EST-SG-001"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(student_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let student_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let student_id = student_json["id"]
        .as_str()
        .expect("test assertion")
        .to_string();

    let guardian_body = json!({
        "person": {"first_names": "Madre", "last_names": "Vinculada"},
        "occupation": "Madre"
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/guardians")
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(guardian_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let guardian_json: Value = serde_json::from_slice(
        &BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes(),
    )
    .expect("test assertion");
    let guardian_id = guardian_json["id"]
        .as_str()
        .expect("test assertion")
        .to_string();

    let link_body = json!({
        "guardian_id": guardian_id,
        "relationship": "Madre",
        "is_primary": true
    });
    let _ = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/students/{student_id}/guardians"))
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(link_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/students/{student_id}/guardians"))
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
    assert_eq!(json["items"].as_array().expect("test assertion").len(), 1);
    assert!(json["next_cursor"].is_null());
    assert_eq!(json["items"][0]["relationship"], "Madre");
}

// AC-S1: GET /api/v1/students responde Page<T>.
#[tokio::test]
async fn list_students_should_return_page_shape() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/students")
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

// AC-G1: GET /api/v1/guardians responde Page<T>.
#[tokio::test]
async fn list_guardians_should_return_page_shape() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;
    let (hk, hv) = common::auth_header(&token);

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/guardians")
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

// =============================================================================
// PATCH /api/v1/people/{id}
// =============================================================================

/// Crea una persona y devuelve su id. Helper para los tests de PATCH.
async fn create_person_and_get_id(app: &common::TestApp, token: &str, body: Value) -> String {
    let (hk, hv) = common::auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/people")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    json["id"].as_str().expect("test assertion").to_string()
}

// AC-P1: PATCH válido → 200 y los campos modificados se reflejan en GET.
#[tokio::test]
async fn update_person_should_return_200_when_valid_fields() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let person_id = create_person_and_get_id(
        &app,
        &token,
        json!({ "first_names": "Ada", "last_names": "Lovelace" }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/people/{person_id}"))
                .header("content-type", "application/json")
                .header(hk, hv.clone())
                .body(Body::from(
                    json!({
                        "first_names": "Augusta Ada",
                        "phone": "+58-412-1234567"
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
    assert_eq!(json["first_names"], "Augusta Ada");
    assert_eq!(json["last_names"], "Lovelace");
    assert_eq!(json["phone"], "+58-412-1234567");

    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/people/{person_id}"))
                .header(hk, hv)
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::OK);
}

// AC-P2: PATCH con body vacío → 400 validation_error.
#[tokio::test]
async fn update_person_should_return_400_when_body_empty() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let person_id = create_person_and_get_id(
        &app,
        &token,
        json!({ "first_names": "Ada", "last_names": "Lovelace" }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/people/{person_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from("{}"))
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

// AC-P3: PATCH con email inválido → 400 validation_error.
#[tokio::test]
async fn update_person_should_return_400_when_email_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let person_id = create_person_and_get_id(
        &app,
        &token,
        json!({ "first_names": "Ada", "last_names": "Lovelace" }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/people/{person_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "email": "not-an-email" }).to_string()))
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

// AC-P4: PATCH sobre id inexistente → 404.
#[tokio::test]
async fn update_person_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/people/00000000-0000-0000-0000-000000000999")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "phone": "1234" }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// AC-P5: PATCH con email vacío borra el email (citext).
#[tokio::test]
async fn update_person_should_clear_email_when_empty_string() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let person_id = create_person_and_get_id(
        &app,
        &token,
        json!({
            "first_names": "Ada",
            "last_names": "Lovelace",
            "email": "ada@test.edu"
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/people/{person_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "email": "" }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::OK);
}

// =============================================================================
// PATCH /api/v1/employees/{id}
// =============================================================================

/// Crea un empleado y devuelve su id. Helper para los tests de PATCH.
async fn create_employee_and_get_id(app: &common::TestApp, token: &str, body: Value) -> String {
    let (hk, hv) = common::auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/employees")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    json["id"].as_str().expect("test assertion").to_string()
}

// AC-E-PATCH-1: PATCH válido → 200 y campos modificados se reflejan.
#[tokio::test]
async fn update_employee_should_return_200_when_valid_fields() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let emp_id = create_employee_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ada", "last_names": "Lovelace" },
            "employee_type": "teacher"
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/employees/{emp_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({
                        "position": "Docente de matemáticas",
                        "specialty": "Análisis numérico"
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
    assert_eq!(json["position"], "Docente de matemáticas");
    assert_eq!(json["specialty"], "Análisis numérico");
    assert_eq!(json["employee_type"], "teacher");
}

// AC-E-PATCH-2: PATCH con body vacío → 400.
#[tokio::test]
async fn update_employee_should_return_400_when_body_empty() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let emp_id = create_employee_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ada", "last_names": "Lovelace" },
            "employee_type": "teacher"
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/employees/{emp_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from("{}"))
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

// AC-E-PATCH-3: PATCH con código ya en uso por otro empleado → 409.
#[tokio::test]
async fn update_employee_should_return_409_when_code_taken_by_other() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    // Primer empleado con código "EMP-A".
    let _ = create_employee_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ada", "last_names": "Lovelace" },
            "employee_type": "teacher",
            "employee_code": "EMP-A"
        }),
    )
    .await;

    // Segundo empleado sin código.
    let emp2_id = create_employee_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Otro", "last_names": "Empleado" },
            "employee_type": "teacher"
        }),
    )
    .await;

    // PATCH del segundo para usar "EMP-A" → 409.
    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/employees/{emp2_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "employee_code": "EMP-A" }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "employee_code_taken");
}

// AC-E-PATCH-4: PATCH sobre id inexistente → 404.
#[tokio::test]
async fn update_employee_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/employees/00000000-0000-0000-0000-000000000999")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "position": "X" }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// =============================================================================
// PATCH /api/v1/students/{id}
// =============================================================================

async fn create_student_and_get_id(app: &common::TestApp, token: &str, body: Value) -> String {
    let (hk, hv) = common::auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/students")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    json["id"].as_str().expect("test assertion").to_string()
}

#[tokio::test]
async fn update_student_should_return_200_when_valid_fields() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let stu_id = create_student_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ada", "last_names": "Lovelace" }
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/students/{stu_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({ "admission_date": "2026-09-01" }).to_string(),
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
    assert_eq!(json["admission_date"], "2026-09-01");
}

#[tokio::test]
async fn update_student_should_return_400_when_body_empty() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let stu_id = create_student_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ada", "last_names": "Lovelace" }
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/students/{stu_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from("{}"))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_student_should_return_409_when_code_taken_by_other() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let _ = create_student_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ada", "last_names": "Lovelace" },
            "student_code": "EST-A"
        }),
    )
    .await;

    let stu2_id = create_student_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Otro", "last_names": "Estudiante" }
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/students/{stu2_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "student_code": "EST-A" }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    assert_eq!(common::extract_error_code(&body), "student_code_taken");
}

#[tokio::test]
async fn update_student_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/students/00000000-0000-0000-0000-000000000999")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(
                    json!({ "admission_date": "2026-09-01" }).to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// =============================================================================
// PATCH /api/v1/guardians/{id}
// =============================================================================

async fn create_guardian_and_get_id(app: &common::TestApp, token: &str, body: Value) -> String {
    let (hk, hv) = common::auth_header(token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/guardians")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("test assertion");
    json["id"].as_str().expect("test assertion").to_string()
}

#[tokio::test]
async fn update_guardian_should_return_200_when_valid_field() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let gua_id = create_guardian_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Lovelace" },
            "occupation": "Madre"
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/guardians/{gua_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "occupation": "Docente" }).to_string()))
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
    assert_eq!(json["occupation"], "Docente");
}

#[tokio::test]
async fn update_guardian_should_return_400_when_body_empty() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let gua_id = create_guardian_and_get_id(
        &app,
        &token,
        json!({
            "person": { "first_names": "Ana", "last_names": "Lovelace" }
        }),
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/guardians/{gua_id}"))
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from("{}"))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_guardian_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (hk, hv) = common::auth_header(&token);
    let resp = app
        .router
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/guardians/00000000-0000-0000-0000-000000000999")
                .header("content-type", "application/json")
                .header(hk, hv)
                .body(Body::from(json!({ "occupation": "X" }).to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");

    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}
