//! Cierre anual por materia y lectura de resultados anuales.
//!
//! Reglas por régimen:
//! - **Primaria:** literal `A`–`E` consolidando las notas válidas de las
//!   evaluaciones `published`/`closed` de los 3 lapsos (`E=4, B=3, R=2, A=1`);
//!   `A..=D` aprueba y `E` aplaza. Nunca pasa por reparación.
//! - **Preescolar:** promoción descriptiva (`promoted`).
//!
//! El cierre exige que los 3 lapsos tengan resultado calculado para el
//! estudiante; quien no los tenga se omite y se reporta en `skipped`.

use std::collections::HashMap;

use loco_rs::prelude::*;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder, QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AnnualResultStatus, GradingRegimeType, QualitativeFinalLetter,
        },
        academic_levels, academic_terms,
        annual_subject_results::{ActiveModel, Model},
        course_subjects, student_evaluation_grades, term_subject_results,
    },
    services::{
        audit::{self, AuditActor, action},
        enrollments::ensure_year_open,
        grading::{
            CourseSubjectContext,
            access::GradingAccess,
            begin_txn,
            calc::{ebra_rank, final_letter_from_score, simple_average},
            load_course_subject_context,
            summaries::GradingIdentityLoader,
            term_results::list_active_enrollments,
        },
    },
    views::{
        common::Page,
        grading::{
            AnnualCalculationResponse, AnnualResultResponse, GradingPage, ListAnnualResultsQuery,
        },
    },
};

/// Calcula y cierra el resultado anual de todas las matrículas activas.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso no existe; `409
/// school_year_closed` o `409 annual_result_terms_incomplete` si el año no
/// tiene exactamente tres lapsos.
pub async fn calculate(
    ctx: &AppContext,
    course_subject_id: Uuid,
    access: &GradingAccess,
) -> Result<AnnualCalculationResponse> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    course_subjects::Entity::find_by_id(course_subject_id)
        .lock_exclusive()
        .one(&txn)
        .await?;
    let response = calculate_for_course_subject(
        &txn,
        &context,
        access.actor_employee_id(),
        &access.audit_actor(),
        now,
    )
    .await?;
    txn.commit().await?;
    Ok(response)
}

/// Consolidación anual de una materia dentro de una transacción ya abierta.
///
/// La lógica es pura de dominio: no valida permisos ni año abierto, para poder
/// reutilizarla tanto desde el endpoint de oficina como desde el cierre del año
/// escolar. El upsert es idempotente.
async fn calculate_for_course_subject(
    db: &impl ConnectionTrait,
    context: &CourseSubjectContext,
    actor: Option<Uuid>,
    audit_actor: &AuditActor,
    now: DateTimeWithTimeZone,
) -> Result<AnnualCalculationResponse> {
    let course_subject_id = context.course_subject.id;
    let terms = academic_terms::Entity::find()
        .filter(academic_terms::Column::SchoolYearId.eq(context.course.school_year_id))
        .order_by_asc(academic_terms::Column::TermNumber)
        .all(db)
        .await?;
    if terms.len() != 3 {
        return Err(errors::business_conflict(
            "annual_result_terms_incomplete",
            "The school year must have exactly three terms before closing the annual result",
        ));
    }

    let term_results =
        term_subject_results::Model::list_for_course_subject(db, course_subject_id).await?;
    let results_by_key: HashMap<(Uuid, Uuid), &term_subject_results::Model> = term_results
        .iter()
        .map(|result| ((result.enrollment_id, result.term_id), result))
        .collect();

    let grades =
        student_evaluation_grades::Model::list_valid_for_course_subject(db, course_subject_id)
            .await?;
    let mut letters_by_enrollment: HashMap<Uuid, Vec<Decimal>> = HashMap::new();
    for (grade, _) in grades {
        if let Some(letter) = grade.qualitative_ebra {
            letters_by_enrollment
                .entry(grade.enrollment_id)
                .or_default()
                .push(Decimal::from(ebra_rank(letter)));
        }
    }

    let mut calculated = 0_u64;
    let mut skipped = 0_u64;
    for enrollment in list_active_enrollments(db, context.course.id).await? {
        if collect_terms(&terms, &results_by_key, enrollment.id).is_none() {
            skipped += 1;
            continue;
        }
        let values = match context.level.grading_regime {
            GradingRegimeType::QualitativePrimary => {
                let Some(scores) = letters_by_enrollment.get(&enrollment.id) else {
                    skipped += 1;
                    continue;
                };
                let Some(regular_grade) = simple_average(scores) else {
                    skipped += 1;
                    continue;
                };
                let letter = final_letter_from_score(regular_grade);
                let status = if letter == QualitativeFinalLetter::E {
                    AnnualResultStatus::Failed
                } else {
                    AnnualResultStatus::Passed
                };
                AnnualValues {
                    status,
                    regular_grade: Some(regular_grade),
                    final_grade: None,
                    final_letter: Some(letter),
                }
            }
            // La variante cuantitativa es legacy del ENUM: no se produce desde
            // ADR-0021, pero el match debe ser exhaustivo.
            GradingRegimeType::Quantitative120 | GradingRegimeType::Descriptive => AnnualValues {
                status: AnnualResultStatus::Promoted,
                regular_grade: None,
                final_grade: None,
                final_letter: None,
            },
        };
        upsert_result(db, enrollment.id, course_subject_id, values, actor, now).await?;
        calculated += 1;
    }
    audit::record(
        db,
        audit_actor,
        &audit::AuditEvent::new(
            "course_subjects",
            course_subject_id,
            action::ANNUAL_RESULT_CALCULATED,
        )
        .after(serde_json::json!({
            "calculated": calculated,
            "skipped": skipped,
        })),
    )
    .await?;
    Ok(AnnualCalculationResponse {
        calculated,
        skipped,
    })
}

