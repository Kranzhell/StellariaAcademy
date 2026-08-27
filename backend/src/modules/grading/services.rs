use chrono::Utc;
use sea_orm::Set;
use sea_orm::TransactionTrait;
use sea_orm::prelude::Decimal;
use std::collections::HashMap;
use std::collections::HashSet;
use std::str::FromStr;
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page};
use crate::core::scope::TeacherScope;
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{
    AcademicStage, EvaluationStatus, GradingScaleType, QualitativeGradeType,
};
use crate::entities::{
    academic_terms, course_subjects, enrollments, evaluations, student_evaluation_grades,
    term_subject_results,
};
use crate::modules::grading::dto::*;
use crate::modules::grading::repositories;
use crate::modules::grading::repositories::StudentForGradebook;

// ── Evaluations ────────────────────────────────────────────────────────

pub async fn create_evaluation(
    state: &AppState,
    req: CreateEvaluationRequest,
    scope: Option<&TeacherScope>,
) -> Result<EvaluationResponse, AppError> {
    validate_evaluation_request(&req)?;
    let status = match req.status.as_deref() {
        Some(s) => parse_evaluation_status(s)?,
        None => EvaluationStatus::Draft,
    };
    let weight = parse_evaluation_weight(req.weight_percentage)?;

    // Validación de scope (ADR-0011 §D2): un docente sólo puede crear
    // evaluaciones en `course_subjects` que estén en su alcance base
    // (no en homeroom-only, no en otros cursos).
    if scope.is_some_and(|s| {
        s.is_teacher() && !s.base_course_subject_ids.contains(&req.course_subject_id)
    }) {
        return Err(AppError::RuleViolation {
            code: "forbidden_homeroom_only",
            message: "Teachers can only create evaluations in their assigned course subjects."
                .into(),
        });
    }

    if repositories::find_course_subject_active(&state.db, req.course_subject_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "course_subject_id not found or deleted".into(),
        ));
    }
    if repositories::find_term_by_id(&state.db, req.term_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation("term_id not found".into()));
    }
    if let Some(ta_id) = req.teacher_assignment_id
        && repositories::find_teacher_assignment_active(&state.db, ta_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "teacher_assignment_id not found or deleted".into(),
        ));
    }

    // Validación de suma de pesos (best-effort, ver propuesta 0002).
    if let Some(w) = weight {
        let current =
            repositories::sum_active_weights(&state.db, req.course_subject_id, req.term_id, None)
                .await?;
        if (current + w) > Decimal::from(100) {
            return Err(AppError::Validation(format!(
                "weight_percentage would exceed 100 for course_subject_id+term_id (current sum: {current})"
            )));
        }
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = evaluations::ActiveModel {
        id: Set(Uuid::new_v4()),
        course_subject_id: Set(req.course_subject_id),
        term_id: Set(req.term_id),
        teacher_assignment_id: Set(req.teacher_assignment_id),
        evaluation_number: Set(req.evaluation_number),
        title: Set(req.title.clone()),
        description: Set(req.description.clone()),
        status: Set(status),
        weight_percentage: Set(weight),
        due_on: Set(req.due_on),
        created_by_employee_id: Set(None),
        published_at: Set(None),
        closed_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_evaluation(&state.db, model)
        .await
        .map_err(translate_evaluation_db_err)?;

    let eval = repositories::find_evaluation_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("evaluation not found after insert".into()))?;

    Ok(assemble_evaluation_response(&state.db, &eval, None, None).await)
}

pub async fn list_evaluations(
    state: &AppState,
    query: ListEvaluationsQuery,
    scope: Option<&TeacherScope>,
) -> Result<Page<EvaluationResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };
    let status = match query.status.as_deref() {
        Some(s) => Some(parse_evaluation_status(s)?),
        None => None,
    };

    let scope_ids = scope.and_then(|s| {
        if s.is_teacher() {
            // ADR-0009 D4: `evaluations` queda dentro de la superficie
            // del filtro pero NO goza de homeroom-view (ADR-0010 D5-bis).
            // Por eso usamos base only.
            Some(s.read_course_subject_ids_no_homeroom())
        } else {
            None
        }
    });
    let scope_ref = scope_ids.as_deref();

    let rows = repositories::list_evaluations_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.course_subject_id,
        query.term_id,
        status,
        scope_ref,
    )
    .await?;

    let cs_ids: Vec<Uuid> = rows.iter().map(|r| r.course_subject_id).collect();
    let t_ids: Vec<Uuid> = rows.iter().map(|r| r.term_id).collect();
    let css = repositories::list_course_subjects_by_ids(&state.db, cs_ids).await?;
    let ts = repositories::list_terms_by_ids(&state.db, t_ids).await?;
    let cs_map: HashMap<Uuid, course_subjects::Model> =
        css.into_iter().map(|m| (m.id, m)).collect();
    let t_map: HashMap<Uuid, academic_terms::Model> = ts.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<EvaluationResponse> = rows
        .iter()
        .map(|r| {
            let cs = cs_map.get(&r.course_subject_id);
            let t = t_map.get(&r.term_id);
            to_evaluation_response(r, cs, t)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.created_at.into(), r.id)
    }))
}

pub async fn get_evaluation(
    state: &AppState,
    id: Uuid,
    scope: Option<&TeacherScope>,
) -> Result<EvaluationResponse, AppError> {
    let eval = repositories::find_evaluation_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(s) = scope
        && s.is_teacher()
        && !s.base_course_subject_ids.contains(&eval.course_subject_id)
    {
        // ADR-0009 D4: `evaluations` no goza de homeroom-view.
        return Err(AppError::NotFound);
    }
    Ok(assemble_evaluation_response(&state.db, &eval, None, None).await)
}

pub async fn delete_evaluation(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_evaluation(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

async fn assemble_evaluation_response(
    db: &sea_orm::DatabaseConnection,
    eval: &evaluations::Model,
    cs: Option<&course_subjects::Model>,
    t: Option<&academic_terms::Model>,
) -> EvaluationResponse {
    let cs = match cs {
        Some(v) => Some(v.clone()),
        None => repositories::find_course_subject_active(db, eval.course_subject_id)
            .await
            .ok()
            .flatten(),
    };
    let t = match t {
        Some(v) => Some(v.clone()),
        None => repositories::find_term_by_id(db, eval.term_id)
            .await
            .ok()
            .flatten(),
    };
    to_evaluation_response(eval, cs.as_ref(), t.as_ref())
}

// ── Evaluations helpers ───────────────────────────────────────────────

fn validate_evaluation_request(req: &CreateEvaluationRequest) -> Result<(), AppError> {
    if req.evaluation_number <= 0 {
        return Err(AppError::Validation(
            "evaluation_number must be greater than 0".into(),
        ));
    }
    let title = req.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation("title is required".into()));
    }
    if title.chars().count() > 150 {
        return Err(AppError::Validation(
            "title must be at most 150 characters".into(),
        ));
    }
    Ok(())
}

