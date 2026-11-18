//! Casos de uso del calendario académico: lapsos.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait, TransactionTrait};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::SchoolYearStatus,
        academic_terms::{self, ActiveModel as TermActive, Model as AcademicTerm},
        school_years::Model as SchoolYear,
    },
    services::audit::{self, AuditActor, action},
    views::academic_calendar::{AcademicTermResponse, UpdateTermRequest},
};

/// Lista los lapsos de un año escolar.
///
/// # Errors
///
/// Cuando el año no existe o falla la consulta.
pub async fn list(ctx: &AppContext, year_id: Uuid) -> Result<Vec<AcademicTermResponse>> {
    SchoolYear::find_by_uuid(&ctx.db, year_id).await?;
    let terms = AcademicTerm::list_by_year(&ctx.db, year_id).await?;
    Ok(terms.iter().map(AcademicTermResponse::from).collect())
}

/// Devuelve un lapso concreto de un año escolar.
///
/// # Errors
///
/// Cuando el año o el lapso no existen, o el lapso no pertenece al año.
pub async fn get(ctx: &AppContext, year_id: Uuid, term_id: Uuid) -> Result<AcademicTermResponse> {
    let term = AcademicTerm::find_in_year(&ctx.db, year_id, term_id).await?;
    Ok(AcademicTermResponse::from(&term))
}

/// Edita fechas y apertura de un lapso.
///
/// Invariantes: el lapso debe quedar contenido en su año y no puede solaparse
/// con otro lapso del mismo año. Un año `closed` no admite ediciones.
///
/// # Errors
///
/// Cuando el año está cerrado, las fechas salen del año, se solapan con otro
/// lapso, o faltan el año o el lapso.
pub async fn update(
    ctx: &AppContext,
    year_id: Uuid,
    term_id: Uuid,
    req: &UpdateTermRequest,
    actor: &AuditActor,
) -> Result<AcademicTermResponse> {
    let year = SchoolYear::find_by_uuid(&ctx.db, year_id).await?;
    if year.status == SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "school_year_closed",
            "Terms of a closed school year cannot be edited",
        ));
    }

    let term = AcademicTerm::find_in_year(&ctx.db, year_id, term_id).await?;

    if req.start_date.is_none()
        && req.end_date.is_none()
        && req.is_open.is_none()
        && req.force_open.is_none()
    {
        return Ok(AcademicTermResponse::from(&term));
    }

    let new_start = req.start_date.unwrap_or(term.start_date);
    let new_end = req.end_date.unwrap_or(term.end_date);
    if new_end < new_start {
        return Err(errors::validation_error(
            "end_date must be greater than or equal to start_date",
        ));
    }

    // Contención en el año escolar.
    if new_start < year.start_date || new_end > year.end_date {
        return Err(errors::business_rule(
            "term_out_of_school_year",
            "Term dates must stay within the school year range",
        ));
    }

    // Anti-solape con los otros dos lapsos del año.
    if AcademicTerm::find_overlapping_in_year(&ctx.db, year_id, new_start, new_end, Some(term_id))
        .await?
        .is_some()
    {
        return Err(errors::business_conflict(
            "term_overlap",
            "The date range overlaps with another term of the same school year",
        ));
    }

    let previous_force_open = term.force_open;
    let force_open_changed = req
        .force_open
        .is_some_and(|value| value != previous_force_open);
    // Solo la transición abierto → cerrado dispara la consolidación de Primaria.
    let closing = req.is_open == Some(false) && term.is_open;

    let mut active: TermActive = term.into();
    active.start_date = ActiveValue::Set(new_start);
    active.end_date = ActiveValue::Set(new_end);
    if let Some(is_open) = req.is_open {
        active.is_open = ActiveValue::Set(is_open);
    }
    if let Some(force_open) = req.force_open {
        active.force_open = ActiveValue::Set(force_open);
    }

    let txn = ctx.db.begin().await?;
    // Serializa cierres concurrentes del mismo lapso.
    academic_terms::Entity::find_by_id(term_id)
        .lock_exclusive()
        .one(&txn)
        .await?;
    let updated = active.update(&txn).await?;
    if closing {
        crate::services::grading::term_results::ensure_primary_results_for_term(
            &txn,
            term_id,
            actor.employee_id,
            chrono::Utc::now().into(),
        )
        .await?;
    }
    if force_open_changed {
        audit::record(
            &txn,
            actor,
            &audit::AuditEvent::new(
                "academic_terms",
                updated.id,
                action::TERM_FORCE_OPEN_CHANGED,
            )
            .before(serde_json::json!({ "force_open": previous_force_open }))
            .after(serde_json::json!({ "force_open": updated.force_open })),
        )
        .await?;
    }
    txn.commit().await?;
    Ok(AcademicTermResponse::from(&updated))
}
