//! Reparación anual de Bachillerato.
//!
//! Solo se aplica a un resultado anual en `in_remediation` y régimen
//! `quantitative_1_20`. La nota de reparación `>= 10` aprueba
//! (`passed_remediation`); por debajo reproeba (`failed`). En ambos casos
//! `final_grade` se actualiza al `CEIL` de la nota de reparación, tal como se
//! decidió para la definitiva anual.

use loco_rs::prelude::*;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue, EntityTrait, QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{AnnualResultStatus, GradingRegimeType},
        annual_subject_results::{ActiveModel, Model},
    },
    services::{
        audit::{self, action},
        directory::trimmed_opt,
        enrollments::ensure_year_open,
        grading::{
            access::GradingAccess, begin_txn, calc::ceil_grade, calc::decimal_from_f64,
            load_course_subject_context,
        },
    },
    views::grading::{AnnualResultResponse, RemediationRequest, annual_status_to_str},
};

/// Aplica la reparación y actualiza la definitiva anual.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si el resultado anual no existe; `409
/// school_year_closed`, `409 remediation_regime_invalid` o `409
/// annual_result_not_in_remediation`; `400` si la nota está fuera de rango.
pub async fn apply(
    ctx: &AppContext,
    annual_result_id: Uuid,
    req: &RemediationRequest,
    access: &GradingAccess,
) -> Result<AnnualResultResponse> {
    let model = Model::find_by_id(&ctx.db, annual_result_id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    if context.level.grading_regime != GradingRegimeType::Quantitative120 {
        return Err(errors::business_conflict(
            "remediation_regime_invalid",
            "Remediation is only available for the high_school grading regime",
        ));
    }
    if model.status != AnnualResultStatus::InRemediation {
        return Err(errors::business_conflict(
            "annual_result_not_in_remediation",
            "The annual result is not in remediation",
        ));
    }
    let remediation_grade = decimal_from_f64(req.remediation_grade)
        .ok_or_else(|| errors::validation_error("remediation_grade is not a valid decimal"))?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    let Some(current) = crate::models::annual_subject_results::Entity::find_by_id(annual_result_id)
        .lock_exclusive()
        .one(&txn)
        .await?
    else {
        return Err(errors::not_found_error("Annual result was not found"));
    };
    if current.status != AnnualResultStatus::InRemediation {
        return Err(errors::business_conflict(
            "annual_result_not_in_remediation",
            "The annual result is not in remediation",
        ));
    }

    let final_grade = ceil_grade(remediation_grade);
    let status = if remediation_grade >= Decimal::TEN {
        AnnualResultStatus::PassedRemediation
    } else {
        AnnualResultStatus::Failed
    };
    let previous_status = current.status;
    let previous_final_grade = current.final_grade;
    let mut active: ActiveModel = current.into();
    active.status = ActiveValue::Set(status);
    active.final_grade = ActiveValue::Set(Some(final_grade));
    active.remediation_grade = ActiveValue::Set(Some(remediation_grade));
    active.remediation_date = ActiveValue::Set(Some(
        req.remediation_date
            .unwrap_or_else(|| chrono::Utc::now().date_naive()),
    ));
    active.remediation_notes = ActiveValue::Set(trimmed_opt(&req.remediation_notes));
    active.closed_at = ActiveValue::Set(Some(now));
    active.closed_by_employee_id = ActiveValue::Set(access.actor_employee_id());
    let updated = active.update(&txn).await?;
    let event = audit::AuditEvent::new(
        "annual_subject_results",
        updated.id,
        action::ANNUAL_REMEDIATION_APPLIED,
    )
    .before(serde_json::json!({
        "status": annual_status_to_str(previous_status),
        "final_grade": previous_final_grade,
    }))
    .after(serde_json::json!({
        "status": annual_status_to_str(updated.status),
        "remediation_grade": updated.remediation_grade,
        "final_grade": updated.final_grade,
    }));
    let event = match updated.remediation_notes.as_deref() {
        Some(notes) => event.reason(notes),
        None => event,
    };
    audit::record(&txn, &access.audit_actor(), &event).await?;
    txn.commit().await?;
    Ok(AnnualResultResponse::from_parts(
        &updated,
        access.via_homeroom_view(&context.course_subject),
    ))
}