/// Consolida las definitivas de todas las materias vigentes de un año escolar.
///
/// Solo participan los niveles de Preescolar y Primaria; las filas legacy de
/// Bachillerato quedan fuera del alcance. Devuelve el total de filas escritas y
/// omitidas para que el llamador pueda informarlas.
///
/// # Errors
///
/// Cuando falla alguna consulta o el cálculo de una materia.
pub(crate) async fn ensure_annual_results_for_year(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    actor: Option<Uuid>,
    audit_actor: &AuditActor,
    now: DateTimeWithTimeZone,
) -> Result<AnnualCalculationResponse> {
    // El cierre automático no bloquea años atípicos: sin los 3 lapsos oficiales
    // no hay definitiva que consolidar (el endpoint explícito sí lo rechaza).
    let terms = academic_terms::Entity::find()
        .filter(academic_terms::Column::SchoolYearId.eq(school_year_id))
        .all(db)
        .await?;
    if terms.len() != 3 {
        return Ok(AnnualCalculationResponse {
            calculated: 0,
            skipped: 0,
        });
    }

    let pairs = course_subjects::Model::list_active_for_school_year(db, school_year_id).await?;
    let mut calculated = 0_u64;
    let mut skipped = 0_u64;
    for (course_subject, course) in pairs {
        let Some(course) = course else {
            continue;
        };
        let Some(level) = academic_levels::Entity::find_by_id(course.academic_level_id)
            .one(db)
            .await?
        else {
            continue;
        };
        if !matches!(
            level.grading_regime,
            GradingRegimeType::QualitativePrimary | GradingRegimeType::Descriptive
        ) {
            continue;
        }
        let context = CourseSubjectContext {
            course_subject,
            course,
            level,
        };
        let summary = calculate_for_course_subject(db, &context, actor, audit_actor, now).await?;
        calculated += summary.calculated;
        skipped += summary.skipped;
    }
    Ok(AnnualCalculationResponse {
        calculated,
        skipped,
    })
}

/// Lista los resultados anuales de una materia de curso.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso no existe.
pub async fn list(
    ctx: &AppContext,
    course_subject_id: Uuid,
    query: &ListAnnualResultsQuery,
    access: &GradingAccess,
) -> Result<GradingPage<AnnualResultResponse>> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let page = Model::paginate_for_course_subject(
        &ctx.db,
        course_subject_id,
        query.enrollment_id,
        &query.pagination,
    )
    .await?;
    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        page.page.iter().map(|model| model.enrollment_id),
    )
    .await?;
    Ok(GradingPage {
        page: Page::map(page, |model| {
            let mut response = AnnualResultResponse::from_parts(&model, via_homeroom_view);
            response.attach_identity(loader.student(model.enrollment_id), loader.context());
            response
        }),
        via_homeroom_view,
    })
}

/// Devuelve un resultado anual por id.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si no existe.
pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    access: &GradingAccess,
) -> Result<AnnualResultResponse> {
    let model = Model::find_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        [model.enrollment_id],
    )
    .await?;
    let mut response =
        AnnualResultResponse::from_parts(&model, access.via_homeroom_view(&context.course_subject));
    response.attach_identity(loader.student(model.enrollment_id), loader.context());
    Ok(response)
}

// ── Persistencia ───────────────────────────────────────────────────────────

struct AnnualValues {
    status: AnnualResultStatus,
    regular_grade: Option<Decimal>,
    final_grade: Option<i16>,
    final_letter: Option<QualitativeFinalLetter>,
}

fn collect_terms<'a>(
    terms: &'a [academic_terms::Model],
    results_by_key: &HashMap<(Uuid, Uuid), &'a term_subject_results::Model>,
    enrollment_id: Uuid,
) -> Option<Vec<&'a term_subject_results::Model>> {
    terms
        .iter()
        .map(|term| results_by_key.get(&(enrollment_id, term.id)).copied())
        .collect()
}

async fn upsert_result(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    values: AnnualValues,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let existing = Model::find_for(db, enrollment_id, course_subject_id).await?;
    let is_new = existing.is_none();
    let mut active: ActiveModel = match existing {
        Some(model) => model.into(),
        None => ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            enrollment_id: ActiveValue::Set(enrollment_id),
            course_subject_id: ActiveValue::Set(course_subject_id),
            status: ActiveValue::Set(AnnualResultStatus::InProgress),
            regular_grade: ActiveValue::Set(None),
            final_grade: ActiveValue::Set(None),
            final_letter: ActiveValue::Set(None),
            // Columnas legacy del esquema: nunca se vuelven a poblar (ADR-0021).
            remediation_grade: ActiveValue::Set(None),
            remediation_date: ActiveValue::Set(None),
            remediation_notes: ActiveValue::Set(None),
            calculated_at: ActiveValue::Set(now),
            closed_at: ActiveValue::Set(None),
            closed_by_employee_id: ActiveValue::Set(None),
        },
    };
    // Un recálculo reemplaza por completo la consolidación anterior.
    active.status = ActiveValue::Set(values.status);
    active.regular_grade = ActiveValue::Set(values.regular_grade);
    active.final_grade = ActiveValue::Set(values.final_grade);
    active.final_letter = ActiveValue::Set(values.final_letter);
    active.calculated_at = ActiveValue::Set(now);
    active.closed_at = ActiveValue::Set(Some(now));
    active.closed_by_employee_id = ActiveValue::Set(actor);
    if is_new {
        active.insert(db).await?;
    } else {
        active.update(db).await?;
    }
    Ok(())
}