fn parse_evaluation_status(s: &str) -> Result<EvaluationStatus, AppError> {
    match s {
        "draft" => Ok(EvaluationStatus::Draft),
        "published" => Ok(EvaluationStatus::Published),
        "closed" => Ok(EvaluationStatus::Closed),
        "cancelled" => Ok(EvaluationStatus::Cancelled),
        other => Err(AppError::Validation(format!(
            "invalid evaluation status '{other}'"
        ))),
    }
}

fn parse_evaluation_weight(value: Option<f64>) -> Result<Option<Decimal>, AppError> {
    match value {
        None => Ok(None),
        Some(v) if !(0.0..=100.0).contains(&v) => Err(AppError::Validation(
            "weight_percentage must be between 0 and 100".into(),
        )),
        Some(v) => Decimal::from_str(&format!("{v:.2}"))
            .map(Some)
            .map_err(|e| AppError::Internal(format!("decimal parse: {e}"))),
    }
}

fn translate_evaluation_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_evaluations_course_subject_term_number_active" => "evaluation_number_taken",
        _ => "evaluation_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "evaluation_number_taken" => {
                "An evaluation with this number already exists for the course subject and term."
                    .into()
            }
            _ => "Evaluation conflict.".into(),
        },
    }
}

trait DbErrExt {
    fn db_ref(&self) -> &sea_orm::DbErr;
}

impl DbErrExt for AppError {
    fn db_ref(&self) -> &sea_orm::DbErr {
        match self {
            AppError::Db(e) => e,
            _ => panic!("translate_evaluation_db_err called on non-Db error"),
        }
    }
}

fn to_evaluation_response(
    m: &evaluations::Model,
    cs: Option<&course_subjects::Model>,
    t: Option<&academic_terms::Model>,
) -> EvaluationResponse {
    EvaluationResponse {
        id: m.id,
        course_subject_id: m.course_subject_id,
        term_id: m.term_id,
        teacher_assignment_id: m.teacher_assignment_id,
        evaluation_number: m.evaluation_number,
        title: m.title.clone(),
        description: m.description.clone(),
        status: evaluation_status_to_str(m.status.clone()),
        weight_percentage: m.weight_percentage.as_ref().map(|d| d.to_string()),
        due_on: m.due_on,
        published_at: m.published_at,
        closed_at: m.closed_at,
        created_at: m.created_at,
        updated_at: m.updated_at,
        course_subject: cs.map(|c| CourseSubjectEvalSummary {
            id: c.id,
            course_id: c.course_id,
            subject_id: c.subject_id,
        }),
        term: t.map(|t| TermEvalSummary {
            id: t.id,
            term_number: t.term_number,
            name: t.name.clone(),
        }),
    }
}

fn evaluation_status_to_str(s: EvaluationStatus) -> String {
    match s {
        EvaluationStatus::Draft => "draft".to_string(),
        EvaluationStatus::Published => "published".to_string(),
        EvaluationStatus::Closed => "closed".to_string(),
        EvaluationStatus::Cancelled => "cancelled".to_string(),
    }
}

// ── Student evaluation grades ──────────────────────────────────────────

pub async fn create_grade(
    state: &AppState,
    req: CreateGradeRequest,
    scope: Option<&TeacherScope>,
) -> Result<GradeResponse, AppError> {
    let quantitative = parse_grade_value(req.quantitative_grade, "quantitative_grade")?;
    let qualitative = match req.qualitative_grade.as_deref() {
        Some(s) => Some(parse_qualitative_grade(s)?),
        None => None,
    };
    if quantitative.is_none() && qualitative.is_none() {
        return Err(AppError::Validation(
            "either quantitative_grade or qualitative_grade is required".into(),
        ));
    }
    if quantitative.is_some() && qualitative.is_some() {
        return Err(AppError::Validation(
            "only one of quantitative_grade or qualitative_grade is allowed".into(),
        ));
    }

    // Validación de scope (ADR-0011 §D2): un docente no puede escribir
    // contra un `course_subject_id` que sólo está en su alcance vía
    // homeroom-view.
    if scope.is_some_and(|s| {
        s.is_teacher() && !s.base_course_subject_ids.contains(&req.course_subject_id)
    }) {
        return Err(AppError::RuleViolation {
            code: "forbidden_homeroom_only",
            message: "Teachers can only write grades in their assigned course subjects.".into(),
        });
    }

    if repositories::find_enrollment_active(&state.db, req.enrollment_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "enrollment_id not found or deleted".into(),
        ));
    }
    let evaluation = repositories::find_evaluation_by_id(&state.db, req.evaluation_id)
        .await?
        .ok_or_else(|| AppError::Validation("evaluation_id not found".into()))?;
    if evaluation.course_subject_id != req.course_subject_id {
        return Err(AppError::Validation(
            "course_subject_id does not match the evaluation's course_subject".into(),
        ));
    }

    // Validación de status (ADR-0011 §D3): un docente sólo puede
    // escribir contra evaluaciones en `published`. Las evaluaciones
    // en `draft`/`closed`/`cancelled` devuelven
    // `evaluation_not_published`. El `Director` y `Coordinator` no
    // tienen esta restricción.
    if scope.is_some_and(|s| s.is_teacher()) && evaluation.status != EvaluationStatus::Published {
        return Err(AppError::RuleViolation {
            code: "evaluation_not_published",
            message: "Teachers can only write grades against published evaluations.".into(),
        });
    }

    // Validación de escala (ADR-0011 §D4): el contenido de la nota
    // debe coincidir con `course_subjects.grading_scale`.
    enforce_scale_match(
        state,
        req.course_subject_id,
        quantitative.is_some(),
        qualitative.is_some(),
    )
    .await?;

    if let Some(emp_id) = req.graded_by_employee_id
        && repositories::find_employee_active(&state.db, emp_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "graded_by_employee_id is not an active employee".into(),
        ));
    }

    if repositories::find_active_grade_for_pair(&state.db, req.enrollment_id, req.evaluation_id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict {
            code: "grade_already_exists",
            message: "An active grade already exists for this enrollment and evaluation; use PATCH to supersede."
                .into(),
        });
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = student_evaluation_grades::ActiveModel {
        id: Set(Uuid::new_v4()),
        enrollment_id: Set(req.enrollment_id),
        course_subject_id: Set(req.course_subject_id),
        evaluation_id: Set(req.evaluation_id),
        graded_by_employee_id: Set(req.graded_by_employee_id),
        quantitative_grade: Set(quantitative),
        qualitative_grade: Set(qualitative),
        observation: Set(req.observation.clone()),
        graded_at: Set(now),
        voided_at: Set(None),
        voided_by_employee_id: Set(None),
        void_reason: Set(None),
        supersedes_grade_id: Set(None),
    };

    let inserted = repositories::insert_grade(&state.db, model)
        .await
        .map_err(translate_grade_db_err)?;

    // Auditoría: insertar en academic_audit_logs.
    let after_value = serde_json::to_value(grade_to_audit_json(&inserted))
        .map_err(|e| AppError::Internal(format!("audit json: {e}")))?;
    let entry = AuditEntry {
        actor_user_id: None,
        actor_employee_id: req.graded_by_employee_id,
        entity_table: "student_evaluation_grade",
        entity_id: inserted.id,
        action: "create",
        before_data: None,
        after_data: Some(after_value),
        reason: None,
    };
    repositories::insert_audit_log(&state.db, &entry).await?;

    let grade = repositories::find_grade_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("grade not found after insert".into()))?;
    Ok(assemble_grade_response(&state.db, &grade, None, false).await)
}

