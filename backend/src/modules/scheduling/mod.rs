// Aulas y bloques horarios. Esta fase implementa classrooms.
// schedule_slots se añade en un commit posterior del mismo PR.

pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{get, patch, post},
};

use crate::core::state::AppState;

/// Router de Fase 2. Las rutas son relativas; el prefijo `/api/v1`
/// lo añade `main.rs` al componer el router raíz.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/classrooms", post(controllers::create_classroom))
        .route("/classrooms", get(controllers::list_classrooms))
        .route("/classrooms/{id}", get(controllers::get_classroom))
        .route(
            "/classrooms/{id}",
            axum::routing::delete(controllers::delete_classroom),
        )
        .route("/classrooms/{id}", patch(controllers::patch_classroom))
        .route("/schedule-slots", post(controllers::create_schedule_slot))
        .route("/schedule-slots", get(controllers::list_schedule_slots))
        .route("/schedule-slots/{id}", get(controllers::get_schedule_slot))
        .route(
            "/schedule-slots/{id}",
            axum::routing::delete(controllers::delete_schedule_slot),
        )
        .route(
            "/schedule-slots/{id}",
            patch(controllers::patch_schedule_slot),
        )
}
