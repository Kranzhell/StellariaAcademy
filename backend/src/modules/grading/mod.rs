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
        .route("/grades", post(controllers::create_grade))
        .route("/grades", get(controllers::list_grades))
        .route("/grades/{id}", get(controllers::get_grade))
        .route(
            "/grades/{id}",
            axum::routing::patch(controllers::supersede_grade),
        )
        .route(
            "/grades/{id}",
            axum::routing::delete(controllers::void_grade),
        )
        .route("/term-results", post(controllers::create_term_result))
        .route("/term-results", get(controllers::list_term_results))
        .route("/term-results/{id}", get(controllers::get_term_result))
}