pub async fn list_grades(
    state: &AppState,
    query: ListGradesQuery,
    scope: Option<&TeacherScope>,
) -> Result<Page<GradeResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let scope_ids = scope.and_then(|s| {
        if s.is_teacher() {
            Some(s.read_course_subject_ids())
        } else {
            None
        }
    });
    let scope_ref = scope_ids.as_deref();

    let rows = repositories::list_grades_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.enrollment_id,
        query.evaluation_id,
        query.course_subject_id,
        scope_ref,
    )
    .await?;

    let rows = filter_homeroom_view_grades(state, rows, scope).await?;

    let eval_ids: Vec<Uuid> = rows.iter().map(|r| r.evaluation_id).collect();
    let evals = repositories::list_evaluations_by_ids(&state.db, eval_ids).await?;
    let eval_map: HashMap<Uuid, evaluations::Model> =
        evals.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<GradeResponse> = rows
        .iter()
        .map(|r| {
            let e = eval_map.get(&r.evaluation_id);
            let via_homeroom_view = compute_via_homeroom_view(scope, r.course_subject_id);
            to_grade_response(r, e, via_homeroom_view)
        })
        .collect();

    Ok(build_page(responses, limit, |r| (r.graded_at.into(), r.id)))
}

/// Filtra las filas que entran por homeroom-view verificando que la
/// matrícula siga vigente en un curso cuyo guía es el docente
/// (ADR-0010 D5-bis.2: cambio de curso del estudiante transfiere la
/// visibilidad). Las filas en base scope pasan sin verificación.
async fn filter_homeroom_view_grades(
    state: &AppState,
    rows: Vec<student_evaluation_grades::Model>,
    scope: Option<&TeacherScope>,
) -> Result<Vec<student_evaluation_grades::Model>, AppError> {
    let Some(s) = scope.filter(|s| s.is_teacher()) else {
        return Ok(rows);
    };
    if s.homeroom_only_course_subject_ids.is_empty() {
        return Ok(rows);
    }
    let teacher_employee_id = s.employee_id.expect("teacher scope");

    let enrollment_ids: Vec<Uuid> = rows
        .iter()
        .filter(|r| {
            s.homeroom_only_course_subject_ids
                .contains(&r.course_subject_id)
        })
        .map(|r| r.enrollment_id)
        .collect();
    if enrollment_ids.is_empty() {
        return Ok(rows);
    }

    let active_enrollments = repositories::list_active_enrollments_in_teacher_courses(
        &state.db,
        enrollment_ids,
        teacher_employee_id,
    )
    .await?;
    let active: std::collections::HashSet<Uuid> = active_enrollments.into_iter().collect();

    Ok(rows
        .into_iter()
        .filter(|r| {
            if s.base_course_subject_ids.contains(&r.course_subject_id) {
                return true;
            }
            active.contains(&r.enrollment_id)
        })
        .collect())
}

pub async fn get_grade(
    state: &AppState,
    id: Uuid,
    scope: Option<&TeacherScope>,
) -> Result<GradeResponse, AppError> {
    let grade = repositories::find_grade_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(s) = scope
        && !s.allows_read(grade.course_subject_id)
    {
        return Err(AppError::NotFound);
    }
    Ok(assemble_grade_response(
        &state.db,
        &grade,
        None,
        compute_via_homeroom_view(scope, grade.course_subject_id),
    )
    .await)
}

