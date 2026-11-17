//! Casos de uso de evaluaciones: definición, ciclo de vida y tope de pesos.
//!
//! Estados: `draft → published → closed | cancelled`. Los estados `closed` y
//! `cancelled` son terminales. El peso solo existe en Bachillerato y la suma de
//! pesos no cancelados de un `(course_subject, term)` nunca supera 100%.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QuerySelect, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            EvaluationStatus, GradingRegimeType, TeacherAssignmentStatus,
        },
        academic_terms, course_subjects,
        evaluations::{ActiveModel, EvaluationFilters, Model},
        student_evaluation_grades, teacher_assignments,
    },
    services::{
        directory::trimmed_opt,
        enrollments::ensure_year_open,
        grading::{
            access::GradingAccess, begin_txn, calc::decimal_from_f64, ensure_grading_window,
            load_course_subject_context,
        },
    },
    views::{
        common::Page,
        grading::{
            CreateEvaluationRequest, EvaluationResponse, GradingPage, ListEvaluationsQuery,
            UpdateEvaluationRequest, evaluation_status_to_str, parse_evaluation_status,
        },
    },
};

/// Crea una evaluación con número autoasignado, en `draft` o ya `published`
/// cuando `auto_publish` lo pide (flujo unificado de la Planilla).
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso o el lapso no existen;
/// `409 school_year_closed`, `409 academic_term_closed`,
/// `409 teacher_assignment_not_active` o `409 evaluation_weight_exceeded`.
pub async fn create(
    ctx: &AppContext,
    course_subject_id: Uuid,
    req: &CreateEvaluationRequest,
    access: &GradingAccess,
) -> Result<EvaluationResponse> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, req.term_id).await?;
    let weight = normalize_weight(context.level.grading_regime, req.weight_percentage)?;
    if let Some(assignment_id) = req.teacher_assignment_id {
        ensure_assignment_active(&ctx.db, assignment_id, course_subject_id).await?;
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, req.term_id).await?;
    lock_course_subject(&txn, course_subject_id).await?;
    if let Some(weight) = weight {
        ensure_weight_cap(&txn, course_subject_id, req.term_id, weight, None).await?;
    }
    let evaluation_number = Model::next_number(&txn, course_subject_id, req.term_id).await?;
    let (status, published_at) = if req.auto_publish {
        (EvaluationStatus::Published, Some(now))
    } else {
        (EvaluationStatus::Draft, None)
    };
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_subject_id: ActiveValue::Set(course_subject_id),
        term_id: ActiveValue::Set(req.term_id),
        teacher_assignment_id: ActiveValue::Set(req.teacher_assignment_id),
        evaluation_number: ActiveValue::Set(evaluation_number),
        title: ActiveValue::Set(req.title.trim().to_string()),
        description: ActiveValue::Set(trimmed_opt(&req.description)),
        status: ActiveValue::Set(status),
        weight_percentage: ActiveValue::Set(weight),
        due_on: ActiveValue::Set(req.due_on),
        created_by_employee_id: ActiveValue::Set(access.actor_employee_id()),
        published_at: ActiveValue::Set(published_at),
        closed_at: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;
    txn.commit().await?;
    response(&ctx.db, &model).await
}

/// Lista evaluaciones activas de una materia de curso.
///
/// # Errors
///
/// `403` fuera de alcance; `400` si el filtro de estado es inválido.
pub async fn list(
    ctx: &AppContext,
    course_subject_id: Uuid,
    query: &ListEvaluationsQuery,
    access: &GradingAccess,
) -> Result<GradingPage<EvaluationResponse>> {
    let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let status = query.status_enum().map_err(errors::validation_error)?;
    let filters = EvaluationFilters {
        term_id: query.term_id,
        status,
    };
    let page = Model::paginate_active_for_course_subject(
        &ctx.db,
        course_subject_id,
        &query.pagination,
        &filters,
    )
    .await?;
    let relations = Relations::load(&ctx.db, &page.page).await?;
    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    Ok(GradingPage {
        page: Page::map(page, |model| relations.response(&model)),
        via_homeroom_view,
    })
}

/// Devuelve una evaluación activa por id.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si no existe o está borrada.
pub async fn get(ctx: &AppContext, id: Uuid, access: &GradingAccess) -> Result<EvaluationResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    response(&ctx.db, &model).await
}

