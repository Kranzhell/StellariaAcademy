mod common;

use axum::http::{Method, StatusCode};
use common::{ConfigOverrides, spawn_app};
use serde_json::json;
use uuid::Uuid;

async fn create_school_year(app: &common::TestApp, token: &str) -> Uuid {
    common::create_school_year_with_lapsos(app, token, 2026)
        .await
        .0
}

async fn create_academic_level(app: &common::TestApp, token: &str) -> Uuid {
    common::create_academic_level(app, token).await
}

async fn create_employee(app: &common::TestApp, token: &str) -> Uuid {
    let body = json!({
        "person": {
            "first_names": "Docente",
            "last_names": "Prueba"
        },
        "employee_code": common::short_code("EMP"),
        "employee_type": "teacher",
        "position": "Titular"
    });
    let (status, json) =
        common::request_json(app, Method::POST, "/api/v1/employees", token, Some(body)).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "create employee failed: {json}"
    );
    json["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion")
}

// AC-1: POST válido → 201 con school_year y academic_level anidados.
#[tokio::test]
async fn create_course_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "A",
            "max_capacity": 25
        })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["section"], "A");
    assert_eq!(json["max_capacity"], 25);
    assert!(json["school_year"].is_object());
    assert!(json["academic_level"].is_object());
}

// AC-2: section duplicada en mismo año/nivel → 409.
#[tokio::test]
async fn create_course_should_return_409_when_section_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "course_year_level_section_taken"
    );
}

// AC-3: school_year_id inexistente → 400.
#[tokio::test]
async fn create_course_should_return_400_when_school_year_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let al = create_academic_level(&app, &token).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": Uuid::new_v4(),
            "academic_level_id": al,
            "section": "A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-4: homeroom_teacher_id no es empleado activo → 400.
#[tokio::test]
async fn create_course_should_return_400_when_homeroom_teacher_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "A",
            "homeroom_teacher_id": Uuid::new_v4()
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-5: max_capacity = 0 → 400.
#[tokio::test]
async fn create_course_should_return_400_when_max_capacity_zero() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "A",
            "max_capacity": 0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-6: GET con ?school_year_id= filtra correctamente.
#[tokio::test]
async fn list_courses_should_filter_by_school_year() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy1 = create_school_year(&app, &token).await;
    // Crear segundo school_year con fechas distintas para evitar overlap
    let sy2 = common::create_school_year_with_lapsos(&app, &token, 2027)
        .await
        .0;
    let al = create_academic_level(&app, &token).await;

    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy1,
            "academic_level_id": al,
            "section": "A"
        })),
    )
    .await;
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy2,
            "academic_level_id": al,
            "section": "A"
        })),
    )
    .await;

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses?school_year_id={sy1}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["school_year_id"], sy1.to_string());
}

// AC-7: GET con ?academic_level_id= filtra.
#[tokio::test]
async fn list_courses_should_filter_by_academic_level() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al1 = create_academic_level(&app, &token).await;
    // Crear segundo academic_level con level_number distinto para evitar duplicate
    let al2 = common::create_academic_level(&app, &token).await;

    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al1,
            "section": "A"
        })),
    )
    .await;
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al2,
            "section": "A"
        })),
    )
    .await;

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses?academic_level_id={al1}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["academic_level_id"], al1.to_string());
}

// AC-12: GET con ?homeroom_teacher_id= filtra cursos cuyo homeroom_teacher_id
// coincide con el UUID dado. Soporta la visibilidad del docente en la UI.
#[tokio::test]
async fn list_courses_should_filter_by_homeroom_teacher() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al1 = create_academic_level(&app, &token).await;
    let al2 = common::create_academic_level(&app, &token).await;
    let teacher_a = create_employee(&app, &token).await;
    let teacher_b = create_employee(&app, &token).await;

    // Curso con teacher_a como guía
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al1,
            "section": "A",
            "homeroom_teacher_id": teacher_a
        })),
    )
    .await;
    // Curso con teacher_b como guía
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al2,
            "section": "A",
            "homeroom_teacher_id": teacher_b
        })),
    )
    .await;
    // Curso sin guía
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al1,
            "section": "B"
        })),
    )
    .await;

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses?homeroom_teacher_id={teacher_a}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(
        items.len(),
        1,
        "should return only the course with teacher_a as homeroom"
    );
    assert_eq!(items[0]["homeroom_teacher_id"], teacher_a.to_string());
}

// AC-13: GET sin ?homeroom_teacher_id= devuelve todos los cursos activos.
#[tokio::test]
async fn list_courses_should_return_all_when_no_homeroom_filter() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;
    let teacher = create_employee(&app, &token).await;

    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "A",
            "homeroom_teacher_id": teacher
        })),
    )
    .await;
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "B"
        })),
    )
    .await;

    let (status, json) =
        common::request_json(&app, Method::GET, "/api/v1/courses", &token, None).await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 2);
}

// AC-8: GET /courses/{id} → 200 con school_year y academic_level anidados.
#[tokio::test]
async fn get_course_should_return_200_with_relations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "B",
            "homeroom_teacher_id": null
        })),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses/{id}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["school_year"]["id"], sy.to_string());
    assert_eq!(json["academic_level"]["id"], al.to_string());
}

// AC-9: DELETE → 204; GET → 404.
#[tokio::test]
async fn delete_course_should_return_204_and_soft_delete() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "C"
        })),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = common::request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/courses/{id}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/courses/{id}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// AC-10: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_create_courses() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let _ = common::bootstrap(&app).await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    let (status, _) =
        common::request_json(&app, Method::GET, "/api/v1/courses", &teacher_token, None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &teacher_token,
        Some(json!({
            "school_year_id": Uuid::new_v4(),
            "academic_level_id": Uuid::new_v4(),
            "section": "A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// AC-11: Asignar homeroom_teacher_id válido persiste el campo.
#[tokio::test]
async fn create_course_should_persist_homeroom_teacher() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;
    let sy = create_school_year(&app, &token).await;
    let al = create_academic_level(&app, &token).await;
    let teacher = create_employee(&app, &token).await;

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy,
            "academic_level_id": al,
            "section": "D",
            "homeroom_teacher_id": teacher
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["homeroom_teacher_id"], teacher.to_string());
}