/// PATCH de corrección: anula la nota vigente y crea una nueva fila
/// con `supersedes_grade_id = old_id`. La operación es transaccional y
/// emite un evento de auditoría `supersede`.
pub async fn supersede_grade(
    state: &AppState,
    id: Uuid,
    req: SupersedeGradeRequest,
    scope: Option<&TeacherScope>,
) -> Result<GradeResponse, AppError> {
    if req.reason.trim().is_empty() {
        return Err(AppError::Validation("reason is required".into()));
    }
    let quantitative = parse_grade_value(req.quantitative_grade, "quantitative_grade")?;
    let qualitative = match req.qualitative_grade.as_deref() {
        Some(s) => Some(parse_qualitative_grade(s)?),
        None => None,
    };
    if quantitative.is_none() && qualitative.is_none() {
        return Err(AppError::Validation(
            "either quantitative_grade or qualitative_grade is required".into(),
        ));
    }
    if quantitative.is_some() && qualitative.is_some() {
        return Err(AppError::Validation(
            "only one of quantitative_grade or qualitative_grade is allowed".into(),
        ));
    }

    let current = repositories::find_grade_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if current.voided_at.is_some() {
        return Err(AppError::Conflict {
            code: "grade_already_voided",
            message: "Cannot supersede a voided grade.".into(),
        });
    }

    // Mismas guardas que `create_grade` (ADR-0011): homeroom-only /
    // evaluation_not_published / scale_mismatch.
    if scope.is_some_and(|s| {
        s.is_teacher()
            && !s
                .base_course_subject_ids
                .contains(&current.course_subject_id)
    }) {
        return Err(AppError::RuleViolation {
            code: "forbidden_homeroom_only",
            message: "Teachers can only supersede grades in their assigned course subjects.".into(),
        });
    }
    let evaluation = repositories::find_evaluation_by_id(&state.db, current.evaluation_id)
        .await?
        .ok_or_else(|| AppError::Internal("evaluation not found for grade".into()))?;
    if scope.is_some_and(|s| s.is_teacher()) && evaluation.status != EvaluationStatus::Published {
        return Err(AppError::RuleViolation {
            code: "evaluation_not_published",
            message: "Teachers can only supersede grades against published evaluations.".into(),
        });
    }
    enforce_scale_match(
        state,
        current.course_subject_id,
        quantitative.is_some(),
        qualitative.is_some(),
    )
    .await?;

    if let Some(emp_id) = req.graded_by_employee_id
        && repositories::find_employee_active(&state.db, emp_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "graded_by_employee_id is not an active employee".into(),
        ));
    }

    let txn = state.db.begin().await?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    // 1. Anular la nota vigente
    let voided = repositories::void_grade(
        &txn,
        current.id,
        req.graded_by_employee_id,
        &req.reason,
        now,
    )
    .await?;
    if !voided {
        return Err(AppError::Conflict {
            code: "grade_concurrent_modification",
            message: "Grade was modified concurrently.".into(),
        });
    }

    // 2. Crear la nueva fila con supersedes_grade_id
    let new_grade_id = Uuid::new_v4();
    let new_model = student_evaluation_grades::ActiveModel {
        id: Set(new_grade_id),
        enrollment_id: Set(current.enrollment_id),
        course_subject_id: Set(current.course_subject_id),
        evaluation_id: Set(current.evaluation_id),
        graded_by_employee_id: Set(req.graded_by_employee_id),
        quantitative_grade: Set(quantitative),
        qualitative_grade: Set(qualitative),
        observation: Set(req.observation.clone()),
        graded_at: Set(now),
        voided_at: Set(None),
        voided_by_employee_id: Set(None),
        void_reason: Set(None),
        supersedes_grade_id: Set(Some(current.id)),
    };
    let inserted = repositories::insert_grade(&txn, new_model)
        .await
        .map_err(translate_grade_db_err)?;

    // 3. Auditoría: action = 'supersede' con before_data y after_data
    let before_value = serde_json::to_value(grade_to_audit_json(&current))
        .map_err(|e| AppError::Internal(format!("audit json: {e}")))?;
    let after_value = serde_json::to_value(grade_to_audit_json(&inserted))
        .map_err(|e| AppError::Internal(format!("audit json: {e}")))?;
    let entry = AuditEntry {
        actor_user_id: None,
        actor_employee_id: req.graded_by_employee_id,
        entity_table: "student_evaluation_grade",
        entity_id: inserted.id,
        action: "supersede",
        before_data: Some(before_value),
        after_data: Some(after_value),
        reason: Some(&req.reason),
    };
    repositories::insert_audit_log(&txn, &entry).await?;

    txn.commit().await?;

    let new_grade = repositories::find_grade_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("grade not found after supersede".into()))?;
    Ok(assemble_grade_response(&state.db, &new_grade, None, false).await)
}

/// DELETE: anula una nota activa. Emite `audit` con action = 'void'.
/// Valida que el solicitante (si es docente) tenga la materia en su
/// alcance base (ADR-0011 §D2 — el homeroom-view no habilita escritura).
pub async fn void_grade_endpoint(
    state: &AppState,
    id: Uuid,
    reason: &str,
    scope: Option<&TeacherScope>,
) -> Result<(), AppError> {
    if reason.trim().is_empty() {
        return Err(AppError::Validation("reason is required".into()));
    }
    let current = repositories::find_grade_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if current.voided_at.is_some() {
        return Err(AppError::Conflict {
            code: "grade_already_voided",
            message: "Grade is already voided.".into(),
        });
    }
    if let Some(s) = scope.filter(|s| s.is_teacher())
        && !s
            .base_course_subject_ids
            .contains(&current.course_subject_id)
    {
        return Err(AppError::RuleViolation {
            code: "forbidden_homeroom_only",
            message: "Teachers can only void grades in their assigned course subjects.".into(),
        });
    }
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let txn = state.db.begin().await?;
    let voided = repositories::void_grade(&txn, id, None, reason, now).await?;
    if !voided {
        return Err(AppError::Conflict {
            code: "grade_concurrent_modification",
            message: "Grade was modified concurrently.".into(),
        });
    }
    let before_value = serde_json::to_value(grade_to_audit_json(&current))
        .map_err(|e| AppError::Internal(format!("audit json: {e}")))?;
    let entry = AuditEntry {
        actor_user_id: None,
        actor_employee_id: None,
        entity_table: "student_evaluation_grade",
        entity_id: id,
        action: "void",
        before_data: Some(before_value),
        after_data: None,
        reason: Some(reason),
    };
    repositories::insert_audit_log(&txn, &entry).await?;
    txn.commit().await?;
    Ok(())
}

async fn assemble_grade_response(
    db: &sea_orm::DatabaseConnection,
    grade: &student_evaluation_grades::Model,
    eval: Option<&evaluations::Model>,
    via_homeroom_view: bool,
) -> GradeResponse {
    let eval = match eval {
        Some(e) => Some(e.clone()),
        None => repositories::find_evaluation_by_id(db, grade.evaluation_id)
            .await
            .ok()
            .flatten(),
    };
    to_grade_response(grade, eval.as_ref(), via_homeroom_view)
}

fn to_grade_response(
    m: &student_evaluation_grades::Model,
    eval: Option<&evaluations::Model>,
    via_homeroom_view: bool,
) -> GradeResponse {
    GradeResponse {
        id: m.id,
        enrollment_id: m.enrollment_id,
        course_subject_id: m.course_subject_id,
        evaluation_id: m.evaluation_id,
        graded_by_employee_id: m.graded_by_employee_id,
        quantitative_grade: m.quantitative_grade.as_ref().map(|d| d.to_string()),
        qualitative_grade: m.qualitative_grade.as_ref().map(qualitative_grade_to_str),
        observation: m.observation.clone(),
        graded_at: m.graded_at,
        voided_at: m.voided_at,
        voided_by_employee_id: m.voided_by_employee_id,
        void_reason: m.void_reason.clone(),
        supersedes_grade_id: m.supersedes_grade_id,
        evaluation: eval.map(|e| EvaluationSummaryForGrade {
            id: e.id,
            title: e.title.clone(),
            evaluation_number: e.evaluation_number,
        }),
        via_homeroom_view,
    }
}

/// Computa el flag `via_homeroom_view` para una nota/resultado, mirando si
/// el solicitante es un docente cuya materia está solo en el conjunto
/// `homeroom_only_course_subject_ids` de su `TeacherScope` (es decir, la ve
/// únicamente porque es docente-guía del curso del estudiante). Para roles
/// distintos de `Teacher` siempre devuelve `false`. Ver ADR-0010 §D5-bis.3.
fn compute_via_homeroom_view(scope: Option<&TeacherScope>, course_subject_id: Uuid) -> bool {
    scope
        .map(|s| {
            s.is_teacher()
                && s.homeroom_only_course_subject_ids
                    .contains(&course_subject_id)
        })
        .unwrap_or(false)
}

