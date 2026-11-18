//! Casos de uso de notas: carga por régimen, anulación y reemplazo histórico.
//!
//! `student_evaluation_grades` es append-only: corregir una nota anula la
//! vigente y crea otra fila con `supersedes_grade_id`. Nunca se usa `0` como
//! nota; una calificación anulada se excluye del cálculo del lapso.

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            DescriptiveProgressType, EnrollmentStatus, EvaluationStatus, GradingRegimeType,
            QualitativeEbra,
        },
        enrollments, evaluations,
        student_evaluation_grades::{ActiveModel, GradeFilters, Model},
    },
    services::{
        audit::{self, action},
        directory::trimmed_opt,
        enrollments::ensure_year_open,
        grading::{
            access::GradingAccess,
            begin_txn,
            calc::decimal_from_f64,
            ensure_grading_window, load_course_subject_context,
            summaries::{GradingIdentityLoader, load_terms},
            term_results,
        },
    },
    views::{
        common::Page,
        grading::{
            GradeRequest, GradeResponse, GradingPage, ListGradesQuery, TermEvaluationSummary,
            VoidGradeRequest, parse_descriptive_progress, parse_qualitative_ebra,
        },
    },
};

/// Valores tipados de una nota, ya validados contra el régimen.
struct GradeValues {
    quantitative: Option<rust_decimal::Decimal>,
    ebra: Option<QualitativeEbra>,
    progress: Option<DescriptiveProgressType>,
}

/// Carga o reemplaza la nota vigente de un estudiante en una evaluación.
///
/// Si ya existe una nota vigente se anula (con motivo de reemplazo) y se
/// inserta la nueva apuntando a la anterior con `supersedes_grade_id`.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la evaluación o la matrícula no existen;
/// `409 school_year_closed`, `409 academic_term_closed`,
/// `409 evaluation_not_published`, `409 grade_regime_mismatch` o
/// `409 enrollment_not_active`.
pub async fn upsert(
    ctx: &AppContext,
    evaluation_id: Uuid,
    enrollment_id: Uuid,
    req: &GradeRequest,
    access: &GradingAccess,
) -> Result<GradeResponse> {
    let evaluation = evaluations::Model::find_active_by_id(&ctx.db, evaluation_id).await?;
    let context = load_course_subject_context(&ctx.db, evaluation.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    let term =
        ensure_grading_window(&ctx.db, context.course.school_year_id, evaluation.term_id).await?;
    ensure_evaluation_published(&evaluation)?;
    ensure_active_enrollment(&ctx.db, enrollment_id, context.course.id).await?;
    let values = grade_values(context.level.grading_regime, req)?;
    let observation = trimmed_opt(&req.observation);
    let replacement_reason = trimmed_opt(&req.reason);

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, evaluation.term_id).await?;
    enrollments::Entity::find_by_id(enrollment_id)
        .lock_exclusive()
        .one(&txn)
        .await?;

    let supersedes = match Model::find_current(&txn, evaluation_id, enrollment_id).await? {
        Some(current) => {
            let supersedes = current.id;
            let void_reason = replacement_reason
                .as_deref()
                .unwrap_or("Superseded by a newer grade");
            void_current(&txn, current, access.actor_employee_id(), void_reason, now).await?;
            Some(supersedes)
        }
        None => None,
    };
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        enrollment_id: ActiveValue::Set(enrollment_id),
        course_subject_id: ActiveValue::Set(evaluation.course_subject_id),
        evaluation_id: ActiveValue::Set(evaluation_id),
        graded_by_employee_id: ActiveValue::Set(access.actor_employee_id()),
        quantitative_grade: ActiveValue::Set(values.quantitative),
        qualitative_ebra: ActiveValue::Set(values.ebra),
        descriptive_progress: ActiveValue::Set(values.progress),
        observation: ActiveValue::Set(observation),
        graded_at: ActiveValue::Set(now),
        voided_at: ActiveValue::Set(None),
        voided_by_employee_id: ActiveValue::Set(None),
        void_reason: ActiveValue::Set(None),
        supersedes_grade_id: ActiveValue::Set(supersedes),
    }
    .insert(&txn)
    .await?;
    if context.level.grading_regime == GradingRegimeType::QualitativePrimary {
        term_results::recalculate_primary_enrollment(
            &txn,
            enrollment_id,
            context.course_subject.id,
            evaluation.term_id,
            access.actor_employee_id(),
            now,
        )
        .await?;
    }
    let action_code = if supersedes.is_some() {
        action::GRADE_REPLACED
    } else {
        action::GRADE_CREATED
    };
    let mut event = audit::AuditEvent::new("student_evaluation_grades", model.id, action_code)
        .after(serde_json::json!({
            "evaluation_id": model.evaluation_id,
            "enrollment_id": model.enrollment_id,
            "course_subject_id": model.course_subject_id,
            "quantitative_grade": &model.quantitative_grade,
            "qualitative_ebra": &model.qualitative_ebra,
            "descriptive_progress": &model.descriptive_progress,
            "supersedes_grade_id": &model.supersedes_grade_id,
        }));
    if let Some(previous_id) = supersedes {
        event = event.before(serde_json::json!({ "supersedes_grade_id": previous_id }));
    }
    if let Some(reason) = replacement_reason.as_deref() {
        event = event.reason(reason);
    }
    audit::record(&txn, &access.audit_actor(), &event).await?;
    txn.commit().await?;
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        [enrollment_id],
    )
    .await?;
    let mut response = GradeResponse::from_parts(
        &model,
        Some(&evaluation),
        access.via_homeroom_view(&context.course_subject),
    );
    response.attach_identity(loader.student(enrollment_id), loader.context());
    response.term = Some(TermEvaluationSummary::from(&term));
    Ok(response)
}

