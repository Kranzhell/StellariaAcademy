pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{delete, get, patch, post},
};

use crate::core::state::AppState;

/// Router de identidad. Las rutas son relativas; el prefijo `/api/v1`
/// lo añade `main.rs` al componer el router raíz.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/bootstrap", post(controllers::bootstrap))
        .route("/auth/login", post(controllers::login))
        .route("/users", post(controllers::create_user))
        .route("/users", get(controllers::list_users))
        .route("/users/{id}", get(controllers::get_user))
        .route("/users/{id}", patch(controllers::update_user))
        .route("/users/{id}", delete(controllers::delete_user))
        .route(
            "/users/{id}/password",
            post(controllers::admin_reset_password),
        )
}