fn grade_to_audit_json(m: &student_evaluation_grades::Model) -> serde_json::Value {
    serde_json::json!({
        "id": m.id,
        "enrollment_id": m.enrollment_id,
        "course_subject_id": m.course_subject_id,
        "evaluation_id": m.evaluation_id,
        "graded_by_employee_id": m.graded_by_employee_id,
        "quantitative_grade": m.quantitative_grade.as_ref().map(|d| d.to_string()),
        "qualitative_grade": m.qualitative_grade.as_ref().map(qualitative_grade_to_str),
        "observation": m.observation,
        "graded_at": m.graded_at,
        "voided_at": m.voided_at,
        "voided_by_employee_id": m.voided_by_employee_id,
        "void_reason": m.void_reason,
        "supersedes_grade_id": m.supersedes_grade_id,
    })
}

fn parse_grade_value(value: Option<f64>, field: &str) -> Result<Option<Decimal>, AppError> {
    match value {
        None => Ok(None),
        Some(v) if !(0.0..=20.0).contains(&v) => Err(AppError::Validation(format!(
            "{field} must be between 0 and 20"
        ))),
        Some(v) => Decimal::from_str(&format!("{v:.2}"))
            .map(Some)
            .map_err(|e| AppError::Internal(format!("decimal parse: {e}"))),
    }
}

/// Verifica que el contenido de la nota (cuantitativa o cualitativa)
/// coincida con `course_subjects.grading_scale` per ADR-0011 §D4.
/// Devuelve `AppError::BusinessRule { code: "scale_mismatch", ... }`
/// si hay inconsistencia.
async fn enforce_scale_match(
    state: &AppState,
    course_subject_id: Uuid,
    has_quantitative: bool,
    has_qualitative: bool,
) -> Result<(), AppError> {
    let Some(scale) =
        repositories::find_course_subject_grading_scale(&state.db, course_subject_id).await?
    else {
        return Err(AppError::Validation(
            "course_subject_id not found or deleted".into(),
        ));
    };
    let ok = match scale {
        GradingScaleType::Quantitative120 => has_quantitative && !has_qualitative,
        GradingScaleType::QualitativeLettersAE | GradingScaleType::QualitativeDescriptiveEbra => {
            has_qualitative && !has_quantitative
        }
    };
    if !ok {
        return Err(AppError::BusinessRule {
            code: "scale_mismatch",
            message: format!(
                "grade payload does not match the course subject's grading scale ({})",
                grading_scale_to_str(scale)
            ),
        });
    }
    Ok(())
}

fn grading_scale_to_str(s: GradingScaleType) -> &'static str {
    match s {
        GradingScaleType::Quantitative120 => "quantitative_1_20",
        GradingScaleType::QualitativeLettersAE => "qualitative_letters_a_e",
        GradingScaleType::QualitativeDescriptiveEbra => "qualitative_descriptive_ebra",
    }
}

fn grading_scale_to_owned(s: GradingScaleType) -> String {
    grading_scale_to_str(s).to_string()
}

fn stage_to_str(s: AcademicStage) -> String {
    match s {
        AcademicStage::Preschool => "preschool".to_string(),
        AcademicStage::Primary => "primary".to_string(),
        AcademicStage::HighSchool => "high_school".to_string(),
    }
}

fn parse_qualitative_grade(s: &str) -> Result<QualitativeGradeType, AppError> {
    match s {
        "E" => Ok(QualitativeGradeType::E),
        "B" => Ok(QualitativeGradeType::B),
        "R" => Ok(QualitativeGradeType::R),
        "A" => Ok(QualitativeGradeType::A),
        "C" => Ok(QualitativeGradeType::C),
        "D" => Ok(QualitativeGradeType::D),
        other => Err(AppError::Validation(format!(
            "invalid qualitative_grade '{other}'"
        ))),
    }
}

fn qualitative_grade_to_str(g: &QualitativeGradeType) -> String {
    match g {
        QualitativeGradeType::E => "E".to_string(),
        QualitativeGradeType::B => "B".to_string(),
        QualitativeGradeType::R => "R".to_string(),
        QualitativeGradeType::A => "A".to_string(),
        QualitativeGradeType::C => "C".to_string(),
        QualitativeGradeType::D => "D".to_string(),
    }
}

/// Equivalente de `filter_homeroom_view_grades` para `term_subject_results`.
async fn filter_homeroom_view_term_results(
    state: &AppState,
    rows: Vec<term_subject_results::Model>,
    scope: Option<&TeacherScope>,
) -> Result<Vec<term_subject_results::Model>, AppError> {
    let Some(s) = scope.filter(|s| s.is_teacher()) else {
        return Ok(rows);
    };
    if s.homeroom_only_course_subject_ids.is_empty() {
        return Ok(rows);
    }
    let teacher_employee_id = s.employee_id.expect("teacher scope");

    let enrollment_ids: Vec<Uuid> = rows
        .iter()
        .filter(|r| {
            s.homeroom_only_course_subject_ids
                .contains(&r.course_subject_id)
        })
        .map(|r| r.enrollment_id)
        .collect();
    if enrollment_ids.is_empty() {
        return Ok(rows);
    }

    let active_enrollments = repositories::list_active_enrollments_in_teacher_courses(
        &state.db,
        enrollment_ids,
        teacher_employee_id,
    )
    .await?;
    let active: std::collections::HashSet<Uuid> = active_enrollments.into_iter().collect();

    Ok(rows
        .into_iter()
        .filter(|r| {
            if s.base_course_subject_ids.contains(&r.course_subject_id) {
                return true;
            }
            active.contains(&r.enrollment_id)
        })
        .collect())
}

fn translate_grade_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_grades_current_per_enrollment_evaluation" => "grade_already_exists",
        _ => "grade_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "grade_already_exists" => {
                "An active grade already exists for this enrollment and evaluation.".into()
            }
            _ => "Grade conflict.".into(),
        },
    }
}

// ── Term subject results ──────────────────────────────────────────────

