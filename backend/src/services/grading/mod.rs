//! Servicios de calificaciones (Fase 6a: evaluaciones, notas y cierre de lapso).
//!
//! Cada submódulo cubre un caso de uso y recibe `AppContext` + un
//! [`GradingAccess`] ya resuelto por el controlador; nunca conocen extractores
//! HTTP ni códigos de estado. La ventana temporal (año/lapso) y el régimen de
//! calificación se validan aquí, no en los controladores.

pub mod access;
pub mod annual;
pub mod audit_summary;
pub mod calc;
pub mod evaluations;
pub mod gradebook;
pub mod grades;
pub mod preschool;
pub mod remediation;
pub mod report_card;
pub mod report_pdf;
pub mod scope;
mod summaries;
pub mod term_results;

use loco_rs::prelude::*;

use crate::{
    errors,
    models::{academic_levels, academic_terms},
    services::enrollments::ensure_year_open,
};

/// Materia de curso con su curso y nivel: contexto compartido de grading.
pub(crate) struct CourseSubjectContext {
    pub course_subject: crate::models::course_subjects::Model,
    pub course: crate::models::courses::Model,
    pub level: academic_levels::Model,
}

/// Carga la materia de curso activa, su curso activo y el nivel académico
/// (fuente del régimen de calificación).
///
/// # Errors
///
/// `404` si la materia de curso, el curso o el nivel no existen o están
/// borrados.
pub(crate) async fn load_course_subject_context(
    db: &impl sea_orm::ConnectionTrait,
    course_subject_id: uuid::Uuid,
) -> Result<CourseSubjectContext> {
    let course_subject =
        crate::models::course_subjects::Model::find_active_by_id(db, course_subject_id).await?;
    let course =
        crate::models::courses::Model::find_active_by_id(db, course_subject.course_id).await?;
    let level = academic_levels::Entity::find_by_id(course.academic_level_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Academic level was not found"))?;
    Ok(CourseSubjectContext {
        course_subject,
        course,
        level,
    })
}

/// Exige que el año esté abierto y que el lapso pertenezca a él y esté abierto
/// (o forzado abierto).
///
/// # Errors
///
/// `404` si el lapso no existe; `400` si pertenece a otro año; `409
/// school_year_closed` o `409 academic_term_closed`.
pub(crate) async fn ensure_grading_window(
    db: &impl sea_orm::ConnectionTrait,
    school_year_id: uuid::Uuid,
    term_id: uuid::Uuid,
) -> Result<academic_terms::Model> {
    ensure_year_open(db, school_year_id).await?;
    let term = academic_terms::Entity::find_by_id(term_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Academic term was not found"))?;
    if term.school_year_id != school_year_id {
        return Err(errors::validation_error(
            "term_id does not belong to the course's school year",
        ));
    }
    if !term.is_open && !term.force_open {
        return Err(errors::business_conflict(
            "academic_term_closed",
            "The academic term is closed; writes are not allowed",
        ));
    }
    Ok(term)
}

/// Abre una transacción de escritura del dominio.
///
/// # Errors
///
/// Cuando el pool no puede entregar una conexión.
pub(crate) async fn begin_txn(ctx: &AppContext) -> Result<sea_orm::DatabaseTransaction> {
    Ok(ctx.db.begin().await?)
}
