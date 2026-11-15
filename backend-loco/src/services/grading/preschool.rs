//! Cierre descriptivo de lapso para Preescolar.
//!
//! Preescolar no usa números ni letras de aplazamiento: el docente aporta un
//! resumen descriptivo por estudiante y el servicio lo persiste como resultado
//! de lapso, sin exigir pesos porcentuales.

use std::collections::HashSet;

use loco_rs::prelude::*;
use sea_orm::ConnectionTrait;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use uuid::Uuid;

use crate::{
    errors,
    services::grading::term_results::{TermValues, list_active_enrollments, upsert_result},
    views::grading::{TermCalculationResponse, TermResultEntry},
};

/// Persiste los resúmenes descriptivos del lapso de Preescolar.
///
/// # Errors
///
/// `400` si no se envía ningún resumen; `409 enrollment_not_active` si una
/// entrada no corresponde a una matrícula activa del curso.
pub(crate) async fn calculate_descriptive(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    entries: &[TermResultEntry],
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<TermCalculationResponse> {
    if entries.is_empty() {
        return Err(errors::validation_error(
            "preschool term results require at least one descriptive_summary entry",
        ));
    }

    let enrollments = list_active_enrollments(db, course_id).await?;
    let active: HashSet<Uuid> = enrollments.iter().map(|enrollment| enrollment.id).collect();
    for entry in entries {
        if !active.contains(&entry.enrollment_id) {
            return Err(errors::business_conflict(
                "enrollment_not_active",
                "The student does not have an active enrollment in this course",
            ));
        }
    }

    let mut calculated = 0_u64;
    for entry in entries {
        upsert_result(
            db,
            entry.enrollment_id,
            course_subject_id,
            term_id,
            TermValues::Descriptive(entry.descriptive_summary.trim().to_string()),
            actor,
            now,
        )
        .await?;
        calculated += 1;
    }
    let skipped = active.len().saturating_sub(calculated as usize) as u64;
    Ok(TermCalculationResponse {
        calculated,
        skipped,
    })
}