pub async fn create_term_result(
    state: &AppState,
    req: CreateTermResultRequest,
    scope: Option<&TeacherScope>,
) -> Result<TermResultResponse, AppError> {
    // ADR-0011 §D2: el docente tiene `GradeManage` (matriz RBAC), pero
    // la creación de `term_subject_results` sigue siendo potestad de
    // la administración. Esto preserva el principio de "el cierre del
    // lapso lo firma la dirección". La regla opera a nivel servicio
    // para no introducir un nuevo `PermissionMarker` (per ADR-0010
    // D5-bis.1).
    if scope.is_some_and(|s| s.is_teacher()) {
        return Err(AppError::RuleViolation {
            code: "term_result_teacher_forbidden",
            message:
                "Teachers cannot create term subject results; this is reserved for administrators."
                    .into(),
        });
    }

    let quantitative = match req.quantitative_final {
        Some(v) if !(0.0..=20.0).contains(&v) => {
            return Err(AppError::Validation(
                "quantitative_final must be between 0 and 20".into(),
            ));
        }
        Some(v) => Some(
            Decimal::from_str(&format!("{v:.2}"))
                .map_err(|e| AppError::Internal(format!("decimal parse: {e}")))?,
        ),
        None => None,
    };
    let qualitative = match req.qualitative_final.as_deref() {
        Some(s) => Some(parse_qualitative_grade(s)?),
        None => None,
    };
    if quantitative.is_none() && qualitative.is_none() {
        return Err(AppError::Validation(
            "either quantitative_final or qualitative_final is required".into(),
        ));
    }
    if quantitative.is_some() && qualitative.is_some() {
        return Err(AppError::Validation(
            "only one of quantitative_final or qualitative_final is allowed".into(),
        ));
    }

    if repositories::find_enrollment_active(&state.db, req.enrollment_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "enrollment_id not found or deleted".into(),
        ));
    }
    if repositories::find_course_subject_active(&state.db, req.course_subject_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation(
            "course_subject_id not found or deleted".into(),
        ));
    }
    if repositories::find_term_by_id(&state.db, req.term_id)
        .await?
        .is_none()
    {
        return Err(AppError::Validation("term_id not found".into()));
    }

    // ADR-0011 §D4: validación de escala.
    enforce_scale_match(
        state,
        req.course_subject_id,
        quantitative.is_some(),
        qualitative.is_some(),
    )
    .await?;

    if let Some(emp_id) = req.closed_by_employee_id
        && repositories::find_employee_active(&state.db, emp_id)
            .await?
            .is_none()
    {
        return Err(AppError::Validation(
            "closed_by_employee_id is not an active employee".into(),
        ));
    }

    if repositories::find_term_result_by_triple(
        &state.db,
        req.enrollment_id,
        req.course_subject_id,
        req.term_id,
    )
    .await?
    .is_some()
    {
        return Err(AppError::Conflict {
            code: "term_result_already_exists",
            message:
                "A term subject result already exists for this enrollment, course subject, and term."
                    .into(),
        });
    }

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let model = term_subject_results::ActiveModel {
        id: Set(Uuid::new_v4()),
        enrollment_id: Set(req.enrollment_id),
        course_subject_id: Set(req.course_subject_id),
        term_id: Set(req.term_id),
        quantitative_final: Set(quantitative),
        qualitative_final: Set(qualitative),
        calculated_at: Set(now),
        closed_at: Set(None),
        closed_by_employee_id: Set(req.closed_by_employee_id),
    };

    let inserted = repositories::insert_term_result(&state.db, model)
        .await
        .map_err(translate_term_result_db_err)?;

    let after_value = serde_json::to_value(term_result_to_audit_json(&inserted))
        .map_err(|e| AppError::Internal(format!("audit json: {e}")))?;
    let entry = AuditEntry {
        actor_user_id: None,
        actor_employee_id: req.closed_by_employee_id,
        entity_table: "term_subject_result",
        entity_id: inserted.id,
        action: "create",
        before_data: None,
        after_data: Some(after_value),
        reason: None,
    };
    repositories::insert_audit_log(&state.db, &entry).await?;

    let result = repositories::find_term_result_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("term_result not found after insert".into()))?;
    Ok(assemble_term_result_response(&state.db, &result, None, None, None, false).await)
}

pub async fn list_term_results(
    state: &AppState,
    query: ListTermResultsQuery,
    scope: Option<&TeacherScope>,
) -> Result<Page<TermResultResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };

    let scope_ids = scope.and_then(|s| {
        if s.is_teacher() {
            Some(s.read_course_subject_ids())
        } else {
            None
        }
    });
    let scope_ref = scope_ids.as_deref();

    let rows = repositories::list_term_results_paginated(
        &state.db,
        cursor,
        fetch_limit,
        query.enrollment_id,
        query.course_subject_id,
        query.term_id,
        scope_ref,
    )
    .await?;

    let rows = filter_homeroom_view_term_results(state, rows, scope).await?;

    let enr_ids: Vec<Uuid> = rows.iter().map(|r| r.enrollment_id).collect();
    let cs_ids: Vec<Uuid> = rows.iter().map(|r| r.course_subject_id).collect();
    let t_ids: Vec<Uuid> = rows.iter().map(|r| r.term_id).collect();
    let enrs = repositories::list_enrollments_by_ids(&state.db, enr_ids).await?;
    let css = repositories::list_course_subjects_by_ids(&state.db, cs_ids).await?;
    let ts = repositories::list_terms_by_ids(&state.db, t_ids).await?;
    let enr_map: HashMap<Uuid, enrollments::Model> = enrs.into_iter().map(|m| (m.id, m)).collect();
    let cs_map: HashMap<Uuid, course_subjects::Model> =
        css.into_iter().map(|m| (m.id, m)).collect();
    let t_map: HashMap<Uuid, academic_terms::Model> = ts.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<TermResultResponse> = rows
        .iter()
        .map(|r| {
            let e = enr_map.get(&r.enrollment_id);
            let c = cs_map.get(&r.course_subject_id);
            let t = t_map.get(&r.term_id);
            let via_homeroom_view = compute_via_homeroom_view(scope, r.course_subject_id);
            to_term_result_response(r, e, c, t, via_homeroom_view)
        })
        .collect();

    Ok(build_page(responses, limit, |r| {
        (r.calculated_at.into(), r.id)
    }))
}

pub async fn get_term_result(
    state: &AppState,
    id: Uuid,
    scope: Option<&TeacherScope>,
) -> Result<TermResultResponse, AppError> {
    let result = repositories::find_term_result_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(s) = scope
        && !s.allows_read(result.course_subject_id)
    {
        return Err(AppError::NotFound);
    }
    Ok(assemble_term_result_response(
        &state.db,
        &result,
        None,
        None,
        None,
        compute_via_homeroom_view(scope, result.course_subject_id),
    )
    .await)
}

