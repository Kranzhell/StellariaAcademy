//! Controladores de matrículas: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `*Read` para lectura y `*Manage` para escritura.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::{model::query::PaginationQuery, prelude::*};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    core::authz::{
        CourseManage, CourseRead, CourseSubjectManage, CourseSubjectRead, EmployeeRead,
        EnrollmentManage, EnrollmentRead, RequirePermission, Role, SubjectManage, SubjectRead,
        TeacherAssignmentManage, TeacherAssignmentRead,
    },
    errors,
    services::{
        audit::AuditActor,
        enrollments::{
            course_subjects, courses, enrollments, promotion, section_change, specialists,
            subjects, teacher_assignments,
        },
        teaching::teacher_scope,
    },
    views::enrollments::{
        AvailableTeachersQuery, ChangeSectionRequest, CreateCourseRequest,
        CreateCourseSubjectRequest, CreateEnrollmentRequest, CreateSpecialistAssignmentRequest,
        CreateSubjectRequest, CreateTeacherAssignmentRequest, DeleteSpecialistAssignmentQuery,
        ListCoursesQuery, ListEnrollmentsQuery, ListSpecialistAssignmentsQuery, ListSubjectsQuery,
        ListTeacherAssignmentsQuery, PromoteBatchRequest, UpdateCourseRequest,
        UpdateCourseSubjectRequest, UpdateEnrollmentRequest, UpdateSubjectRequest,
        UpdateTeacherAssignmentRequest,
    },
};

