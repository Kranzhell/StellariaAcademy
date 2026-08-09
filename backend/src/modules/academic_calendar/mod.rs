pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{get, patch, post},
};

use crate::core::state::AppState;

/// Router de calendario académico. Las rutas son relativas; el prefijo
/// `/api/v1` lo añade `main.rs` al componer el router raíz.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/school-years", post(controllers::create_school_year))
        .route("/school-years", get(controllers::list_school_years))
        .route("/school-years/{id}", get(controllers::get_school_year))
        .route("/school-years/{id}", patch(controllers::update_school_year))
        .route(
            "/school-years/{id}/terms",
            post(controllers::create_academic_term),
        )
        .route(
            "/school-years/{id}/terms",
            get(controllers::list_academic_terms),
        )
        .route(
            "/school-years/{id}/terms/{termId}",
            get(controllers::get_academic_term),
        )
        .route(
            "/school-years/{id}/terms/{termId}",
            patch(controllers::update_academic_term),
        )
        .route("/academic-levels", post(controllers::create_academic_level))
        .route("/academic-levels", get(controllers::list_academic_levels))
        .route(
            "/academic-levels/{id}",
            get(controllers::get_academic_level),
        )
}