/// Anula la nota vigente con un motivo obligatorio.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la evaluación, la matrícula o la nota no
/// existen; `409 school_year_closed`, `409 academic_term_closed`,
/// `409 evaluation_not_published`, `409 enrollment_not_active` o
/// `409 grade_already_voided`.
pub async fn void(
    ctx: &AppContext,
    evaluation_id: Uuid,
    enrollment_id: Uuid,
    req: &VoidGradeRequest,
    access: &GradingAccess,
) -> Result<GradeResponse> {
    let evaluation = evaluations::Model::find_active_by_id(&ctx.db, evaluation_id).await?;
    let context = load_course_subject_context(&ctx.db, evaluation.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    let term =
        ensure_grading_window(&ctx.db, context.course.school_year_id, evaluation.term_id).await?;
    ensure_evaluation_published(&evaluation)?;
    ensure_active_enrollment(&ctx.db, enrollment_id, context.course.id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, evaluation.term_id).await?;
    enrollments::Entity::find_by_id(enrollment_id)
        .lock_exclusive()
        .one(&txn)
        .await?;

    let Some(current) = Model::find_current(&txn, evaluation_id, enrollment_id).await? else {
        if Model::exists_any(&txn, evaluation_id, enrollment_id).await? {
            return Err(errors::business_conflict(
                "grade_already_voided",
                "The grade is already voided",
            ));
        }
        return Err(errors::not_found_error("Grade was not found"));
    };
    let voided = void_current(
        &txn,
        current,
        access.actor_employee_id(),
        req.void_reason.trim(),
        now,
    )
    .await?;
    if context.level.grading_regime == GradingRegimeType::QualitativePrimary {
        term_results::recalculate_primary_enrollment(
            &txn,
            enrollment_id,
            context.course_subject.id,
            evaluation.term_id,
            access.actor_employee_id(),
            now,
        )
        .await?;
    }
    audit::record(
        &txn,
        &access.audit_actor(),
        &audit::AuditEvent::new("student_evaluation_grades", voided.id, action::GRADE_VOIDED)
            .before(serde_json::json!({ "voided_at": null, "void_reason": null }))
            .after(serde_json::json!({
                "voided_at": voided.voided_at,
                "void_reason": voided.void_reason,
            }))
            .reason(req.void_reason.trim()),
    )
    .await?;
    txn.commit().await?;
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        [enrollment_id],
    )
    .await?;
    let mut response = GradeResponse::from_parts(
        &voided,
        Some(&evaluation),
        access.via_homeroom_view(&context.course_subject),
    );
    response.attach_identity(loader.student(enrollment_id), loader.context());
    response.term = Some(TermEvaluationSummary::from(&term));
    Ok(response)
}

/// Lista las notas de una evaluación.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la evaluación no existe.
pub async fn list_for_evaluation(
    ctx: &AppContext,
    evaluation_id: Uuid,
    query: &ListGradesQuery,
    access: &GradingAccess,
) -> Result<GradingPage<GradeResponse>> {
    let evaluation = evaluations::Model::find_active_by_id(&ctx.db, evaluation_id).await?;
    let context = load_course_subject_context(&ctx.db, evaluation.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let page = Model::paginate_for_evaluation(
        &ctx.db,
        evaluation_id,
        query.include_voided,
        &query.pagination,
    )
    .await?;
    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        page.page.iter().map(|grade| grade.enrollment_id),
    )
    .await?;
    let term_summary = load_terms(&ctx.db, [evaluation.term_id])
        .await?
        .get(&evaluation.term_id)
        .map(TermEvaluationSummary::from);
    Ok(GradingPage {
        page: Page::map(page, |model| {
            let mut response =
                GradeResponse::from_parts(&model, Some(&evaluation), via_homeroom_view);
            response.attach_identity(loader.student(model.enrollment_id), loader.context());
            response.term = term_summary.clone();
            response
        }),
        via_homeroom_view,
    })
}

