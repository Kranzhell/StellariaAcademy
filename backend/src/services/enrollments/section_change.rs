//! Cambio de sección de una matrícula viva (ADR-0027).
//!
//! Solo dentro del mismo año y nivel, con año abierto y cupo disponible. Se
//! bloquea si la matrícula ya tiene notas, resultados de lapso o definitivas:
//! esos registros apuntan a las materias del curso origen y mover la matrícula
//! sin re-mapearlos dejaría el gradebook y el boletín inconsistentes.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        annual_subject_results, courses, enrollments, student_evaluation_grades,
        term_subject_results,
    },
    services::{
        audit::{self, AuditActor, AuditEvent, action},
        enrollments::{
            begin_txn, ensure_year_open, load_course_any, load_course_summary,
            load_course_with_level, load_student_summary, lock_school_year,
        },
    },
    views::enrollments::{ChangeSectionRequest, EnrollmentResponse},
};

/// Mueve una matrícula a otra sección del mismo nivel y año escolar.
///
/// # Errors
///
/// `404` si la matrícula o el curso destino no existen; `400` si el destino es
/// el mismo curso, de otro año o de otro nivel; `409 school_year_closed`,
/// `409 enrollment_has_grades`, `409 course_capacity_exceeded` y
/// `409 student_already_enrolled_in_course`.
pub async fn change_section(
    ctx: &AppContext,
    id: Uuid,
    req: &ChangeSectionRequest,
    actor: &AuditActor,
) -> Result<EnrollmentResponse> {
    let enrollment = enrollments::Model::find_live_by_id(&ctx.db, id).await?;
    let source = load_course_any(&ctx.db, enrollment.course_id).await?;
    ensure_year_open(&ctx.db, source.school_year_id).await?;
    let (target, _level) = load_course_with_level(&ctx.db, req.course_id).await?;

    if target.id == source.id {
        return Err(errors::validation_error(
            "target course must differ from the current course",
        ));
    }
    if target.school_year_id != source.school_year_id {
        return Err(errors::validation_error(
            "target course must belong to the same school year",
        ));
    }
    if target.academic_level_id != source.academic_level_id {
        return Err(errors::validation_error(
            "target course must belong to the same academic level",
        ));
    }

    let txn = begin_txn(ctx).await?;
    lock_school_year(&txn, source.school_year_id).await?;

    if student_evaluation_grades::Model::exists_for_enrollment(&txn, id).await?
        || term_subject_results::Model::exists_for_enrollment(&txn, id).await?
        || annual_subject_results::Model::exists_for_enrollment(&txn, id).await?
    {
        return Err(errors::business_conflict(
            "enrollment_has_grades",
            "The enrollment already has grades in the current section",
        ));
    }

    // Serializa el cupo del curso destino frente a otras escrituras concurrentes.
    courses::Entity::find_by_id(target.id)
        .lock_exclusive()
        .one(&txn)
        .await?;
    if enrollments::Model::find_active_for_student_in_course(
        &txn,
        enrollment.student_id,
        target.id,
        Some(id),
    )
    .await?
    .is_some()
    {
        return Err(errors::business_conflict(
            "student_already_enrolled_in_course",
            "The student already has an active enrollment in this course",
        ));
    }
    let active = enrollments::Model::count_active_in_course(&txn, target.id).await?;
    if active >= u64::try_from(target.max_capacity).unwrap_or(0) {
        return Err(errors::business_conflict(
            "course_capacity_exceeded",
            "The course has reached its maximum capacity",
        ));
    }

    let mut active_model: enrollments::ActiveModel = enrollment.into();
    active_model.course_id = ActiveValue::Set(target.id);
    let updated = active_model.update(&txn).await?;

    audit::record(
        &txn,
        actor,
        &AuditEvent::new("enrollments", id, action::ENROLLMENT_SECTION_CHANGED)
            .before(serde_json::json!({ "course_id": source.id }))
            .after(serde_json::json!({ "course_id": target.id })),
    )
    .await?;
    txn.commit().await?;

    let student = crate::models::students::Entity::find_by_id(updated.student_id)
        .one(&ctx.db)
        .await?;
    Ok(EnrollmentResponse::from_parts(
        &updated,
        match student {
            Some(student) => Some(load_student_summary(&ctx.db, &student).await?),
            None => None,
        },
        Some(load_course_summary(&ctx.db, &target).await?),
    ))
}
