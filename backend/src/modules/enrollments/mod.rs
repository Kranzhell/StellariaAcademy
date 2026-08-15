// Inscripciones de alumnos, asignaciones de profesores a secciones.
// Fase 1 implementa los 5 dominios: subjects, courses,
// course_subjects, teacher_assignments y enrollments.

pub mod controllers;
pub mod dto;
pub mod repositories;
pub mod services;

use axum::{
    Router,
    routing::{get, patch, post},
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
        .route("/subjects/{id}", patch(controllers::patch_subject))
        .route("/courses", post(controllers::create_course))
        .route("/courses", get(controllers::list_courses))
        .route("/courses/{id}", get(controllers::get_course))
        .route("/courses/{id}", patch(controllers::patch_course))
        .route(
            "/courses/{id}",
            axum::routing::delete(controllers::delete_course),
        )
        .route(
            "/courses/{course_id}/subjects",
            post(controllers::create_course_subject),
        )
        .route(
            "/courses/{course_id}/subjects",
            get(controllers::list_course_subjects),
        )
        .route(
            "/courses/{course_id}/subjects/{subject_id}",
            axum::routing::delete(controllers::delete_course_subject),
        )
        .route(
            "/courses/{course_id}/subjects/{subject_id}",
            patch(controllers::patch_course_subject),
        )
        .route(
            "/teacher-assignments",
            post(controllers::create_teacher_assignment),
        )
        .route(
            "/teacher-assignments",
            get(controllers::list_teacher_assignments),
        )
        .route(
            "/teacher-assignments/{id}",
            get(controllers::get_teacher_assignment),
        )
        .route(
            "/teacher-assignments/{id}",
            axum::routing::delete(controllers::delete_teacher_assignment),
        )
        .route(
            "/teacher-assignments/{id}",
            patch(controllers::patch_teacher_assignment),
        )
        .route("/enrollments", post(controllers::create_enrollment))
        .route("/enrollments", get(controllers::list_enrollments))
        .route("/enrollments/{id}", get(controllers::get_enrollment))
        .route("/enrollments/{id}", patch(controllers::patch_enrollment))
        .route(
            "/enrollments/{id}",
            axum::routing::delete(controllers::delete_enrollment),
        )
}
