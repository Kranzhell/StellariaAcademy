use axum::Router;
use migration::MigratorTrait;
use sea_orm::{ConnectOptions, Database};
use stellaria_core::{
    config::environment::AppConfig,
    core::state::{AppState, JwtKeys},
};
use testcontainers::{ContainerAsync, ImageExt};
use testcontainers_modules::postgres::Postgres;

/// Configuración de prueba: router, estado y opcionalmente token y rol.
#[allow(dead_code)]
pub struct TestApp {
    pub router: Router,
    pub state: AppState,
    #[allow(dead_code)]
    container: ContainerAsync<Postgres>,
}

/// Levanta un contenedor PostgreSQL, aplica las migraciones y construye
/// un `Router` listo para probar con `tower::ServiceExt::oneshot`.
pub async fn spawn_app(config_overrides: ConfigOverrides) -> TestApp {
    let container = testcontainers::runners::AsyncRunner::start(
        Postgres::default()
            .with_tag("18")
            .with_shm_size(256 * 1024 * 1024),
    )
    .await
    .expect("postgres container");

    let host_port = container.get_host_port_ipv4(5432).await.expect("host port");
    let database_url = format!("postgres://postgres:postgres@127.0.0.1:{host_port}/postgres");

    let mut options = ConnectOptions::new(&database_url);
    options
        .max_connections(10)
        .min_connections(1)
        .connect_timeout(std::time::Duration::from_secs(30))
        .acquire_timeout(std::time::Duration::from_secs(30))
        .idle_timeout(std::time::Duration::from_secs(300));
    let db = Database::connect(options)
        .await
        .expect("connect to test db");

    migration::Migrator::up(&db, None)
        .await
        .expect("apply migrations");

    let config = build_config(&database_url, config_overrides);

    let state = AppState {
        db: db.clone(),
        jwt: JwtKeys::new(&config.jwt_secret, &config.jwt_issuer, &config.jwt_audience),
        config: config.clone(),
    };

    let api = Router::new()
        .merge(stellaria_core::modules::identity::router())
        .merge(stellaria_core::modules::academic_calendar::router())
        .merge(stellaria_core::modules::directory::router())
        .merge(stellaria_core::modules::enrollments::router())
        .merge(stellaria_core::modules::scheduling::router())
        .merge(stellaria_core::modules::grading::router());
    let router = Router::new().nest("/api/v1", api).with_state(state.clone());

    TestApp {
        router,
        state,
        container,
    }
}

#[derive(Default)]
pub struct ConfigOverrides {
    pub bootstrap_token: Option<String>,
}

fn build_config(database_url: &str, overrides: ConfigOverrides) -> AppConfig {
    AppConfig {
        database_url: database_url.to_string(),
        jwt_secret: "test-secret-of-at-least-32-characters-for-testing".to_string(),
        jwt_issuer: "stellaria-academy-test".to_string(),
        jwt_audience: "stellaria-web-test".to_string(),
        jwt_expiration_hours: 8,
        bootstrap_token: overrides.bootstrap_token,
        server_host: "0.0.0.0".to_string(),
        server_port: 0,
        db_max_connections: 5,
        db_min_connections: 1,
        db_connect_timeout_secs: 10,
        db_idle_timeout_secs: 600,
        cors_allowed_origins: vec!["http://localhost:4200".to_string()],
        app_env: stellaria_core::config::environment::AppEnv::Development,
    }
}

/// Bootstrap helper: crea el primer usuario y retorna el token de login.
pub async fn bootstrap_and_login(router: &Router, email: &str, password: &str) -> String {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    let bootstrap_body = serde_json::json!({
        "first_names": "Maria",
        "last_names": "Gonzalez",
        "email": email,
        "password": password,
        "position": "Director"
    });

    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/bootstrap")
                .header("content-type", "application/json")
                .body(Body::from(bootstrap_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), axum::http::StatusCode::CREATED);

    let login_body = serde_json::json!({
        "email": email,
        "password": password
    });

    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(login_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(resp.status(), axum::http::StatusCode::OK);

    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).expect("test assertion");
    json["token"].as_str().expect("test assertion").to_string()
}

/// Genera un código único con prefijo + 8 hex chars del UUID.
/// Resultado: prefijo (1-3 chars) + "-" + 8 chars = 10-12 chars.
/// Suficientemente corto para `school_years.code` (≤ 20),
/// `classrooms.code` (≤ 30) y `employee_code` (≤ 30).
#[allow(dead_code)]
pub fn short_code(prefix: &str) -> String {
    format!("{}-{}", prefix, &uuid::Uuid::new_v4().to_string()[..8])
}

