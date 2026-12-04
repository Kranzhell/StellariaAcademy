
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
        crate::services::enrollments::find_active_course_subject_by_id(db, course_subject_id)
            .await?
            .ok_or_else(|| errors::not_found_error("Course subject was not found"))?;
    let course =
        crate::services::enrollments::find_active_course_by_id(db, course_subject.course_id).await?.ok_or_else(|| errors::not_found_error("Course was not found"))?;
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

pub async fn subject_has_academic_usage(
    db: &impl sea_orm::ConnectionTrait,
    course_subject_id: uuid::Uuid,
) -> Result<bool> {
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    use crate::models::{
        _entities::{
            annual_subject_results, evaluations, student_evaluation_grades, term_subject_results,
        },
    };

    let live_evaluations = evaluations::Entity::find()
        .filter(evaluations::Column::CourseSubjectId.eq(course_subject_id))
        .filter(evaluations::Column::DeletedAt.is_null())
        .count(db)
        .await?;
    if live_evaluations > 0 {
        return Ok(true);
    }
    let grades = student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::CourseSubjectId.eq(course_subject_id))
        .count(db)
        .await?;
    if grades > 0 {
        return Ok(true);
    }
    let term_results = term_subject_results::Entity::find()
        .filter(term_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .count(db)
        .await?;
    if term_results > 0 {
        return Ok(true);
    }
    let annual_results = annual_subject_results::Entity::find()
        .filter(annual_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .count(db)
        .await?;
    Ok(annual_results > 0)
}

pub async fn count_draft_evaluations_for_term(
    db: &impl sea_orm::ConnectionTrait,
    term_id: uuid::Uuid,
) -> Result<u64> {
    Ok(crate::models::evaluations::Entity::find()
        .filter(crate::models::evaluations::Column::TermId.eq(term_id))
        .filter(
            crate::models::evaluations::Column::Status
                .eq(crate::models::_entities::sea_orm_active_enums::EvaluationStatus::Draft),
        )
        .filter(crate::models::evaluations::Column::DeletedAt.is_null())
        .count(db)
        .await?)
}

pub async fn count_enrollments_without_term_result(
    db: &impl sea_orm::ConnectionTrait,
    year_id: uuid::Uuid,
    term_id: uuid::Uuid,
) -> Result<u64> {
    use sea_orm::{JoinType, RelationTrait, sea_query::{Expr, ExprTrait}};

    use crate::models::{
        _entities::{
            course_subjects, courses, enrollments, term_subject_results,
            sea_orm_active_enums::GradingRegimeType,
        },
        academic_levels,
    };

    Ok(enrollments::Entity::find()
        .filter(crate::services::enrollments::directory_enrollment_status_condition(true))
        .filter(enrollments::Column::DeletedAt.is_null())
        .join(JoinType::InnerJoin, enrollments::Relation::Courses.def())
        .filter(courses::Column::SchoolYearId.eq(year_id))
        .filter(courses::Column::DeletedAt.is_null())
        .join(JoinType::InnerJoin, courses::Relation::AcademicLevels.def())
        .filter(academic_levels::Column::GradingRegime.eq(GradingRegimeType::QualitativePrimary))
        .join(JoinType::InnerJoin, courses::Relation::CourseSubjects.def())
        .filter(course_subjects::Column::DeletedAt.is_null())
        .join(
            JoinType::LeftJoin,
            course_subjects::Relation::TermSubjectResults
                .def()
                .on_condition(move |_left, right| {
                    sea_orm::Condition::all()
                        .add(<Expr as ExprTrait>::eq(
                            Expr::col((
                                right.clone(),
                                term_subject_results::Column::EnrollmentId,
                            )),
                            Expr::col((
                                enrollments::Entity,
                                enrollments::Column::Id,
                            )),
                        ))
                        .add(<Expr as ExprTrait>::eq(
                            Expr::col((right, term_subject_results::Column::TermId)),
                            term_id,
                        ))
                }),
        )
        .filter(term_subject_results::Column::Id.is_null())
        .count(db)
        .await?)
}