/// Lista las notas de una materia de curso (vista de libro de calificaciones).
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso no existe.
pub async fn list_for_course_subject(
    ctx: &AppContext,
    course_subject_id: Uuid,
    query: &ListGradesQuery,
    access: &GradingAccess,
) -> Result<GradingPage<GradeResponse>> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let filters = GradeFilters {
        evaluation_id: query.evaluation_id,
        enrollment_id: query.enrollment_id,
        term_id: query.term_id,
        include_voided: query.include_voided,
    };
    let page =
        Model::paginate_for_course_subject(&ctx.db, course_subject_id, &filters, &query.pagination)
            .await?;
    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        page.page.iter().map(|(grade, _)| grade.enrollment_id),
    )
    .await?;
    let terms = load_terms(
        &ctx.db,
        page.page
            .iter()
            .filter_map(|(_, evaluation)| evaluation.as_ref().map(|evaluation| evaluation.term_id)),
    )
    .await?;
    Ok(GradingPage {
        page: Page::map(page, |(model, evaluation)| {
            let mut response =
                GradeResponse::from_parts(&model, evaluation.as_ref(), via_homeroom_view);
            response.attach_identity(loader.student(model.enrollment_id), loader.context());
            response.term = evaluation.as_ref().and_then(|evaluation| {
                terms
                    .get(&evaluation.term_id)
                    .map(TermEvaluationSummary::from)
            });
            response
        }),
        via_homeroom_view,
    })
}

/// Devuelve una nota por id, con la identidad legible del estudiante.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la nota o su evaluación no existen.
pub async fn get(ctx: &AppContext, id: Uuid, access: &GradingAccess) -> Result<GradeResponse> {
    let model = Model::find_any_by_id(&ctx.db, id).await?;
    let evaluation = evaluations::Model::find_active_by_id(&ctx.db, model.evaluation_id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let loader = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        [model.enrollment_id],
    )
    .await?;
    let term = load_terms(&ctx.db, [evaluation.term_id]).await?;
    let mut response = GradeResponse::from_parts(
        &model,
        Some(&evaluation),
        access.via_homeroom_view(&context.course_subject),
    );
    response.attach_identity(loader.student(model.enrollment_id), loader.context());
    response.term = term
        .get(&evaluation.term_id)
        .map(TermEvaluationSummary::from);
    Ok(response)
}

// ── Validaciones ───────────────────────────────────────────────────────────

/// Exige que la evaluación admita carga de notas.
fn ensure_evaluation_published(evaluation: &evaluations::Model) -> Result<()> {
    if evaluation.status != EvaluationStatus::Published {
        return Err(errors::business_conflict(
            "evaluation_not_published",
            "Grades can only be recorded for published evaluations",
        ));
    }
    Ok(())
}

/// Exige matrícula viva y activa en el curso de la materia.
async fn ensure_active_enrollment(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_id: Uuid,
) -> Result<()> {
    let enrollment = enrollments::Entity::find_by_id(enrollment_id)
        .filter(enrollments::Column::DeletedAt.is_null())
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Enrollment was not found"))?;
    if enrollment.course_id != course_id || enrollment.status != EnrollmentStatus::Active {
        return Err(errors::business_conflict(
            "enrollment_not_active",
            "The student does not have an active enrollment in this course",
        ));
    }
    Ok(())
}

/// Convierte el payload al tipo de calificación que exige el régimen.
fn grade_values(regime: GradingRegimeType, req: &GradeRequest) -> Result<GradeValues> {
    let mismatch = || {
        errors::business_conflict(
            "grade_regime_mismatch",
            "The grade type does not match the stage's grading regime",
        )
    };
    match regime {
        GradingRegimeType::Quantitative120 => {
            if req.qualitative_ebra.is_some() || req.descriptive_progress.is_some() {
                return Err(mismatch());
            }
            let raw = req.quantitative_grade.ok_or_else(mismatch)?;
            let value =
                decimal_from_f64(raw).ok_or_else(|| errors::validation_error("Invalid grade"))?;
            Ok(GradeValues {
                quantitative: Some(value),
                ebra: None,
                progress: None,
            })
        }
        GradingRegimeType::QualitativePrimary => {
            if req.quantitative_grade.is_some() || req.descriptive_progress.is_some() {
                return Err(mismatch());
            }
            let raw = req.qualitative_ebra.as_deref().ok_or_else(mismatch)?;
            let letter = parse_qualitative_ebra(raw).map_err(errors::validation_error)?;
            Ok(GradeValues {
                quantitative: None,
                ebra: Some(letter),
                progress: None,
            })
        }
        GradingRegimeType::Descriptive => {
            if req.quantitative_grade.is_some() || req.qualitative_ebra.is_some() {
                return Err(mismatch());
            }
            let raw = req.descriptive_progress.as_deref().ok_or_else(mismatch)?;
            let progress = parse_descriptive_progress(raw).map_err(errors::validation_error)?;
            Ok(GradeValues {
                quantitative: None,
                ebra: None,
                progress: Some(progress),
            })
        }
    }
}

/// Marca una nota como anulada y devuelve el modelo actualizado.
async fn void_current(
    db: &impl ConnectionTrait,
    model: Model,
    actor: Option<Uuid>,
    reason: &str,
    now: DateTimeWithTimeZone,
) -> Result<Model> {
    let mut active: ActiveModel = model.into();
    active.voided_at = ActiveValue::Set(Some(now));
    active.voided_by_employee_id = ActiveValue::Set(actor);
    active.void_reason = ActiveValue::Set(Some(reason.to_string()));
    Ok(active.update(db).await?)
}
