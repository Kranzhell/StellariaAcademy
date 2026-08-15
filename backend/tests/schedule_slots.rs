mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{ConfigOverrides, spawn_app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

fn extract_error_code(body_bytes: &[u8]) -> String {
    let json: Value = serde_json::from_slice(body_bytes).expect("test assertion");
    json["error"].as_str().expect("test assertion").to_string()
}

fn auth_header(token: &str) -> (&'static str, String) {
    ("Authorization", format!("Bearer {token}"))
}

async fn request_json(
    app: &common::TestApp,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (hk, hv) = auth_header(token);
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header(hk, hv);
    let body = match body {
        Some(b) => Body::from(b.to_string()),
        None => Body::empty(),
    };
    let resp = app
        .router
        .clone()
        .oneshot(builder.body(body).expect("test assertion"))
        .await
        .expect("test assertion");
    let status = resp.status();
    let bytes = BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: Value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("test assertion")
    };
    (status, json)
}

#[allow(dead_code)]
struct Fixture {
    token: String,
    school_year_id: Uuid,
    term_id: Uuid,
    course_id: Uuid,
    course_subject_id: Uuid,
    teacher_assignment_id: Uuid,
    classroom_id: Uuid,
}

async fn bootstrap(app: &common::TestApp) -> String {
    common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await
}

async fn make_full_fixture(app: &common::TestApp) -> Fixture {
    let token = bootstrap(app).await;

    let (school_year_id, [term_id, _t2, _t3]) =
        common::create_school_year_with_lapsos(app, &token, 2026).await;
    let al_id = common::create_academic_level(app, &token).await;

    let (_, course) = request_json(
        app,
        Method::POST,
        "/api/v1/courses",
        &token,
        Some(json!({
            "school_year_id": school_year_id,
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

    let (_, subject) = request_json(
        app,
        Method::POST,
        "/api/v1/subjects",
        &token,
        Some(json!({"name": format!("M {}", Uuid::new_v4())})),
    )
    .await;
    let subject_id: Uuid = subject["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, cs) = request_json(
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

    let (_, employee) = request_json(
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

    let (_, ta) = request_json(
        app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &token,
        Some(json!({
            "course_subject_id": course_subject_id,
            "employee_id": employee_id
        })),
    )
    .await;
    let teacher_assignment_id: Uuid = ta["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, classroom) = request_json(
        app,
        Method::POST,
        "/api/v1/classrooms",
        &token,
        Some(json!({"code": common::short_code("A")})),
    )
    .await;
    let classroom_id: Uuid = classroom["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    Fixture {
        token,
        school_year_id,
        term_id,
        course_id,
        course_subject_id,
        teacher_assignment_id,
        classroom_id,
    }
}

fn slot_body(f: &Fixture, day: i16, start: &str, end: &str) -> Value {
    json!({
        "school_year_id": f.school_year_id,
        "term_id": f.term_id,
        "course_id": f.course_id,
        "course_subject_id": f.course_subject_id,
        "teacher_assignment_id": f.teacher_assignment_id,
        "classroom_id": f.classroom_id,
        "day_of_week": day,
        "starts_at": start,
        "ends_at": end
    })
}

// AC-1: POST válido → 201 con todas las relaciones anidadas.
#[tokio::test]
async fn create_schedule_slot_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["day_of_week"], 1);
    assert_eq!(json["starts_at"], "08:00:00");
    assert_eq!(json["school_year"]["id"], f.school_year_id.to_string());
    assert!(json["term"].is_object());
    assert!(json["course"].is_object());
    assert!(json["course_subject"].is_object());
    assert!(json["teacher_assignment"].is_object());
    assert!(json["classroom"].is_object());
}

// AC-2: term_id que no pertenece al school_year → 400.
#[tokio::test]
async fn create_schedule_slot_should_return_400_when_term_belongs_to_other_year() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    // Crear otro año y tomar su primer lapso
    let (_other_sy_id, [other_term_id, _, _]) =
        common::create_school_year_with_lapsos(&app, &f.token, 2027).await;

    let body = json!({
        "school_year_id": f.school_year_id,
        "term_id": other_term_id,
        "course_id": f.course_id,
        "course_subject_id": f.course_subject_id,
        "teacher_assignment_id": f.teacher_assignment_id,
        "classroom_id": f.classroom_id,
        "day_of_week": 1,
        "starts_at": "08:00:00",
        "ends_at": "09:00:00"
    });
    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-3: teacher_assignment que no corresponde al course_subject → 409 schedule_fk_inconsistent.
#[tokio::test]
async fn create_schedule_slot_should_return_409_when_teacher_assignment_mismatches() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    // Crear un segundo course_subject (mismo course, distinta subject) con su propio
    // teacher_assignment. Usar el teacher_assignment con el course_subject_id
    // incorrecto debe fallar.
    let (_, subject2) = request_json(
        &app,
        Method::POST,
        "/api/v1/subjects",
        &f.token,
        Some(json!({"name": format!("M2-{}", Uuid::new_v4())})),
    )
    .await;
    let subject2_id: Uuid = subject2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, cs2) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/courses/{}/subjects", f.course_id),
        &f.token,
        Some(json!({"subject_id": subject2_id})),
    )
    .await;
    let cs2_id: Uuid = cs2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, emp2) = request_json(
        &app,
        Method::POST,
        "/api/v1/employees",
        &f.token,
        Some(json!({
            "person": {"first_names": "P2", "last_names": "E2"},
            "employee_code": common::short_code("EMP2"),
            "employee_type": "teacher"
        })),
    )
    .await;
    let emp2_id: Uuid = emp2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");
    let (_, ta2) = request_json(
        &app,
        Method::POST,
        "/api/v1/teacher-assignments",
        &f.token,
        Some(json!({
            "course_subject_id": cs2_id,
            "employee_id": emp2_id
        })),
    )
    .await;
    let ta2_id: Uuid = ta2["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    // Intentar usar ta2 con course_subject_id = cs (de f) → debe fallar.
    let body = json!({
        "school_year_id": f.school_year_id,
        "term_id": f.term_id,
        "course_id": f.course_id,
        "course_subject_id": f.course_subject_id,
        "teacher_assignment_id": ta2_id,
        "classroom_id": f.classroom_id,
        "day_of_week": 1,
        "starts_at": "08:00:00",
        "ends_at": "09:00:00"
    });
    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "schedule_fk_inconsistent"
    );
}

