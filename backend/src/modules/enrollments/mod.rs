// Inscripciones de alumnos, asignaciones de profesores a secciones.
// Esta fase implementa subjects. Las demás entidades (courses,
// course_subjects, teacher_assignments, enrollments) se añaden en commits
// posteriores del PR de Fase 1.

pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{get, post},
};

use crate::core::state::AppState;

/// Router de la fase 1. Las rutas son relativas; el prefijo `/api/v1`
/// lo añade `main.rs` al componer el router raíz.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/subjects", post(controllers::create_subject))
        .route("/subjects", get(controllers::list_subjects))
        .route("/subjects/{id}", get(controllers::get_subject))
        .route(
            "/subjects/{id}",
            axum::routing::delete(controllers::delete_subject),
        )
}
