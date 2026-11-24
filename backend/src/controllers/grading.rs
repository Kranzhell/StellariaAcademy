//! Controladores de calificaciones: HTTP fino.
//!
//! Extracción, validación de forma, resolución del alcance (`GradingAccess`),
//! invocación al servicio de dominio y mapeo de respuesta. Los permisos de
//! lectura/escritura de grading los aporta RBAC; el recorte por materia lo
//! aplica el servicio con `TeacherScope`.

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    core::authz::{
        AnnualResultManage, EvaluationManage, EvaluationRead, GradeManage, GradeRead,
        RequirePermission, Role,
    },
    errors,
    models::_entities::sea_orm_active_enums::GradingRegimeType,
    services::{
        grading::{
            access::GradingAccess, annual, audit_summary, evaluations, gradebook, grades,
            load_course_subject_context, remediation, report_card, report_pdf, scope, term_results,
        },
        teaching::teacher_scope::{self, TeacherScope},
    },
    views::grading::{
        AuditSummaryQuery, CalculateTermResultsRequest, CreateEvaluationRequest, GradeRequest,
        GradebookQuery, ListAnnualResultsQuery, ListEvaluationsQuery, ListGradesQuery,
        ListTermResultsQuery, RemediationRequest, ReportCardPdfQuery, UpdateEvaluationRequest,
        VoidGradeRequest,
    },
};

/// Resuelve el alcance de grading del solicitante una sola vez por petición.
async fn access_for(ctx: &AppContext, user: &CurrentUser) -> Result<GradingAccess> {
    let user_id = Some(user.0.sub);
    let employee_id = user.0.employee_id;
    match Role::from_claim(&user.0.role) {
        Some(Role::Director | Role::Coordinator) => Ok(GradingAccess::full(user_id, employee_id)),
        Some(Role::Administrative) => Ok(GradingAccess::read_only(user_id, employee_id)),
        Some(Role::Teacher) => {
            let scope = match employee_id {
                Some(employee_id) => teacher_scope::resolve(ctx, employee_id).await?,
                None => TeacherScope::empty(),
            };
            Ok(GradingAccess::teacher(user_id, employee_id, scope))
        }
        None => Err(errors::forbidden()),
    }
}

/// Resuelve el alcance de docente (asignaciones y secciones guiadas) para los
/// endpoints que exponen `can_write` por materia (`my-scope`, `gradebook`).
async fn actor_scope(ctx: &AppContext, user: &CurrentUser) -> Result<TeacherScope> {
    match user.0.employee_id {
        Some(employee_id) => teacher_scope::resolve(ctx, employee_id).await,
        None => Ok(TeacherScope::empty()),
    }
}

// ── Evaluaciones ───────────────────────────────────────────────────────────

#[debug_handler]
async fn create_evaluation(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationManage>,
    Json(req): Json<CreateEvaluationRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::render()
        .status(StatusCode::CREATED)
        .json(evaluations::create(&ctx, course_subject_id, &req, &access).await?)
}

#[debug_handler]
async fn list_evaluations(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    Query(query): Query<ListEvaluationsQuery>,
    user: CurrentUser,
    _: RequirePermission<EvaluationRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(evaluations::list(&ctx, course_subject_id, &query, &access).await?)
}

#[debug_handler]
async fn get_evaluation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(evaluations::get(&ctx, id, &access).await?)
}

#[debug_handler]
async fn update_evaluation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationManage>,
    Json(req): Json<UpdateEvaluationRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::json(evaluations::update(&ctx, id, &req, &access).await?)
}

#[debug_handler]
async fn delete_evaluation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EvaluationManage>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    evaluations::delete(&ctx, id, &access).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Notas ──────────────────────────────────────────────────────────────────

#[debug_handler]
async fn list_evaluation_grades(
    State(ctx): State<AppContext>,
    Path(evaluation_id): Path<Uuid>,
    Query(query): Query<ListGradesQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(grades::list_for_evaluation(&ctx, evaluation_id, &query, &access).await?)
}

#[debug_handler]
async fn upsert_grade(
    State(ctx): State<AppContext>,
    Path((evaluation_id, enrollment_id)): Path<(Uuid, Uuid)>,
    user: CurrentUser,
    _: RequirePermission<GradeManage>,
    Json(req): Json<GradeRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::json(grades::upsert(&ctx, evaluation_id, enrollment_id, &req, &access).await?)
}

#[debug_handler]
async fn void_grade(
    State(ctx): State<AppContext>,
    Path((evaluation_id, enrollment_id)): Path<(Uuid, Uuid)>,
    user: CurrentUser,
    _: RequirePermission<GradeManage>,
    Json(req): Json<VoidGradeRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::json(grades::void(&ctx, evaluation_id, enrollment_id, &req, &access).await?)
}

#[debug_handler]
async fn list_course_subject_grades(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    Query(query): Query<ListGradesQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(grades::list_for_course_subject(&ctx, course_subject_id, &query, &access).await?)
}

#[debug_handler]
async fn get_grade(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(grades::get(&ctx, id, &access).await?)
}

// ── Resultados de lapso ────────────────────────────────────────────────────

#[debug_handler]
async fn calculate_term_results(
    State(ctx): State<AppContext>,
    Path((course_subject_id, term_id)): Path<(Uuid, Uuid)>,
    user: CurrentUser,
    Json(req): Json<CalculateTermResultsRequest>,
) -> Result<Response> {
    // Puerta manual: Dirección/Coordinación consolidan (TermResultManage),
    // Administración solo audita (403) y el docente conserva **únicamente** el
    // cierre descriptivo de Preescolar de su alcance (`submitDescriptive`).
    let role = Role::from_claim(&user.0.role).ok_or_else(errors::forbidden)?;
    match role {
        Role::Director | Role::Coordinator => {}
        Role::Administrative => return Err(errors::forbidden()),
        Role::Teacher => {
            let context = load_course_subject_context(&ctx.db, course_subject_id).await?;
            if context.level.grading_regime != GradingRegimeType::Descriptive {
                return Err(errors::forbidden());
            }
        }
    }
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::json(term_results::calculate(&ctx, course_subject_id, term_id, &req, &access).await?)
}