// ── Subjects ───────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_subject(
    State(ctx): State<AppContext>,
    _: RequirePermission<SubjectManage>,
    Json(req): Json<CreateSubjectRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(subjects::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_subjects(
    State(ctx): State<AppContext>,
    Query(query): Query<ListSubjectsQuery>,
    _: RequirePermission<SubjectRead>,
) -> Result<Response> {
    format::json(subjects::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_subject(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<SubjectRead>,
) -> Result<Response> {
    format::json(subjects::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_subject(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<SubjectManage>,
    Json(req): Json<UpdateSubjectRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(subjects::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_subject(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<SubjectManage>,
) -> Result<Response> {
    subjects::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Courses ────────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_course(
    State(ctx): State<AppContext>,
    _: RequirePermission<CourseManage>,
    Json(req): Json<CreateCourseRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(courses::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_courses(
    State(ctx): State<AppContext>,
    Query(query): Query<ListCoursesQuery>,
    user: CurrentUser,
    _: RequirePermission<CourseRead>,
) -> Result<Response> {
    // El docente nunca ve cursos ajenos: el recorte se hace en SQL con su
    // alcance (equipo de aula + cursos donde imparte una materia asignada).
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(courses::list(&ctx, &query, visible.as_deref()).await?)
}

/// Cursos visibles para el llamante; `None` para roles globales (sin recorte).
pub(crate) async fn teacher_visible_courses(
    ctx: &AppContext,
    user: &CurrentUser,
) -> Result<Option<Vec<Uuid>>> {
    if Role::from_claim(&user.0.role) != Some(Role::Teacher) {
        return Ok(None);
    }
    let Some(employee_id) = user.0.employee_id else {
        return Ok(Some(Vec::new()));
    };
    Ok(Some(
        teacher_scope::resolve(ctx, employee_id)
            .await?
            .visible_course_ids(),
    ))
}

#[debug_handler]
async fn get_course(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<CourseRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(courses::get(&ctx, id, visible.as_deref()).await?)
}

#[debug_handler]
async fn update_course(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<CourseManage>,
    Json(req): Json<UpdateCourseRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(courses::update(&ctx, id, &req, &actor).await?)
}

#[debug_handler]
async fn delete_course(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<CourseManage>,
) -> Result<Response> {
    courses::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Course subjects ────────────────────────────────────────────────────────

#[debug_handler]
async fn create_course_subject(
    State(ctx): State<AppContext>,
    Path(course_id): Path<Uuid>,
    _: RequirePermission<CourseSubjectManage>,
    Json(req): Json<CreateCourseSubjectRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(course_subjects::create(&ctx, course_id, &req).await?)
}

#[debug_handler]
async fn list_course_subjects(
    State(ctx): State<AppContext>,
    Path(course_id): Path<Uuid>,
    Query(pagination): Query<PaginationQuery>,
    user: CurrentUser,
    _: RequirePermission<CourseSubjectRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(course_subjects::list(&ctx, course_id, &pagination, visible.as_deref()).await?)
}

#[debug_handler]
async fn get_course_subject(
    State(ctx): State<AppContext>,
    Path((course_id, course_subject_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<CourseSubjectRead>,
) -> Result<Response> {
    format::json(course_subjects::get(&ctx, course_id, course_subject_id).await?)
}

#[debug_handler]
async fn update_course_subject(
    State(ctx): State<AppContext>,
    Path((course_id, course_subject_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<CourseSubjectManage>,
    Json(req): Json<UpdateCourseSubjectRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(course_subjects::update(&ctx, course_id, course_subject_id, &req).await?)
}

#[debug_handler]
async fn delete_course_subject(
    State(ctx): State<AppContext>,
    Path((course_id, course_subject_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<CourseSubjectManage>,
) -> Result<Response> {
    course_subjects::delete(&ctx, course_id, course_subject_id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Teacher assignments ────────────────────────────────────────────────────

#[debug_handler]
async fn create_teacher_assignment(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<TeacherAssignmentManage>,
    Json(req): Json<CreateTeacherAssignmentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::render()
        .status(StatusCode::CREATED)
        .json(teacher_assignments::create(&ctx, &req, &actor).await?)
}

#[debug_handler]
async fn list_teacher_assignments(
    State(ctx): State<AppContext>,
    Query(query): Query<ListTeacherAssignmentsQuery>,
    _: RequirePermission<TeacherAssignmentRead>,
) -> Result<Response> {
    format::json(teacher_assignments::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_teacher_assignment(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<TeacherAssignmentRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(teacher_assignments::get(&ctx, id, visible.as_deref()).await?)
}

#[debug_handler]
async fn update_teacher_assignment(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<TeacherAssignmentManage>,
    Json(req): Json<UpdateTeacherAssignmentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(teacher_assignments::update(&ctx, id, &req, &actor).await?)
}

#[debug_handler]
async fn delete_teacher_assignment(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<TeacherAssignmentManage>,
) -> Result<Response> {
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    teacher_assignments::delete(&ctx, id, &actor).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Specialist assignments (especialista del año) ──────────────────────────

#[debug_handler]
async fn create_specialist_assignment(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<TeacherAssignmentManage>,
    Json(req): Json<CreateSpecialistAssignmentRequest>,
) -> Result<Response> {
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::render()
        .status(StatusCode::CREATED)
        .json(specialists::create_specialist_assignment(&ctx, &req, &actor).await?)
}

#[debug_handler]
async fn list_specialist_assignments(
    State(ctx): State<AppContext>,
    Query(query): Query<ListSpecialistAssignmentsQuery>,
    _: RequirePermission<TeacherAssignmentRead>,
) -> Result<Response> {
    format::json(specialists::list_specialist_assignments(&ctx, &query).await?)
}

#[debug_handler]
async fn delete_specialist_assignment(
    State(ctx): State<AppContext>,
    Query(query): Query<DeleteSpecialistAssignmentQuery>,
    user: CurrentUser,
    _: RequirePermission<TeacherAssignmentManage>,
) -> Result<Response> {
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    specialists::delete_specialist_assignment(&ctx, &query, &actor).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

#[debug_handler]
async fn available_teachers(
    State(ctx): State<AppContext>,
    Query(query): Query<AvailableTeachersQuery>,
    _: RequirePermission<TeacherAssignmentRead>,
    // El selector de equipo de aula/especialistas es administrativo: el docente
    // no elige compañeros desde su panel.
    _: RequirePermission<EmployeeRead>,
) -> Result<Response> {
    format::json(specialists::available_teachers(&ctx, &query).await?)
}

// ── Enrollments ────────────────────────────────────────────────────────────
#[debug_handler]
async fn create_enrollment(
    State(ctx): State<AppContext>,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<CreateEnrollmentRequest>,
) -> Result<Response> {
    format::render()
        .status(StatusCode::CREATED)
        .json(enrollments::create(&ctx, &req).await?)
}

/// Promoción en lote de una sección cerrada a un curso del año siguiente.
#[debug_handler]
async fn promote_batch(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<PromoteBatchRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(promotion::promote_batch(&ctx, &req, &actor).await?)
}

#[debug_handler]
async fn list_enrollments(
    State(ctx): State<AppContext>,
    Query(query): Query<ListEnrollmentsQuery>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(enrollments::list(&ctx, &query, visible.as_deref()).await?)
}

#[debug_handler]
async fn get_enrollment(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(enrollments::get(&ctx, id, visible.as_deref()).await?)
}

#[debug_handler]
async fn update_enrollment(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<UpdateEnrollmentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(enrollments::update(&ctx, id, &req, &actor).await?)
}

/// Mueve una matrícula a otra sección del mismo nivel y año (ADR-0027).
#[debug_handler]
async fn change_section(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<ChangeSectionRequest>,
) -> Result<Response> {
    let actor = AuditActor::new(Some(user.0.sub), user.0.employee_id);
    format::json(section_change::change_section(&ctx, id, &req, &actor).await?)
}

#[debug_handler]
async fn delete_enrollment(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EnrollmentManage>,
) -> Result<Response> {
    enrollments::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/subjects", get(list_subjects).post(create_subject))
        .add(
            "/subjects/{id}",
            get(get_subject)
                .patch(update_subject)
                .delete(delete_subject),
        )
        .add("/courses", get(list_courses).post(create_course))
        .add(
            "/courses/{id}",
            get(get_course).patch(update_course).delete(delete_course),
        )
        .add(
            "/courses/{course_id}/subjects",
            get(list_course_subjects).post(create_course_subject),
        )
        .add(
            "/courses/{course_id}/subjects/{course_subject_id}",
            get(get_course_subject)
                .patch(update_course_subject)
                .delete(delete_course_subject),
        )
        .add(
            "/teacher-assignments",
            get(list_teacher_assignments).post(create_teacher_assignment),
        )
        .add(
            "/teacher-assignments/{id}",
            get(get_teacher_assignment)
                .patch(update_teacher_assignment)
                .delete(delete_teacher_assignment),
        )
        .add(
            "/specialist-assignments",
            get(list_specialist_assignments)
                .post(create_specialist_assignment)
                .delete(delete_specialist_assignment),
        )
        .add(
            "/specialist-assignments/available-teachers",
            get(available_teachers),
        )
        .add(
            "/enrollments",
            get(list_enrollments).post(create_enrollment),
        )
        // Ruta estática antes de `/enrollments/{id}` para que el segmento
        // `promote-batch` no se interprete como un UUID.
        .add("/enrollments/promote-batch", post(promote_batch))
        .add("/enrollments/{id}/section", patch(change_section))
        .add(
            "/enrollments/{id}",
            get(get_enrollment)
                .patch(update_enrollment)
                .delete(delete_enrollment),
        )
}
