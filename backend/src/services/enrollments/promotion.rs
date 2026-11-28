//! Promoción en lote por sección (ADR-0025).
//!
//! Traslada las matrículas `promoted`/`repeating` de un curso de un año cerrado
//! a un curso de un año `planned`/`active`. Omite egresados, bajas y a quien ya
//! tiene matrícula viva en el año destino. El `FOR UPDATE` sobre el curso
//! destino serializa el control de cupo; todo ocurre en una sola transacción.

use std::collections::HashSet;

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{EnrollmentStatus, SchoolYearStatus},
        courses, enrollments, school_years,
    },
    services::{
        audit::{self, AuditActor, action},
        enrollments::{begin_txn, status::PROMOTABLE_STATUSES},
    },
    views::enrollments::{PromoteBatchRequest, PromoteBatchResponse},
};

/// Promueve en lote la selección de estudiantes a la sección destino.
///
/// # Errors
///
/// `404` si algún curso o año no existe; `409 source_year_not_closed` si el año
/// de origen sigue abierto; `409 school_year_closed` si el destino está
/// cerrado; `409 course_capacity_exceeded` si no hay cupo; cualquier fallo de
/// base de datos (se revierte toda la operación).
pub async fn promote_batch(
    ctx: &AppContext,
    req: &PromoteBatchRequest,
    actor: &AuditActor,
) -> Result<PromoteBatchResponse> {
    let source = courses::Entity::find_by_id(req.source_course_id)
        .filter(courses::Column::DeletedAt.is_null())
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Source course was not found"))?;
    let target = courses::Entity::find_by_id(req.target_course_id)
        .filter(courses::Column::DeletedAt.is_null())
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Target course was not found"))?;

    let source_year = school_years::Entity::find_by_id(source.school_year_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Source school year was not found"))?;
    if source_year.status != SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "source_year_not_closed",
            "The source school year must be closed before promoting a cohort",
        ));
    }
    let target_year = school_years::Entity::find_by_id(target.school_year_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Target school year was not found"))?;
    if target_year.status == SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "school_year_closed",
            "The school year is closed; writes are not allowed",
        ));
    }

    let candidates = enrollments::Entity::find()
        .filter(enrollments::Column::CourseId.eq(source.id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .order_by_asc(enrollments::Column::Id)
        .all(&ctx.db)
        .await?;
    let selected: Option<HashSet<Uuid>> = req
        .enrollment_ids
        .as_ref()
        .map(|ids| ids.iter().copied().collect());

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    // Serializa el cupo del curso destino entre peticiones concurrentes.
    courses::Entity::find_by_id(target.id)
        .lock_exclusive()
        .one(&txn)
        .await?;
    let mut capacity = enrollments::Model::count_active_in_course(&txn, target.id).await?;
    let max_capacity = u64::try_from(target.max_capacity).unwrap_or(0);

    let mut response = PromoteBatchResponse {
        created: 0,
        skipped_already_enrolled: 0,
        skipped_graduated: 0,
        skipped_ineligible: 0,
        skipped_unselected: 0,
        created_enrollment_ids: Vec::new(),
    };

    for enrollment in candidates {
        if enrollment.status == EnrollmentStatus::Graduated {
            response.skipped_graduated += 1;
            continue;
        }
        if !PROMOTABLE_STATUSES.contains(&enrollment.status) {
            response.skipped_ineligible += 1;
            continue;
        }
        if selected
            .as_ref()
            .is_some_and(|ids| !ids.contains(&enrollment.id))
        {
            response.skipped_unselected += 1;
            continue;
        }
        if enrollments::Model::find_any_live_for_student_in_year(
            &txn,
            enrollment.student_id,
            target.school_year_id,
        )
        .await?
        .is_some()
        {
            response.skipped_already_enrolled += 1;
            continue;
        }
        if capacity >= max_capacity {
            return Err(errors::business_conflict(
                "course_capacity_exceeded",
                "The course has reached its maximum capacity",
            ));
        }
        let created = enrollments::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            student_id: ActiveValue::Set(enrollment.student_id),
            school_year_id: ActiveValue::Set(target.school_year_id),
            course_id: ActiveValue::Set(target.id),
            status: ActiveValue::Set(EnrollmentStatus::Active),
            enrollment_date: ActiveValue::Set(today),
            withdrawal_date: ActiveValue::Set(None),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
            deleted_at: ActiveValue::Set(None),
        }
        .insert(&txn)
        .await?;
        response.created_enrollment_ids.push(created.id);
        response.created += 1;
        capacity += 1;
    }

    audit::record(
        &txn,
        actor,
        &audit::AuditEvent::new(
            "school_years",
            target.school_year_id,
            action::ENROLLMENT_PROMOTED_BATCH,
        )
        .after(serde_json::json!({
            "source_course_id": source.id,
            "target_course_id": target.id,
            "created": response.created,
        })),
    )
    .await?;
    txn.commit().await?;
    Ok(response)
}
