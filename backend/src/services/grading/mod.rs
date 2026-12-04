
pub mod access;
pub mod annual;
pub mod audit_summary;
pub mod calc;
pub mod evaluations;
pub mod gradebook;
pub mod grades;
pub mod preschool;
pub mod report_card;
pub mod report_pdf;
pub mod scope;
mod summaries;
pub mod term_results;

pub use annual::ensure_annual_results_for_year;
pub use term_results::ensure_primary_results_for_term;

use loco_rs::prelude::*;

use crate::{
    errors,
    models::{academic_levels, academic_terms},
    services::enrollments::ensure_year_open,
};

pub(crate) struct CourseSubjectContext {
    pub course_subject: crate::models::course_subjects::Model,
    pub course: crate::models::courses::Model,
    pub level: academic_levels::Model,
}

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

pub(crate) async fn begin_txn(ctx: &AppContext) -> Result<sea_orm::DatabaseTransaction> {
    Ok(ctx.db.begin().await?)
}
