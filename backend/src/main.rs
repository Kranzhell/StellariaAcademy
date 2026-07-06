use axum::{Router, routing::get};
use dotenvy::dotenv;
use std::net::SocketAddr;
use stellaria_core::{
    config::{database, environment::AppConfig},
    core::{
        health,
        state::{AppState, JwtKeys},
    },
    modules::{academic_calendar, directory, enrollments, grading, identity, scheduling},
};
use tower_http::{
    cors::{AllowHeaders, AllowMethods, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sea_orm=warn,sqlx=warn")),
        )
        .init();

    let config = AppConfig::from_env()?;
    tracing::info!("Configuración cargada correctamente");
    let db = database::connect(&config).await?;
    tracing::info!("Conectado a la DB con éxito");

    let state = AppState {
        db,
        jwt: JwtKeys::new(&config.jwt_secret, &config.jwt_issuer, &config.jwt_audience),
        config: config.clone(),
    };

    let api = Router::new()
        .merge(identity::router())
        .merge(academic_calendar::router())
        .merge(directory::router())
        .merge(enrollments::router())
        .merge(scheduling::router())
        .merge(grading::router());

    let cors = build_cors_layer(&config);

    let app = Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .nest("/api/v1", api)
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let ip: std::net::IpAddr = config
        .server_host
        .parse()
        .map_err(|e| format!("invalid SERVER_HOST '{}': {e}", config.server_host))?;
    let addr = SocketAddr::from((ip, config.server_port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Servidor escuchando en http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn build_cors_layer(config: &AppConfig) -> CorsLayer {
    use tower_http::cors::AllowOrigin;

    let origins: Vec<_> = config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods(AllowMethods::list([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
        ]))
        .allow_headers(AllowHeaders::list([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
            axum::http::HeaderName::from_static("x-bootstrap-token"),
        ]))
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Senal de cierre recibida, apagando servidor");
}