async fn assemble_term_result_response(
    db: &sea_orm::DatabaseConnection,
    r: &term_subject_results::Model,
    enr: Option<&enrollments::Model>,
    cs: Option<&course_subjects::Model>,
    t: Option<&academic_terms::Model>,
    via_homeroom_view: bool,
) -> TermResultResponse {
    let enr = match enr {
        Some(v) => Some(v.clone()),
        None => repositories::find_enrollment_active(db, r.enrollment_id)
            .await
            .ok()
            .flatten(),
    };
    let cs = match cs {
        Some(v) => Some(v.clone()),
        None => repositories::find_course_subject_active(db, r.course_subject_id)
            .await
            .ok()
            .flatten(),
    };
    let t = match t {
        Some(v) => Some(v.clone()),
        None => repositories::find_term_by_id(db, r.term_id)
            .await
            .ok()
            .flatten(),
    };
    to_term_result_response(r, enr.as_ref(), cs.as_ref(), t.as_ref(), via_homeroom_view)
}

fn to_term_result_response(
    m: &term_subject_results::Model,
    enr: Option<&enrollments::Model>,
    cs: Option<&course_subjects::Model>,
    t: Option<&academic_terms::Model>,
    via_homeroom_view: bool,
) -> TermResultResponse {
    TermResultResponse {
        id: m.id,
        enrollment_id: m.enrollment_id,
        course_subject_id: m.course_subject_id,
        term_id: m.term_id,
        quantitative_final: m.quantitative_final.as_ref().map(|d| d.to_string()),
        qualitative_final: m.qualitative_final.as_ref().map(qualitative_grade_to_str),
        calculated_at: m.calculated_at,
        closed_at: m.closed_at,
        closed_by_employee_id: m.closed_by_employee_id,
        enrollment: enr.map(|e| EnrollmentSummaryForResult {
            id: e.id,
            student_id: e.student_id,
        }),
        course_subject: cs.map(|c| CourseSubjectEvalSummary {
            id: c.id,
            course_id: c.course_id,
            subject_id: c.subject_id,
        }),
        term: t.map(|t| TermEvalSummary {
            id: t.id,
            term_number: t.term_number,
            name: t.name.clone(),
        }),
        via_homeroom_view,
    }
}

fn term_result_to_audit_json(m: &term_subject_results::Model) -> serde_json::Value {
    serde_json::json!({
        "id": m.id,
        "enrollment_id": m.enrollment_id,
        "course_subject_id": m.course_subject_id,
        "term_id": m.term_id,
        "quantitative_final": m.quantitative_final.as_ref().map(|d| d.to_string()),
        "qualitative_final": m.qualitative_final.as_ref().map(qualitative_grade_to_str),
        "calculated_at": m.calculated_at,
        "closed_at": m.closed_at,
        "closed_by_employee_id": m.closed_by_employee_id,
    })
}

fn translate_term_result_db_err(e: AppError) -> AppError {
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    let name = constraint_name(e.db_ref()).unwrap_or("");
    let code = match name {
        "ux_term_subject_results" => "term_result_already_exists",
        _ => "term_result_conflict",
    };
    AppError::Conflict {
        code,
        message: match code {
            "term_result_already_exists" => {
                "A term subject result already exists for this triple.".into()
            }
            _ => "Term subject result conflict.".into(),
        },
    }
}

// ── Gradebook (matriz agregada, Iter 22) ────────────────────────────────

