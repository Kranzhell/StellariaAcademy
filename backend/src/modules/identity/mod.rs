pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{Router, routing::post};

use crate::core::state::AppState;

/// Router de identidad. Las rutas son relativas; el prefijo `/api/v1`
/// lo añade `main.rs` al componer el router raíz.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/bootstrap", post(controllers::bootstrap))
        .route("/auth/login", post(controllers::login))
}