// AC-4: day_of_week fuera de rango → 400.
#[tokio::test]
async fn create_schedule_slot_should_return_400_when_day_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 8, "08:00:00", "09:00:00")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-5: ends_at <= starts_at → 400.
#[tokio::test]
async fn create_schedule_slot_should_return_400_when_end_before_start() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "09:00:00", "09:00:00")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-6: GET /schedule-slots con filtros funciona.
#[tokio::test]
async fn list_schedule_slots_should_filter_by_day_of_week() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    let _ = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 2, "08:00:00", "09:00:00")),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        "/api/v1/schedule-slots?day_of_week=1",
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["day_of_week"], 1);
}

// AC-13: PATCH day_of_week actualiza el día.
#[tokio::test]
async fn patch_schedule_slot_should_update_day_of_week() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/schedule-slots/{id}"),
        &f.token,
        Some(json!({"day_of_week": 3})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["day_of_week"], 3);
}

// AC-14: PATCH day_of_week fuera de 1..=7 → 400.
#[tokio::test]
async fn patch_schedule_slot_should_return_400_when_day_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/schedule-slots/{id}"),
        &f.token,
        Some(json!({"day_of_week": 8})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-15: PATCH starts_at/ends_at inválido → 400.
#[tokio::test]
async fn patch_schedule_slot_should_return_400_when_end_before_start() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = request_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/schedule-slots/{id}"),
        &f.token,
        Some(json!({"starts_at": "10:00:00", "ends_at": "09:00:00"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-7: GET /schedule-slots/{id} → 200 con relaciones.
#[tokio::test]
async fn get_schedule_slot_should_return_200_with_relations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, json) = request_json(
        &app,
        Method::GET,
        &format!("/api/v1/schedule-slots/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["course"]["id"], f.course_id.to_string());
    assert_eq!(json["classroom"]["id"], f.classroom_id.to_string());
}

// AC-8: DELETE → 204.
#[tokio::test]
async fn delete_schedule_slot_should_return_204() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &f.token,
        Some(slot_body(&f, 1, "08:00:00", "09:00:00")),
    )
    .await;
    let id: Uuid = created["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (status, _) = request_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/schedule-slots/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

// AC-9: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_write_schedule_slots() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let director_token = bootstrap(&app).await;
    let (teacher_token, _) = common::bootstrap_teacher(
        &app,
        &director_token,
        "teacher@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await;

    let (status, _) = request_json(
        &app,
        Method::GET,
        "/api/v1/schedule-slots",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/schedule-slots",
        &teacher_token,
        Some(json!({
            "school_year_id": Uuid::new_v4(),
            "course_id": Uuid::new_v4(),
            "course_subject_id": Uuid::new_v4(),
            "teacher_assignment_id": Uuid::new_v4(),
            "day_of_week": 1,
            "starts_at": "08:00:00",
            "ends_at": "09:00:00"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

// AC-10 (concurrencia): dos inserciones con el mismo course/day/time
// ejecutadas en paralelo → exactamente una falla con schedule_course_overlap.
#[tokio::test]
async fn concurrent_inserts_with_same_course_should_one_fail_with_course_overlap() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_full_fixture(&app).await;
    let body = slot_body(&f, 3, "10:00:00", "11:00:00");

    let router1 = app.router.clone();
    let router2 = app.router.clone();
    let token = f.token.clone();
    let body_str = body.to_string();

    let (hk, hv) = auth_header(&token);
    let (status1, status2) = tokio::join!(
        async {
            let resp = router1
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/schedule-slots")
                        .header("content-type", "application/json")
                        .header(hk, hv.clone())
                        .body(Body::from(body_str.clone()))
                        .expect("test assertion"),
                )
                .await
                .expect("test assertion");
            resp.status()
        },
        async {
            let resp = router2
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/api/v1/schedule-slots")
                        .header("content-type", "application/json")
                        .header(hk, hv.clone())
                        .body(Body::from(body_str.clone()))
                        .expect("test assertion"),
                )
                .await
                .expect("test assertion");
            resp.status()
        }
    );

    let outcomes = [status1, status2];
    let successes = outcomes
        .iter()
        .filter(|s| **s == StatusCode::CREATED)
        .count();
    let conflicts = outcomes
        .iter()
        .filter(|s| **s == StatusCode::CONFLICT)
        .count();
    assert_eq!(
        successes, 1,
        "expected exactly one success, got {outcomes:?}"
    );
    assert_eq!(
        conflicts, 1,
        "expected exactly one conflict, got {outcomes:?}"
    );
}
