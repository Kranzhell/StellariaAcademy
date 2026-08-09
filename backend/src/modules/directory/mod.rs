pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{delete, get, patch, post},
};

use crate::core::state::AppState;

/// Router del directorio de personas, empleados, estudiantes y representantes.
/// Las rutas son relativas; el prefijo `/api/v1` lo añade `main.rs`.
pub fn router() -> Router<AppState> {
    Router::new()
        // Personas
        .route("/people", post(controllers::create_person))
        .route("/people", get(controllers::list_people))
        .route("/people/{id}", get(controllers::get_person))
        .route("/people/{id}", delete(controllers::delete_person))
        .route("/people/{id}", patch(controllers::update_person))
        // Empleados
        .route("/employees", post(controllers::create_employee))
        .route("/employees", get(controllers::list_employees))
        .route("/employees/{id}", get(controllers::get_employee))
        .route("/employees/{id}", delete(controllers::delete_employee))
        .route("/employees/{id}", patch(controllers::update_employee))
        // Estudiantes
        .route("/students", post(controllers::create_student))
        .route("/students", get(controllers::list_students))
        .route("/students/{id}", get(controllers::get_student))
        .route("/students/{id}", delete(controllers::delete_student))
        .route("/students/{id}", patch(controllers::update_student))
        // Representantes
        .route("/guardians", post(controllers::create_guardian))
        .route("/guardians", get(controllers::list_guardians))
        .route("/guardians/{id}", get(controllers::get_guardian))
        .route("/guardians/{id}", delete(controllers::delete_guardian))
        .route("/guardians/{id}", patch(controllers::update_guardian))
        // Relación estudiante-representante
        .route("/students/{id}/guardians", post(controllers::link_guardian))
        .route(
            "/students/{id}/guardians",
            get(controllers::list_student_guardians),
        )
        .route(
            "/students/{student_id}/guardians/{guardian_id}",
            delete(controllers::unlink_guardian),
        )
}
