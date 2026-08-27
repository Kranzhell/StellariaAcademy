mod common;

use axum::http::{Method, StatusCode};
use common::{ConfigOverrides, spawn_app};
use serde_json::json;
use uuid::Uuid;

struct Fixture {
    token: String,
    course_subject_id: Uuid,
    employee_id: Uuid,
}

async fn make_fixture(app: &common::TestApp) -> Fixture {
    let token = common::bootstrap(app).await;

    let (sy_id, _lapsos) = common::create_school_year_with_lapsos(app, &token, 2026).await;
    let al_id = common::create_academic_level(app, &token).await;

    let (_, course) = common::request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": sy_id,
            "academic_level_id": al_id,
            "section": "A"
        })),
    )
    .await;
    let course_id: Uuid = course["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, subject) = common::request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &token,
        Some(json!({"name": common::unique_name("M")})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs) = common::request_json(
        app,
        Method::POST,
        &format!("/api/v1/courses/{course_id}/subjects"),
        &token,
        Some(json!({"subject_id": subject_id})),
    )
    .await;
    let course_subject_id: Uuid = cs["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, employee) = common::request_json(
        app,
        Method::POST,
        "/api/v1/employees",
        &token,
        Some(json!({
            "person": {"first_names": "P", "last_names": "E"},
            "employee_code": common::short_code("EMP"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let employee_id: Uuid = employee["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    Fixture {
        token,
        course_subject_id,
        employee_id,
    }
}

// AC-1: POST válido → 201 con course_subject y employee anidados.
#[tokio::test]
async fn create_teacher_assignment_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id,
            "role": "primary",
            "workload_percentage": 75.5
        })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["role"], "primary");
    assert_eq!(json["workload_percentage"], "75.50");
    assert!(json["course_subject"].is_object());
    assert!(json["employee"].is_object());
}

// AC-2: Segundo primary activo en el mismo course_subject → 409.
#[tokio::test]
async fn create_teacher_assignment_should_return_409_when_multiple_primary() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, employee2) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &f.token,
        Some(json!({
            "person": {"first_names": "P2", "last_names": "E2"},
            "employee_code": common::short_code("EMP"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let employee2_id: Uuid = employee2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id,
            "role": "primary"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": employee2_id,
            "role": "primary"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "teacher_assignment_multiple_primary"
    );
}

// AC-3: (course_subject, employee, role) duplicado activo → 409.
#[tokio::test]
async fn create_teacher_assignment_should_return_409_when_duplicate() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id,
            "role": "co_teacher"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id,
            "role": "co_teacher"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        common::extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "teacher_assignment_duplicate"
    );
}

// AC-4: workload_percentage = 150 → 400.
#[tokio::test]
async fn create_teacher_assignment_should_return_400_when_workload_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id,
            "workload_percentage": 150
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-5: valid_until < valid_from → 400.
#[tokio::test]
async fn create_teacher_assignment_should_return_400_when_dates_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id,
            "valid_from": "2026-09-15",
            "valid_until": "2026-01-01"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-6: GET con ?employee_id= filtra.
#[tokio::test]
async fn list_teacher_assignments_should_filter_by_employee() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, employee2) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &f.token,
        Some(json!({
            "person": {"first_names": "P2", "last_names": "E2"},
            "employee_code": common::short_code("EMP"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let employee2_id: Uuid = employee2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
        })),
    )
    .await;
    let _ = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": employee2_id,
            "role": "co_teacher"
        })),
    )
    .await;

    let (status, json) = common::request_json(
        &app,
        Method::GET,
        &format!("/api/v1/teacher-assignments?employee_id={}", f.employee_id),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["employee_id"], f.employee_id.to_string());
}

// AC-7: GET /teacher-assignments/{id} → 200 con course_subject y employee anidados.
#[tokio::test]
async fn get_teacher_assignment_should_return_200_with_relations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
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
        &format!("/api/v1/teacher-assignments/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json["course_subject"]["id"],
        f.course_subject_id.to_string()
    );
    assert_eq!(json["employee"]["id"], f.employee_id.to_string());
}

// AC-8: DELETE → 204.
#[tokio::test]
async fn delete_teacher_assignment_should_return_204() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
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
        &format!("/api/v1/teacher-assignments/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

// AC-9: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_create_teacher_assignments() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    let (status, _) = common::request_json(
        &app,
        Method::GET,
        "/api/v1/teacher-assignments",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &teacher_token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// AC-10: PATCH role actualiza el role y conserva el resto.
#[tokio::test]
async fn patch_teacher_assignment_should_update_role() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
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
        Method::PATCH,
        &format!("/api/v1/teacher-assignments/{id}"),
        &f.token,
        Some(json!({"role": "co_teacher"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["role"], "co_teacher");
}

// AC-11: PATCH role inválido → 400.
#[tokio::test]
async fn patch_teacher_assignment_should_return_400_when_role_invalid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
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
        Method::PATCH,
        &format!("/api/v1/teacher-assignments/{id}"),
        &f.token,
        Some(json!({"role": "bogus"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-12: PATCH workload_percentage fuera de rango → 400.
#[tokio::test]
async fn patch_teacher_assignment_should_return_400_when_workload_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = common::request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": f.course_subject_id,
            "employee_id": f.employee_id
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
        Method::PATCH,
        &format!("/api/v1/teacher-assignments/{id}"),
        &f.token,
        Some(json!({"workload_percentage": 150.0})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-13: PATCH en id inexistente → 404.
#[tokio::test]
async fn patch_teacher_assignment_should_return_404_when_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let token = common::bootstrap(&app).await;

    let (status, _) = common::request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/teacher-assignments/{}", Uuid::new_v4()),
        &token,
        Some(json!({"role": "co_teacher"})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