/// Crea un año escolar con el contrato VE (`year_start`) y devuelve su id
/// junto con los ids de los tres lapsos auto-creados. Helper central para
/// los tests que necesitan un año listo para usar.
#[allow(dead_code)]
pub async fn create_school_year_with_lapsos(
    app: &TestApp,
    token: &str,
    year_start: i32,
) -> (uuid::Uuid, [uuid::Uuid; 3]) {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/school-years")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {token}"))
                .body(Body::from(
                    serde_json::json!({ "year_start": year_start }).to_string(),
                ))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(
        resp.status(),
        axum::http::StatusCode::CREATED,
        "create school year failed"
    );
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).expect("test assertion");
    let school_year_id: uuid::Uuid = json["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/school-years/{school_year_id}/terms"))
                .header("Authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).expect("test assertion");
    let mut items = json["items"].as_array().expect("test assertion").clone();
    items.sort_by_key(|t| t["term_number"].as_i64().expect("test assertion"));
    let parse = |idx: usize| -> uuid::Uuid {
        items[idx]["id"]
            .as_str()
            .expect("test assertion")
            .parse()
            .expect("test assertion")
    };
    let lapsos = [parse(0), parse(1), parse(2)];
    (school_year_id, lapsos)
}

/// Crea un nivel académico único (no choca con el seed canónico) y devuelve
/// su id. Helper central para tests que necesitan un `academic_level_id`.
/// Usa un `level_number` en el rango 1000-9999 para evitar colisiones entre
/// tests que invocan el helper varias veces en paralelo.
#[allow(dead_code)]
pub async fn create_academic_level(app: &TestApp, token: &str) -> uuid::Uuid {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    let body = serde_json::json!({
        "level_number": 1000 + (uuid::Uuid::new_v4().as_u128() % 9000) as i16,
        "name": format!("Nivel {}", uuid::Uuid::new_v4()),
        "stage": "primary",
        "default_grading_scale": "quantitative_1_20"
    });

    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/academic-levels")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {token}"))
                .body(Body::from(body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(
        resp.status(),
        axum::http::StatusCode::CREATED,
        "create academic level failed"
    );
    let bytes = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("test assertion");
    json["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion")
}

/// Emite un token JWT válido para un usuario existente, usando el estado compartido.
#[allow(dead_code)]
pub fn mint_token(state: &AppState, user_id: uuid::Uuid, email: &str, role: &str) -> String {
    use stellaria_core::core::jwt::{Claims, encode_token};

    let claims = Claims::new(
        user_id,
        email,
        role,
        &state.config.jwt_issuer,
        &state.config.jwt_audience,
        state.config.jwt_expiration_hours,
    );
    encode_token(&claims, &state.jwt).expect("encode token")
}

/// Crea un empleado docente y un usuario vinculado, y devuelve el
/// token de login del docente. El director ya debe estar bootstrapeado
/// en la app. Helper central para tests del filtro `TeacherScope`.
#[allow(dead_code)]
pub async fn bootstrap_teacher(
    app: &TestApp,
    director_token: &str,
    email: &str,
    password: &str,
) -> (String, uuid::Uuid) {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    let (_, emp) = {
        use serde_json::json;
        let resp = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/employees")
                    .header("content-type", "application/json")
                    .header("Authorization", format!("Bearer {director_token}"))
                    .body(Body::from(
                        json!({
                            "person": {"first_names": "Doc", "last_names": "Ente"},
                            "employee_code": short_code("EMP"),
                            "employee_type": "teacher"
                        })
                        .to_string(),
                    ))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
        let status = resp.status();
        let bytes = http_body_util::BodyExt::collect(resp.into_body())
            .await
            .expect("test assertion")
            .to_bytes();
        let json: serde_json::Value =
            serde_json::from_slice(&bytes).expect("test assertion");
        (status, json)
    };
    let employee_id: uuid::Uuid = emp["id"]
        .as_str()
        .expect("test assertion")
        .parse()
        .expect("test assertion");

    {
        use serde_json::json;
        let resp = app
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/users")
                    .header("content-type", "application/json")
                    .header("Authorization", format!("Bearer {director_token}"))
                    .body(Body::from(
                        json!({
                            "employee_id": employee_id,
                            "email": email,
                            "password": password,
                            "status": "active"
                        })
                        .to_string(),
                    ))
                    .expect("test assertion"),
            )
            .await
            .expect("test assertion");
        assert_eq!(resp.status(), axum::http::StatusCode::CREATED);
    }

    let login_body = serde_json::json!({
        "email": email,
        "password": password
    });
    let resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(login_body.to_string()))
                .expect("test assertion"),
        )
        .await
        .expect("test assertion");
    assert_eq!(
        resp.status(),
        axum::http::StatusCode::OK,
        "teacher login failed"
    );
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .expect("test assertion")
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).expect("test assertion");
    assert_eq!(
        json["role"].as_str().expect("test assertion"),
        "teacher",
        "expected role 'teacher' from login"
    );
    let token = json["token"].as_str().expect("test assertion").to_string();
    (token, employee_id)
}
