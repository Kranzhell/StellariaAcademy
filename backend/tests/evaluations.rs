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
    course_subject_id: Uuid,
}

async fn bootstrap(app: &common::TestApp) -> String {
    common::bootstrap_and_login(
        &app.router,
        "director@test.edu",
        "una-contrasenia-segura-2026",
    )
    .await
}

async fn make_fixture(app: &common::TestApp) -> Fixture {
    let token = bootstrap(app).await;

    let (_, sy) = request_json(
        app,
        Method::POST,
        "/api/v1/school-years",
        &token,
        Some(json!({
            "code": common::short_code("SY"),
            "name": "Año",
            "start_date": "2026-09-15",
            "end_date": "2027-07-15"
        })),
    )
    .await;
    let school_year_id: Uuid = sy["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, term) = request_json(
        app,
        Method::POST,
        &format!("/api/v1/school-years/{school_year_id}/terms"),
        &token,
        Some(json!({
            "term_number": 1,
            "name": "Lapso 1",
            "start_date": "2026-09-15",
            "end_date": "2026-12-15"
        })),
    )
    .await;
    let term_id: Uuid = term["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let (_, al) = request_json(
        app,
        Method::POST,
        "/api/v1/academic-levels",
        &token,
        Some(json!({
            "level_number": 1,
            "name": format!("Nivel {}", Uuid::new_v4()),
            "stage": "primary",
            "default_grading_scale": "quantitative_0_20"
        })),
    )
    .await;
    let al_id: Uuid = al["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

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

    Fixture {
        token,
        school_year_id,
        term_id,
        course_subject_id,
    }
}

fn eval_body(f: &Fixture, number: i32, weight: Option<f64>) -> Value {
    json!({
        "course_subject_id": f.course_subject_id,
        "term_id": f.term_id,
        "evaluation_number": number,
        "title": format!("Evaluación {number}"),
        "weight_percentage": weight
    })
}

// AC-1: POST válido → 201 con course_subject y term anidados.
#[tokio::test]
async fn create_evaluation_should_return_201_when_valid() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(30.0))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["evaluation_number"], 1);
    assert_eq!(json["weight_percentage"], "30.00");
    assert!(json["course_subject"].is_object());
    assert!(json["term"].is_object());
}

// AC-2: evaluation_number duplicado (course_subject + term) → 409.
#[tokio::test]
async fn create_evaluation_should_return_409_when_number_taken() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(30.0))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, json) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(20.0))),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        extract_error_code(&serde_json::to_vec(&json).expect("test assertion")),
        "evaluation_number_taken"
    );
}

// AC-3: weight_percentage > 100 → 400.
#[tokio::test]
async fn create_evaluation_should_return_400_when_weight_out_of_range() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(150.0))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-4: suma de pesos > 100 → 400.
#[tokio::test]
async fn create_evaluation_should_return_400_when_weight_sum_exceeds_100() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(60.0))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 2, Some(50.0))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-5: course_subject_id inexistente → 400.
#[tokio::test]
async fn create_evaluation_should_return_400_when_course_subject_not_found() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let body = json!({
        "course_subject_id": Uuid::new_v4(),
        "term_id": f.term_id,
        "evaluation_number": 1,
        "title": "X",
        "weight_percentage": null
    });
    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// AC-6: GET con filtros funciona.
#[tokio::test]
async fn list_evaluations_should_filter_by_course_subject() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let _ = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(30.0))),
    )
    .await;

    let (status, json) = request_json(
        &app,
        Method::GET,
        &format!(
            "/api/v1/evaluations?course_subject_id={}",
            f.course_subject_id
        ),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let items = json["items"].as_array().expect("test assertion");
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0]["course_subject_id"],
        f.course_subject_id.to_string()
    );
}

// AC-7: GET /evaluations/{id} → 200 con relaciones.
#[tokio::test]
async fn get_evaluation_should_return_200_with_relations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(30.0))),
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
        &format!("/api/v1/evaluations/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json["course_subject"]["id"],
        f.course_subject_id.to_string()
    );
    assert_eq!(json["term"]["id"], f.term_id.to_string());
}

// AC-8: DELETE → 204; permite recrear con el mismo number (soft delete libera unique parcial).
#[tokio::test]
async fn delete_evaluation_should_return_204_and_free_number() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;

    let (_, created) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(30.0))),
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
        &format!("/api/v1/evaluations/{id}"),
        &f.token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &f.token,
        Some(eval_body(&f, 1, Some(30.0))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

// AC-9: Teacher puede GET (200) pero no POST (403).
#[tokio::test]
async fn teacher_can_read_but_not_create_evaluations() {
    let app = spawn_app(ConfigOverrides::default()).await;
    let f = make_fixture(&app).await;
    let teacher_token =
        common::mint_token(&app.state, Uuid::new_v4(), "teacher@test.edu", "teacher");

    let (status, _) = request_json(
        &app,
        Method::GET,
        "/api/v1/evaluations",
        &teacher_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = request_json(
        &app,
        Method::POST,
        "/api/v1/evaluations",
        &teacher_token,
        Some(eval_body(&f, 1, Some(30.0))),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
