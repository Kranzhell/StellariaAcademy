//! Generación de boletines PDF con Typst (Etapa 11).
//!
//! `context` construye los datos del boletín desde el dominio y `engine`
//! compila la plantilla en memoria. La autorización es la misma del boletín
//! integral: roles globales y, entre docentes, solo el Docente Guía del curso.

pub mod context;
pub mod engine;

use chrono::{NaiveDate, Utc};
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    errors,
    models::{courses, enrollments},
    services::{
        grading::access::GradingAccess,
        school_profile::{LogoAsset, cache},
    },
    views::grading::report_card::MAX_BATCH_REPORT_CARDS,
};

/// PDF listo para responder, con el nombre de archivo sugerido.
pub struct PdfFile {
    pub bytes: Vec<u8>,
    pub filename: String,
}

/// Rango opcional de matrículas incluidas en un lote de boletines.
#[derive(Debug, Clone, Copy, Default)]
pub struct BatchRange {
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

/// Boletín individual de una matrícula.
///
/// # Errors
///
/// `403` si el docente no es guía del curso; `404` si no existen la matrícula,
/// el curso o el lapso.
pub async fn enrollment_pdf(
    ctx: &AppContext,
    enrollment_id: Uuid,
    term_id: Uuid,
    access: &GradingAccess,
) -> Result<PdfFile> {
    let enrollment = enrollments::Model::find_live_by_id(&ctx.db, enrollment_id).await?;
    let (course, _) = courses::Model::find_active_with_level(&ctx.db, enrollment.course_id).await?;
    ensure_course_access(&course, access)?;

    let profile = cache::cached(ctx).await?;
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

/// Boletines de todos los estudiantes activos de una sección en un solo PDF.
///
/// # Errors
///
/// `403` si el docente no es guía del curso; `409 course_no_active_enrollments`
/// si no hay matrículas activas; el resto igual que [`enrollment_pdf`].
pub async fn course_pdf(
    ctx: &AppContext,
    course_id: Uuid,
    term_id: Uuid,
    access: &GradingAccess,
    range: &BatchRange,
) -> Result<PdfFile> {
    let (course, _) = courses::Model::find_active_with_level(&ctx.db, course_id).await?;
    ensure_course_access(&course, access)?;

    // Rechazo temprano: sin `limit` se descargaría el curso completo y el
    // contexto crecería sin cota. El COUNT es indexado y no carga filas.
    if range.limit.is_none() {
        let total = enrollments::Model::count_reportable_in_course(&ctx.db, course_id).await?;
        if total > MAX_BATCH_REPORT_CARDS {
            return Err(errors::too_many_enrollments(MAX_BATCH_REPORT_CARDS));
        }
    }

    let profile = cache::cached(ctx).await?;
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

/// Un nombre de archivo ASCII y sin separadores de ruta, apto para
/// `Content-Disposition`.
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
