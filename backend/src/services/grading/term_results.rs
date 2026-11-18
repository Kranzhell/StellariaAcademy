//! Cierre de lapso por régimen.
//!
//! - **Bachillerato:** promedio ponderado exacto (2 decimales, sin `CEIL`) sobre
//!   las notas válidas; exige que los pesos de las evaluaciones del lapso sumen
//!   exactamente 100%.
//! - **Primaria:** síntesis EBRA por moda de los indicadores válidos.
//! - **Preescolar:** resumen descriptivo aportado por el docente (ver
//!   `preschool.rs`).
//!
//! El cálculo es un upsert por `(enrollment, course_subject, term)` dentro de
//! una transacción que bloquea la materia de curso.

use std::collections::HashMap;

use loco_rs::prelude::*;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{EnrollmentStatus, GradingRegimeType, QualitativeEbra},
        academic_levels, academic_terms, course_subjects, enrollments, evaluations,
        student_evaluation_grades,
        term_subject_results::{ActiveModel, Model},
    },
    services::{
        enrollments::ensure_year_open,
        grading::{
            access::GradingAccess,
            begin_txn,
            calc::{ebra_mode, weighted_average},
            ensure_grading_window, load_course_subject_context,
            preschool::calculate_descriptive,
            summaries::{GradingIdentityLoader, load_terms},
        },
    },
    views::{
        common::Page,
        grading::{
            CalculateTermResultsRequest, GradingPage, ListTermResultsQuery,
            TermCalculationResponse, TermResultResponse,
        },
    },
};

/// Calcula y cierra el resultado del lapso para todas las matrículas activas.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso o el lapso no existen;
/// `400` si se envían resúmenes fuera de Preescolar; `409 school_year_closed`,
/// `409 academic_term_closed`, `409 evaluation_weights_incomplete` o
/// `409 enrollment_not_active`.
pub async fn calculate(
    ctx: &AppContext,
    course_subject_id: Uuid,
    term_id: Uuid,
    req: &CalculateTermResultsRequest,
    access: &GradingAccess,
) -> Result<TermCalculationResponse> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, term_id).await?;
    if context.level.grading_regime != GradingRegimeType::Descriptive && !req.results.is_empty() {
        return Err(errors::validation_error(
            "descriptive_summary is only allowed for preschool term results",
        ));
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, term_id).await?;
    course_subjects::Entity::find_by_id(course_subject_id)
        .lock_exclusive()
        .one(&txn)
        .await?;

    let summary = match context.level.grading_regime {
        GradingRegimeType::Quantitative120 => {
            calculate_quantitative(
                &txn,
                context.course.id,
                course_subject_id,
                term_id,
                access.actor_employee_id(),
                now,
            )
            .await?
        }
        GradingRegimeType::QualitativePrimary => {
            calculate_primary(
                &txn,
                context.course.id,
                course_subject_id,
                term_id,
                access.actor_employee_id(),
                now,
            )
            .await?
        }
        GradingRegimeType::Descriptive => {
            calculate_descriptive(
                &txn,
                context.course.id,
                course_subject_id,
                term_id,
                &req.results,
                access.actor_employee_id(),
                now,
            )
            .await?
        }
    };
    txn.commit().await?;
    Ok(summary)
}

/// Lista los resultados de lapso de una materia de curso.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso no existe.
pub async fn list(
    ctx: &AppContext,
    course_subject_id: Uuid,
    query: &ListTermResultsQuery,
    access: &GradingAccess,
) -> Result<GradingPage<TermResultResponse>> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let page = Model::paginate_for_course_subject(
        &ctx.db,
        course_subject_id,
        query.term_id,
        &query.pagination,
    )
    .await?;
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        page.page.iter().map(|model| model.enrollment_id),
    )
    .await?;
    let terms = load_terms(&ctx.db, page.page.iter().map(|model| model.term_id)).await?;
    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    Ok(GradingPage {
        page: Page::map(page, |model| {
            let mut response = TermResultResponse::from_parts(
                &model,
                terms.get(&model.term_id),
                via_homeroom_view,
            );
            response.attach_identity(loader.student(model.enrollment_id), loader.context());
            response
        }),
        via_homeroom_view,
    })
}