/// Edita una evaluación o cambia su estado.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si no existe; `409 school_year_closed`,
/// `409 academic_term_closed`, `409 evaluation_status_invalid`,
/// `409 teacher_assignment_not_active` o `409 evaluation_weight_exceeded`.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateEvaluationRequest,
    access: &GradingAccess,
) -> Result<EvaluationResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, model.term_id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    if let Some(raw_status) = req.status.as_deref() {
        let target = parse_evaluation_status(raw_status).map_err(errors::validation_error)?;
        return transition(ctx, model, target, now).await;
    }

    // Las evaluaciones auto-publicadas deben poder corregirse sin volver a
    // borradores. Los estados terminales (`closed` / `cancelled`) siguen
    // intactos.
    if !matches!(
        model.status,
        EvaluationStatus::Draft | EvaluationStatus::Published
    ) {
        return Err(errors::business_conflict(
            "evaluation_status_invalid",
            "Only draft or published evaluations can be edited",
        ));
    }
    if let Some(assignment_id) = req.teacher_assignment_id.flatten() {
        ensure_assignment_active(&ctx.db, assignment_id, model.course_subject_id).await?;
    }
    let weight = normalize_weight(context.level.grading_regime, req.weight_percentage)?;

    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, context.course.school_year_id).await?;
    ensure_grading_window(&txn, context.course.school_year_id, model.term_id).await?;
    lock_course_subject(&txn, model.course_subject_id).await?;
    if let Some(weight) = weight {
        ensure_weight_cap(
            &txn,
            model.course_subject_id,
            model.term_id,
            weight,
            Some(model.id),
        )
        .await?;
    }
    let mut active: ActiveModel = model.into();
    if let Some(title) = req.title.as_deref() {
        active.title = ActiveValue::Set(title.trim().to_string());
    }
    if let Some(description) = req.description.as_ref() {
        active.description = ActiveValue::Set(trimmed_opt(description));
    }
    if let Some(weight) = weight {
        active.weight_percentage = ActiveValue::Set(Some(weight));
    }
    if let Some(due_on) = req.due_on.as_ref() {
        active.due_on = ActiveValue::Set(*due_on);
    }
    if let Some(assignment_id) = req.teacher_assignment_id.as_ref() {
        active.teacher_assignment_id = ActiveValue::Set(*assignment_id);
    }
    active.updated_at = ActiveValue::Set(now);
    let updated = active.update(&txn).await?;
    txn.commit().await?;
    response(&ctx.db, &updated).await
}

/// Aplica soft-delete a una evaluación en `draft` o `published` sin notas.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si no existe; `409 school_year_closed`,
/// `409 academic_term_closed`, `409 evaluation_status_invalid` o
/// `409 evaluation_has_grades` (integridad append-only).
pub async fn delete(ctx: &AppContext, id: Uuid, access: &GradingAccess) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let context = load_course_subject_context(&ctx.db, model.course_subject_id).await?;
    access.ensure_write(&context.course_subject)?;
    ensure_year_open(&ctx.db, context.course.school_year_id).await?;
    ensure_grading_window(&ctx.db, context.course.school_year_id, model.term_id).await?;
    if !matches!(
        model.status,
        EvaluationStatus::Draft | EvaluationStatus::Published
    ) {
        return Err(errors::business_conflict(
            "evaluation_status_invalid",
            "Only draft or published evaluations can be deleted",
        ));
    }
    let has_grades = student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::EvaluationId.eq(model.id))
        .count(&ctx.db)
        .await?
        > 0;
    if has_grades {
        return Err(errors::evaluation_has_grades());
    }
    let mut active: ActiveModel = model.into();
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    active.deleted_at = ActiveValue::Set(Some(now));
    active.updated_at = ActiveValue::Set(now);
    active.update(&ctx.db).await?;
    Ok(())
}

// ── Ciclo de vida ──────────────────────────────────────────────────────────

async fn transition(
    ctx: &AppContext,
    model: Model,
    target: EvaluationStatus,
    now: DateTimeWithTimeZone,
) -> Result<EvaluationResponse> {
    let (status, published_at, closed_at) = match (model.status, target) {
        (EvaluationStatus::Draft, EvaluationStatus::Published) => {
            (EvaluationStatus::Published, Some(now), None)
        }
        (EvaluationStatus::Draft, EvaluationStatus::Cancelled) => {
            (EvaluationStatus::Cancelled, None, Some(now))
        }
        (EvaluationStatus::Published, EvaluationStatus::Closed) => {
            (EvaluationStatus::Closed, None, Some(now))
        }
        (EvaluationStatus::Published, EvaluationStatus::Cancelled) => {
            (EvaluationStatus::Cancelled, None, Some(now))
        }
        _ => {
            return Err(errors::business_conflict(
                "evaluation_status_invalid",
                format!(
                    "Invalid evaluation transition from '{}' to '{}'",
                    evaluation_status_to_str(model.status),
                    evaluation_status_to_str(target)
                ),
            ));
        }
    };
    let mut active: ActiveModel = model.into();
    active.status = ActiveValue::Set(status);
    if let Some(published_at) = published_at {
        active.published_at = ActiveValue::Set(Some(published_at));
    }
    if let Some(closed_at) = closed_at {
        active.closed_at = ActiveValue::Set(Some(closed_at));
    }
    active.updated_at = ActiveValue::Set(now);
    let updated = active.update(&ctx.db).await?;
    response(&ctx.db, &updated).await
}

// ── Reglas de peso y referencias ───────────────────────────────────────────