#[debug_handler]
async fn list_term_results(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    Query(query): Query<ListTermResultsQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(term_results::list(&ctx, course_subject_id, &query, &access).await?)
}

#[debug_handler]
async fn get_term_result(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(term_results::get(&ctx, id, &access).await?)
}

// ── Resultados anuales y reparación ────────────────────────────────────────

#[debug_handler]
async fn calculate_annual_results(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<AnnualResultManage>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(annual::calculate(&ctx, course_subject_id, &access).await?)
}

#[debug_handler]
async fn list_annual_results(
    State(ctx): State<AppContext>,
    Path(course_subject_id): Path<Uuid>,
    Query(query): Query<ListAnnualResultsQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(annual::list(&ctx, course_subject_id, &query, &access).await?)
}

#[debug_handler]
async fn get_annual_result(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(annual::get(&ctx, id, &access).await?)
}

#[debug_handler]
async fn apply_remediation(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<AnnualResultManage>,
    Json(req): Json<RemediationRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let access = access_for(&ctx, &user).await?;
    format::json(remediation::apply(&ctx, id, &req, &access).await?)
}

// ── Boletín, gradebook y alcance ───────────────────────────────────────────

#[debug_handler]
async fn get_report_card(
    State(ctx): State<AppContext>,
    Path(enrollment_id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    format::json(report_card::get(&ctx, enrollment_id, &access).await?)
}

#[debug_handler]
async fn get_report_card_pdf(
    State(ctx): State<AppContext>,
    Path(enrollment_id): Path<Uuid>,
    Query(query): Query<ReportCardPdfQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    pdf_response(report_pdf::enrollment_pdf(&ctx, enrollment_id, query.term_id, &access).await?)
}

#[debug_handler]
async fn get_course_report_cards_pdf(
    State(ctx): State<AppContext>,
    Path(course_id): Path<Uuid>,
    Query(query): Query<ReportCardPdfQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    pdf_response(report_pdf::course_pdf(&ctx, course_id, query.term_id, &access).await?)
}

fn pdf_response(file: report_pdf::PdfFile) -> Result<Response> {
    format::render()
        .header(
            "Content-Disposition",
            format!("attachment; filename=\"{}\"", file.filename),
        )
        .response()
        .header("Content-Type", "application/pdf")
        .body(Body::from(file.bytes))
        .map_err(Into::into)
}

#[debug_handler]
async fn get_gradebook(
    State(ctx): State<AppContext>,
    Query(query): Query<GradebookQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    let scope = actor_scope(&ctx, &user).await?;
    format::json(gradebook::get(&ctx, &query, &access, &scope).await?)
}

#[debug_handler]
async fn get_my_scope(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let access = access_for(&ctx, &user).await?;
    let scope = actor_scope(&ctx, &user).await?;
    format::json(scope::my_scope(&ctx, &access, &scope, user.0.employee_id).await?)
}

/// Resumen agregado para auditoría de notas: solo roles de oficina.
#[debug_handler]
async fn get_audit_summary(
    State(ctx): State<AppContext>,
    Query(query): Query<AuditSummaryQuery>,
    user: CurrentUser,
    _: RequirePermission<GradeRead>,
) -> Result<Response> {
    let role = Role::from_claim(&user.0.role).ok_or_else(errors::forbidden)?;
    if matches!(role, Role::Teacher) {
        return Err(errors::forbidden());
    }
    format::json(audit_summary::get(&ctx, &query).await?)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/grading/audit-summary", get(get_audit_summary))
        .add(
            "/course-subjects/{course_subject_id}/evaluations",
            get(list_evaluations).post(create_evaluation),
        )
        .add(
            "/evaluations/{id}",
            get(get_evaluation)
                .patch(update_evaluation)
                .delete(delete_evaluation),
        )
        .add("/evaluations/{id}/grades", get(list_evaluation_grades))
        .add(
            "/evaluations/{id}/grades/{enrollment_id}",
            put(upsert_grade),
        )
        .add(
            "/evaluations/{id}/grades/{enrollment_id}/void",
            post(void_grade),
        )
        .add(
            "/course-subjects/{course_subject_id}/grades",
            get(list_course_subject_grades),
        )
        .add("/grades/{id}", get(get_grade))
        .add(
            "/course-subjects/{course_subject_id}/terms/{term_id}/results/calculate",
            post(calculate_term_results),
        )
        .add(
            "/course-subjects/{course_subject_id}/term-results",
            get(list_term_results),
        )
        .add("/term-results/{id}", get(get_term_result))
        .add(
            "/course-subjects/{course_subject_id}/annual-result/calculate",
            post(calculate_annual_results),
        )
        .add(
            "/course-subjects/{course_subject_id}/annual-results",
            get(list_annual_results),
        )
        .add("/annual-results/{id}", get(get_annual_result))
        .add("/annual-results/{id}/remediation", post(apply_remediation))
        .add(
            "/enrollments/{enrollment_id}/report-card",
            get(get_report_card),
        )
        .add(
            "/enrollments/{enrollment_id}/report-card/pdf",
            get(get_report_card_pdf),
        )
        .add(
            "/courses/{course_id}/report-cards/pdf",
            get(get_course_report_cards_pdf),
        )
        .add("/gradebook", get(get_gradebook))
        .add("/my-scope", get(get_my_scope))
}