/// Devuelve un resultado de lapso por id, con la identidad legible.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si no existe.
pub async fn get(ctx: &AppContext, id: Uuid, access: &GradingAccess) -> Result<TermResultResponse> {
    let model = Model::find_any_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        [model.enrollment_id],
    )
    .await?;
    let terms = load_terms(&ctx.db, [model.term_id]).await?;
    let mut response = TermResultResponse::from_parts(
        &model,
        terms.get(&model.term_id),
        access.via_homeroom_view(&context.course_subject),
    );
    response.attach_identity(loader.student(model.enrollment_id), loader.context());
    Ok(response)
}

// ── Cálculo por régimen ────────────────────────────────────────────────────

async fn calculate_quantitative(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<TermCalculationResponse> {
    let evaluations =
        evaluations::Model::list_gradable_for_term(db, course_subject_id, term_id).await?;
    let total_weight: Decimal = evaluations
        .iter()
        .filter_map(|evaluation| evaluation.weight_percentage)
        .sum();
    if total_weight != Decimal::ONE_HUNDRED {
        return Err(errors::business_conflict(
            "evaluation_weights_incomplete",
            "The published evaluations' weights must total 100% before closing the term",
        ));
    }

    let grades =
        student_evaluation_grades::Model::list_valid_for_term(db, course_subject_id, term_id)
            .await?;
    let mut pairs_by_enrollment: HashMap<Uuid, Vec<(Decimal, Decimal)>> = HashMap::new();
    for (grade, evaluation) in grades {
        if let (Some(quantitative), Some(weight)) =
            (grade.quantitative_grade, evaluation.weight_percentage)
        {
            pairs_by_enrollment
                .entry(grade.enrollment_id)
                .or_default()
                .push((quantitative, weight));
        }
    }

    let mut calculated = 0_u64;
    let mut skipped = 0_u64;
    for enrollment in list_active_enrollments(db, course_id).await? {
        match pairs_by_enrollment
            .get(&enrollment.id)
            .and_then(|pairs| weighted_average(pairs))
        {
            Some(average) => {
                upsert_result(
                    db,
                    enrollment.id,
                    course_subject_id,
                    term_id,
                    TermValues::Quantitative(average),
                    actor,
                    now,
                )
                .await?;
                calculated += 1;
            }
            None => skipped += 1,
        }
    }
    Ok(TermCalculationResponse {
        calculated,
        skipped,
    })
}

async fn calculate_primary(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<TermCalculationResponse> {
    let grades =
        student_evaluation_grades::Model::list_valid_for_term(db, course_subject_id, term_id)
            .await?;
    let mut letters_by_enrollment: HashMap<Uuid, Vec<QualitativeEbra>> = HashMap::new();
    for (grade, _) in grades {
        if let Some(letter) = grade.qualitative_ebra {
            letters_by_enrollment
                .entry(grade.enrollment_id)
                .or_default()
                .push(letter);
        }
    }

    let mut calculated = 0_u64;
    let mut skipped = 0_u64;
    for enrollment in list_active_enrollments(db, course_id).await? {
        match letters_by_enrollment
            .get(&enrollment.id)
            .and_then(|letters| ebra_mode(letters))
        {
            Some(letter) => {
                upsert_result(
                    db,
                    enrollment.id,
                    course_subject_id,
                    term_id,
                    TermValues::Ebra(letter),
                    actor,
                    now,
                )
                .await?;
                calculated += 1;
            }
            None => skipped += 1,
        }
    }
    Ok(TermCalculationResponse {
        calculated,
        skipped,
    })
}

/// Completa las definitivas de Primaria pendientes al cerrar un lapso.
///
/// El cierre administrativo (`is_open = false`) recorre todas las materias de
/// régimen `qualitative_primary` del año y consolida cada matrícula activa,
/// aunque la docente nunca haya pulsado la planilla.
///
/// # Errors
///
/// Cuando el lapso no existe o falla la consulta o el cálculo.
pub(crate) async fn ensure_primary_results_for_term(
    db: &impl ConnectionTrait,
    term_id: Uuid,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<u64> {
    let term = academic_terms::Entity::find_by_id(term_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Academic term was not found"))?;
    let pairs =
        course_subjects::Model::list_active_for_school_year(db, term.school_year_id).await?;
    let mut calculated = 0_u64;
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
        if level.grading_regime != GradingRegimeType::QualitativePrimary {
            continue;
        }
        let summary =
            calculate_primary(db, course.id, course_subject.id, term_id, actor, now).await?;
        calculated += summary.calculated;
    }
    Ok(calculated)
}

// ── Persistencia ───────────────────────────────────────────────────────────

/// Valores consolidados de una fila de resultado de lapso.
pub(crate) enum TermValues {
    Quantitative(Decimal),
    Ebra(QualitativeEbra),
    Descriptive(String),
}

/// Recalcula la definitiva de Primaria de una matrícula tras escribir,
/// reemplazar o anular una nota, sin sellar el cierre del lapso.
///
/// Sin notas válidas se retira la fila consolidada: una definitiva huérfana
/// seguiría apareciendo en boletines y pantallas administrativas.
///
/// # Errors
///
/// Cuando falla la consulta de notas o la persistencia del resultado.
pub(crate) async fn recalculate_primary_enrollment(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let letters: Vec<QualitativeEbra> =
        student_evaluation_grades::Model::list_valid_for_term(db, course_subject_id, term_id)
            .await?
            .into_iter()
            .filter(|(grade, _)| grade.enrollment_id == enrollment_id)
            .filter_map(|(grade, _)| grade.qualitative_ebra)
            .collect();
    match ebra_mode(&letters) {
        Some(letter) => {
            recalculate_result(
                db,
                enrollment_id,
                course_subject_id,
                term_id,
                TermValues::Ebra(letter),
                actor,
                now,
            )
            .await
        }
        None => {
            if let Some(existing) =
                Model::find_for(db, enrollment_id, course_subject_id, term_id).await?
            {
                let active: ActiveModel = existing.into();
                active.delete(db).await?;
            }
            Ok(())
        }
    }
}

#[derive(Clone, Copy)]
struct ResultKey {
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
}

/// Hace upsert del resultado de un estudiante en el lapso y sella el cierre.
pub(crate) async fn upsert_result(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    values: TermValues,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let key = ResultKey {
        enrollment_id,
        course_subject_id,
        term_id,
    };
    persist_result(db, &key, values, actor, now, true).await
}

/// Actualiza el valor calculado sin tocar el sello de cierre del lapso.
async fn recalculate_result(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
    values: TermValues,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let key = ResultKey {
        enrollment_id,
        course_subject_id,
        term_id,
    };
    persist_result(db, &key, values, actor, now, false).await
}

async fn persist_result(
    db: &impl ConnectionTrait,
    key: &ResultKey,
    values: TermValues,
    actor: Option<Uuid>,
    now: DateTimeWithTimeZone,
    mark_closed: bool,
) -> Result<()> {
    let existing =
        Model::find_for(db, key.enrollment_id, key.course_subject_id, key.term_id).await?;
    let is_new = existing.is_none();
    let mut active: ActiveModel = match existing {
        Some(model) => model.into(),
        None => ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            enrollment_id: ActiveValue::Set(key.enrollment_id),
            course_subject_id: ActiveValue::Set(key.course_subject_id),
            term_id: ActiveValue::Set(key.term_id),
            quantitative_final: ActiveValue::Set(None),
            qualitative_ebra: ActiveValue::Set(None),
            descriptive_summary: ActiveValue::Set(None),
            calculated_at: ActiveValue::Set(now),
            closed_at: ActiveValue::Set(None),
            closed_by_employee_id: ActiveValue::Set(None),
        },
    };
    // El CHECK de la tabla exige exactamente un tipo de valor por fila.
    active.quantitative_final = ActiveValue::Set(None);
    active.qualitative_ebra = ActiveValue::Set(None);
    active.descriptive_summary = ActiveValue::Set(None);
    match values {
        TermValues::Quantitative(value) => {
            active.quantitative_final = ActiveValue::Set(Some(value));
        }
        TermValues::Ebra(letter) => {
            active.qualitative_ebra = ActiveValue::Set(Some(letter));
        }
        TermValues::Descriptive(summary) => {
            active.descriptive_summary = ActiveValue::Set(Some(summary));
        }
    }
    active.calculated_at = ActiveValue::Set(now);
    if mark_closed {
        active.closed_at = ActiveValue::Set(Some(now));
        active.closed_by_employee_id = ActiveValue::Set(actor);
    }
    if is_new {
        active.insert(db).await?;
    } else {
        active.update(db).await?;
    }
    Ok(())
}

/// Matrículas activas de un curso.
pub(crate) async fn list_active_enrollments(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<Vec<enrollments::Model>> {
    Ok(enrollments::Entity::find()
        .filter(enrollments::Column::CourseId.eq(course_id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .filter(enrollments::Column::Status.eq(EnrollmentStatus::Active))
        .all(db)
        .await?)
}
