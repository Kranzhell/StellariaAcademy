use loco_rs::cli;
use migration::Migrator;
use stellaria_core::app::App;

#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    // Carga `backend-loco/.env` si existe (mismo flujo que el backend legacy).
    dotenvy::dotenv().ok();
    cli::main::<App, Migrator>().await
}