/// Normaliza el peso según el régimen: obligatorio en Bachillerato, prohibido
/// en Preescolar/Primaria.
fn normalize_weight(
    regime: GradingRegimeType,
    weight: Option<f64>,
) -> Result<Option<rust_decimal::Decimal>> {
    match regime {
        GradingRegimeType::Quantitative120 => {
            let raw = weight.ok_or_else(|| {
                errors::validation_error(
                    "weight_percentage is required for high_school evaluations",
                )
            })?;
            let value = decimal_from_f64(raw).ok_or_else(|| {
                errors::validation_error("weight_percentage is not a valid decimal")
            })?;
            if value <= rust_decimal::Decimal::ZERO {
                return Err(errors::validation_error(
                    "weight_percentage must be greater than zero",
                ));
            }
            Ok(Some(value))
        }
        GradingRegimeType::QualitativePrimary | GradingRegimeType::Descriptive => {
            if weight.is_some() {
                return Err(errors::validation_error(
                    "weight_percentage is only allowed for high_school evaluations",
                ));
            }
            Ok(None)
        }
    }
}

/// Exige que la suma de pesos no cancelados del lapso no supere 100%.
async fn ensure_weight_cap(
    db: &impl ConnectionTrait,
    course_subject_id: Uuid,
    term_id: Uuid,
    weight: rust_decimal::Decimal,
    excluded: Option<Uuid>,
) -> Result<()> {
    let evaluations = Model::list_weight_counting(db, course_subject_id, term_id).await?;
    let used: rust_decimal::Decimal = evaluations
        .iter()
        .filter(|evaluation| Some(evaluation.id) != excluded)
        .filter_map(|evaluation| evaluation.weight_percentage)
        .sum();
    if used + weight > rust_decimal::Decimal::ONE_HUNDRED {
        return Err(errors::business_conflict(
            "evaluation_weight_exceeded",
            "The evaluations' weight for this term cannot exceed 100%",
        ));
    }
    Ok(())
}

/// Bloquea la materia de curso para serializar mutaciones de peso y número.
async fn lock_course_subject(db: &impl ConnectionTrait, course_subject_id: Uuid) -> Result<()> {
    course_subjects::Entity::find_by_id(course_subject_id)
        .lock_exclusive()
        .one(db)
        .await?;
    Ok(())
}

/// Exige que la asignación pertenezca a la materia y esté activa.
async fn ensure_assignment_active(
    db: &impl ConnectionTrait,
    assignment_id: Uuid,
    course_subject_id: Uuid,
) -> Result<()> {
    let assignment = teacher_assignments::Model::find_live_by_id(db, assignment_id).await?;
    if assignment.course_subject_id != course_subject_id {
        return Err(errors::validation_error(
            "teacher_assignment does not belong to the course subject",
        ));
    }
    if assignment.status != TeacherAssignmentStatus::Active {
        return Err(errors::business_conflict(
            "teacher_assignment_not_active",
            "The teacher assignment is not active",
        ));
    }
    Ok(())
}

// ── Carga de relaciones para la respuesta ──────────────────────────────────

async fn response(db: &impl ConnectionTrait, model: &Model) -> Result<EvaluationResponse> {
    let course_subject = course_subjects::Entity::find_by_id(model.course_subject_id)
        .one(db)
        .await?;
    let term = academic_terms::Entity::find_by_id(model.term_id)
        .one(db)
        .await?;
    Ok(EvaluationResponse::from_parts(
        model,
        course_subject.as_ref(),
        term.as_ref(),
    ))
}

#[derive(Default)]
struct Relations {
    course_subjects: HashMap<Uuid, course_subjects::Model>,
    terms: HashMap<Uuid, academic_terms::Model>,
}

impl Relations {
    async fn load(db: &impl ConnectionTrait, models: &[Model]) -> Result<Self> {
        let course_subject_ids = unique_ids(models.iter().map(|model| model.course_subject_id));
        let term_ids = unique_ids(models.iter().map(|model| model.term_id));
        let mut relations = Self::default();
        if !course_subject_ids.is_empty() {
            let rows = course_subjects::Entity::find()
                .filter(course_subjects::Column::Id.is_in(course_subject_ids))
                .all(db)
                .await?;
            relations.course_subjects = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        if !term_ids.is_empty() {
            let rows = academic_terms::Entity::find()
                .filter(academic_terms::Column::Id.is_in(term_ids))
                .all(db)
                .await?;
            relations.terms = rows.into_iter().map(|row| (row.id, row)).collect();
        }
        Ok(relations)
    }

    fn response(&self, model: &Model) -> EvaluationResponse {
        EvaluationResponse::from_parts(
            model,
            self.course_subjects.get(&model.course_subject_id),
            self.terms.get(&model.term_id),
        )
    }
}

fn unique_ids(iter: impl Iterator<Item = Uuid>) -> Vec<Uuid> {
    iter.collect::<HashSet<_>>().into_iter().collect()
}
