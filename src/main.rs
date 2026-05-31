use axum::{routing::get, Router};
use dotenvy::dotenv;
use sea_orm::{Database, DatabaseConnection, DbErr};

#[tokio::main]
async fn main() {
    dotenv().ok();

    if let Err(err) = db_connect().await {
        eprintln!("Error al conectar a la DB: {err}");
    }

    let app = Router::new().route("/", get(hello_world));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("No se pudo abrir el puerto 3000");

    println!("Servidor escuchando en http://0.0.0.0:3000");
    axum::serve(listener, app)
        .await
        .expect("Fallo al iniciar el servidor");
}

async fn db_connect() -> Result<DatabaseConnection, DbErr> {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let db = Database::connect(&database_url).await?;
    println!("Conectado a la DB con exito.");
    Ok(db)
}

async fn hello_world() -> &'static str {
    "Hello, world!"
}