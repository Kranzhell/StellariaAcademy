use axum::{Router, routing::post};
use dotenvy::dotenv;
use education_backend::{
    config::{database, environment::AppConfig},
    core::state::{AppState, JwtKeys},
    modules::identity::controllers,
};
use std::net::SocketAddr;
use tower_http::trace::TraceLayer;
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
        jwt: JwtKeys::new(&config.jwt_secret),
        config: config.clone(),
    };

    let app = Router::new()
        .route("/auth/bootstrap", post(controllers::bootstrap))
        .route("/auth/login", post(controllers::login))
        .with_state(state)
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
