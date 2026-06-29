// Evaluaciones, notas y resultados. Esta fase implementa evaluations.
// student_evaluation_grades y term_subject_results se añaden en commits
// posteriores del mismo PR.

pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{get, post},
};

use crate::core::state::AppState;

/// Router de Fase 3. Las rutas son relativas; el prefijo `/api/v1`
/// lo añade `main.rs` al componer el router raíz.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/evaluations", post(controllers::create_evaluation))
        .route("/evaluations", get(controllers::list_evaluations))
        .route("/evaluations/{id}", get(controllers::get_evaluation))
        .route(
            "/evaluations/{id}",
            axum::routing::delete(controllers::delete_evaluation),
        )
}