/// Devuelve la matriz del gradebook para el par
/// `(course_subject_id, term_id)`. Aplica el filtro de scope (el
/// docente sólo ve si la materia está en su `TeacherScope`). Una sola
/// carga con queries batcheadas — no N+1. Ver ADR-0011 + propuesta
/// `0005-gradebook-entry-surface.md`.
pub async fn get_gradebook(
    state: &AppState,
    course_subject_id: Uuid,
    term_id: Uuid,
    scope: Option<&TeacherScope>,
) -> Result<GradebookResponse, AppError> {
    // Validación de scope (per `get_evaluation`): el docente que sólo ve
    // la materia por homeroom-view NO puede ver la grilla completa
    // (sigue pudiendo ver notas individuales por homeroom-view).
    if let Some(s) = scope.filter(|s| s.is_teacher())
        && !s.base_course_subject_ids.contains(&course_subject_id)
    {
        return Err(AppError::NotFound);
    }

    // Cargar `course_subject` para resolver `course_id` y `grading_scale`.
    let cs = repositories::find_course_subject_active(&state.db, course_subject_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let course_id = cs.course_id;

    // Cargar `course` + `academic_level` + `subject` en 3 queries
    // batcheadas (no N+1).
    let course_meta = repositories::list_courses_meta_by_ids(&state.db, &[course_id]).await?;
    let Some(course_row) = course_meta.first() else {
        return Err(AppError::NotFound);
    };
    let level_meta =
        repositories::list_academic_levels_meta_by_ids(&state.db, &[course_row.academic_level_id])
            .await?;
    let Some(level_row) = level_meta.first() else {
        return Err(AppError::NotFound);
    };
    let subject_meta = repositories::list_subjects_meta_by_ids(&state.db, &[cs.subject_id]).await?;
    let Some(subject_row) = subject_meta.first() else {
        return Err(AppError::NotFound);
    };

    // `term` debe existir.
    let term_model = repositories::find_term_by_id(&state.db, term_id)
        .await?
        .ok_or(AppError::NotFound)?;

    // Evaluations del par (filtradas: cancelled excluido; draft sólo
    // propios del docente).
    let teacher_employee_id = scope.and_then(|s| s.employee_id);
    let evaluations = repositories::list_evaluations_for_gradebook(
        &state.db,
        course_subject_id,
        term_id,
        teacher_employee_id,
    )
    .await?;

    // Enrollments activos del curso.
    let enrollments =
        repositories::list_active_enrollments_for_course(&state.db, course_id).await?;
    let enrollment_ids: Vec<Uuid> = enrollments.iter().map(|e| e.id).collect();

    // Student + person data en una sola query con JOINs.
    let student_data =
        repositories::list_student_person_data_for_enrollments(&state.db, &enrollment_ids).await?;
    let student_map: HashMap<Uuid, StudentForGradebook> =
        student_data.into_iter().map(|s| (s.id, s)).collect();

    // Grades activas para todas las (evaluation_id × enrollment_id).
    let evaluation_ids: Vec<Uuid> = evaluations.iter().map(|e| e.id).collect();
    let grades = repositories::list_grades_for_gradebook(
        &state.db,
        course_subject_id,
        &evaluation_ids,
        &enrollment_ids,
    )
    .await?;
    let grade_eval_ids: Vec<Uuid> = grades.iter().map(|g| g.evaluation_id).collect();
    let eval_models_for_grades =
        repositories::list_evaluations_by_ids(&state.db, grade_eval_ids).await?;
    let eval_map: HashMap<Uuid, evaluations::Model> = eval_models_for_grades
        .into_iter()
        .map(|m| (m.id, m))
        .collect();

    // Term result abierto (si existe).
    let term_result_model =
        repositories::find_term_result_for_gradebook(&state.db, course_subject_id, term_id).await?;

    // Construir `EvaluationResponse[]`.
    let eval_responses: Vec<EvaluationResponse> = evaluations
        .iter()
        .map(|e| to_evaluation_response(e, Some(&cs), Some(&term_model)))
        .collect();

    // Construir `GradeResponse[]` con `via_homeroom_view` calculado.
    let grade_responses: Vec<GradeResponse> = grades
        .iter()
        .map(|g| {
            let eval = eval_map.get(&g.evaluation_id);
            let via = compute_via_homeroom_view(scope, g.course_subject_id);
            to_grade_response(g, eval, via)
        })
        .collect();

    // Construir `GradebookEnrollmentSummary[]`.
    let enrollment_responses: Vec<GradebookEnrollmentSummary> = enrollments
        .iter()
        .map(|e| {
            let sd = student_map.get(&e.student_id);
            GradebookEnrollmentSummary {
                id: e.id,
                student_id: e.student_id,
                student_code: sd.and_then(|s| s.student_code.clone()),
                student_first_names: sd.and_then(|s| s.first_names.clone()),
                student_last_names: sd.and_then(|s| s.last_names.clone()),
                status: enrollment_status_to_str(e.status.clone()),
            }
        })
        .collect();

    // Construir `TermResultResponse?`.
    let term_result_response: Option<TermResultResponse> = term_result_model
        .map(|m| to_term_result_response(&m, None, Some(&cs), Some(&term_model), false));

    Ok(GradebookResponse {
        course_subject: CourseSubjectGradebookSummary {
            id: cs.id,
            course_id: cs.course_id,
            subject_id: cs.subject_id,
            course_section: course_row.section.clone(),
            subject_name: subject_row.name.clone(),
            grading_scale: grading_scale_to_owned(cs.grading_scale.clone()),
            course_stage: stage_to_str(level_row.stage.clone()),
        },
        term: TermEvalSummary {
            id: term_model.id,
            term_number: term_model.term_number,
            name: term_model.name.clone(),
        },
        evaluations: eval_responses,
        enrollments: enrollment_responses,
        grades: grade_responses,
        term_result: term_result_response,
    })
}

/// Devuelve el resumen del alcance del docente autenticado: las etapas
/// (`preschool` / `primary` / `high_school`) que cubre su
/// `TeacherScope`, y los `course_subjects` que tiene a su disposición
/// con sus lapsos disponibles. Es la pieza que el banner stage-aware y
/// el picker del gradebook consumen.
pub async fn my_scope(state: &AppState, scope: &TeacherScope) -> Result<MyScopeResponse, AppError> {
    let Some(_emp_id) = scope.employee_id else {
        // No es docente: devolvemos respuesta vacía (los chips del
        // dashboard filtran por permisos, así que en la práctica esta
        // rama sólo se ejecuta para el rol `Teacher`).
        return Ok(MyScopeResponse {
            stages: Vec::new(),
            course_subjects: Vec::new(),
        });
    };

    let scope_ids: Vec<Uuid> = scope.read_course_subject_ids().into_iter().collect();
    let course_subjects =
        repositories::list_course_subjects_in_scope(&state.db, &scope_ids).await?;

    let course_ids: Vec<Uuid> = course_subjects.iter().map(|c| c.course_id).collect();
    let subject_ids: Vec<Uuid> = course_subjects.iter().map(|c| c.subject_id).collect();
    let courses = repositories::list_courses_meta_by_ids(&state.db, &course_ids).await?;
    let subjects = repositories::list_subjects_meta_by_ids(&state.db, &subject_ids).await?;

    let course_map: HashMap<Uuid, _> = courses.into_iter().map(|c| (c.id, c)).collect();
    let subject_map: HashMap<Uuid, _> = subjects.into_iter().map(|s| (s.id, s)).collect();

    let academic_level_ids: Vec<Uuid> = course_map
        .values()
        .map(|c| c.academic_level_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let academic_levels =
        repositories::list_academic_levels_meta_by_ids(&state.db, &academic_level_ids).await?;
    let level_map: HashMap<Uuid, _> = academic_levels.into_iter().map(|a| (a.id, a)).collect();

    let stages: Vec<AcademicStage> = course_map
        .values()
        .filter_map(|c| level_map.get(&c.academic_level_id).map(|l| l.stage.clone()))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let mut items: Vec<MyScopeCourseSubject> = Vec::with_capacity(course_subjects.len());
    for cs in &course_subjects {
        let course = course_map.get(&cs.course_id);
        let subject = subject_map.get(&cs.subject_id);
        let level = course.and_then(|c| level_map.get(&c.academic_level_id));
        let Some((course, subject, level)) =
            course.zip(subject).zip(level).map(|((c, s), l)| (c, s, l))
        else {
            continue;
        };
        let terms = repositories::list_terms_for_course_subject(&state.db, cs.id).await?;
        let available_terms: Vec<TermEvalSummary> = terms
            .iter()
            .map(|t| TermEvalSummary {
                id: t.id,
                term_number: t.term_number,
                name: t.name.clone(),
            })
            .collect();
        items.push(MyScopeCourseSubject {
            id: cs.id,
            course_id: cs.course_id,
            course_section: course.section.clone(),
            subject_id: cs.subject_id,
            subject_name: subject.name.clone(),
            grading_scale: grading_scale_to_owned(cs.grading_scale.clone()),
            course_stage: stage_to_str(level.stage.clone()),
            available_terms,
        });
    }

    let stages: Vec<String> = stages.into_iter().map(stage_to_str).collect();

    Ok(MyScopeResponse {
        stages,
        course_subjects: items,
    })
}

fn enrollment_status_to_str(s: crate::entities::sea_orm_active_enums::EnrollmentStatus) -> String {
    use crate::entities::sea_orm_active_enums::EnrollmentStatus;
    match s {
        EnrollmentStatus::Active => "active".to_string(),
        EnrollmentStatus::Withdrawn => "withdrawn".to_string(),
        EnrollmentStatus::Transferred => "transferred".to_string(),
        EnrollmentStatus::Promoted => "promoted".to_string(),
        EnrollmentStatus::Repeating => "repeating".to_string(),
        EnrollmentStatus::Graduated => "graduated".to_string(),
        EnrollmentStatus::Cancelled => "cancelled".to_string(),
    }
}
