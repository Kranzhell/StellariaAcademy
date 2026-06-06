use axum::{routing::{get, post}, Router};
use dotenvy::dotenv;
use education_backend::{core::state::AppState, modules::identity::controllers};
use sea_orm::Database;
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

    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env");
    let db = Database::connect(&database_url).await?;
    tracing::info!("Conectado a la DB con éxito");

    let state = AppState { db };
    let app = Router::new()
        .route("/", get(education_backend::hello_world))
        .route("/auth/bootstrap", post(controllers::bootstrap))
        .route("/auth/login", post(controllers::login))
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], 3000));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Servidor escuchando en http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
