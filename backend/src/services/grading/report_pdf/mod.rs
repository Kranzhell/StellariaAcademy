
pub mod context;
pub mod engine;

use chrono::{NaiveDate, Utc};
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    errors,
    models::courses,
    services::{
        grading::access::GradingAccess,
        school_profile::{LogoAsset, cached},
    },
    core::dto::grading::report_card::MAX_BATCH_REPORT_CARDS,
};

pub struct PdfFile {
    pub bytes: Vec<u8>,
    pub filename: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BatchRange {
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

pub async fn enrollment_pdf(
    ctx: &AppContext,
    enrollment_id: Uuid,
    term_id: Uuid,
    access: &GradingAccess,
) -> Result<PdfFile> {
    let enrollment = crate::services::enrollments::find_live_enrollment(&ctx.db, enrollment_id).await?;
    let (course, _) = crate::services::enrollments::find_active_course_with_level(&ctx.db, enrollment.course_id).await?;
    ensure_course_access(&course, access)?;

    let profile = cached(ctx).await?;
    let institution = context::InstitutionContext::from(profile.as_ref());
    let today = Utc::now().date_naive();
    let data = context::for_enrollment(ctx, enrollment_id, term_id, today, &institution).await?;
    let report = data
        .reports
        .first()
        .expect("el boletín individual siempre tiene un reporte");
    let filename = format!(
        "boletin-{}-lapso-{}.pdf",
        safe_name(&report.student_code),
        report.term_number
    );
    render(data, filename, today, profile.logo.clone()).await
}

pub async fn course_pdf(
    ctx: &AppContext,
    course_id: Uuid,
    term_id: Uuid,
    access: &GradingAccess,
    range: &BatchRange,
) -> Result<PdfFile> {
    let (course, _) = crate::services::enrollments::find_active_course_with_level(&ctx.db, course_id).await?;
    ensure_course_access(&course, access)?;

    if range.limit.is_none() {
        let total = crate::services::enrollments::count_reportable_in_course(&ctx.db, course_id).await?;
        if total > MAX_BATCH_REPORT_CARDS {
            return Err(errors::too_many_enrollments(MAX_BATCH_REPORT_CARDS));
        }
    }

    let profile = cached(ctx).await?;
    let institution = context::InstitutionContext::from(profile.as_ref());
    let today = Utc::now().date_naive();
    let data = context::for_course(ctx, course_id, term_id, today, &institution, range).await?;
    let term_number = data
        .reports
        .first()
        .map(|report| report.term_number)
        .unwrap_or(1);
    let filename = format!(
        "boletines-seccion-{}-lapso-{}.pdf",
        safe_name(&course.section),
        term_number
    );
    render(data, filename, today, profile.logo.clone()).await
}

fn ensure_course_access(course: &courses::Model, access: &GradingAccess) -> Result<()> {
    if access.is_teacher() && !access.is_homeroom_of(course.id) {
        return Err(errors::forbidden());
    }
    Ok(())
}

async fn render(
    data: context::PdfData,
    filename: String,
    today: NaiveDate,
    logo: Option<LogoAsset>,
) -> Result<PdfFile> {
    let json = serde_json::to_string(&data).map_err(|error| {
        tracing::error!(message = %error, "no se pudo serializar el contexto del boletín");
        errors::internal_error()
    })?;
    let bytes = tokio::task::spawn_blocking(move || engine::render_pdf(json, today, logo))
        .await
        .map_err(|error| {
            tracing::error!(message = %error, "falló la tarea de compilación Typst");
            errors::internal_error()
        })?
        .map_err(|message| {
            tracing::error!(message = %message, "falló la compilación del boletín");
            errors::internal_error()
        })?;
    Ok(PdfFile { bytes, filename })
}

fn safe_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "boletin".to_owned()
    } else {
        cleaned
    }
}
