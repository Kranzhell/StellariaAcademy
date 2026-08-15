use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::core::authz::{
    CourseManage, CourseRead, CourseSubjectManage, CourseSubjectRead, EnrollmentManage,
    EnrollmentRead, RequirePermission, SubjectManage, SubjectRead, TeacherAssignmentManage,
    TeacherAssignmentRead,
};
use crate::core::errors::AppError;
use crate::core::pagination::Page;
use crate::core::state::AppState;
use crate::modules::enrollments::dto::{
    CourseResponse, CourseSubjectResponse, CreateCourseRequest, CreateCourseSubjectRequest,
    CreateEnrollmentRequest, CreateSubjectRequest, CreateTeacherAssignmentRequest,
    EnrollmentResponse, ListCourseSubjectsQuery, ListCoursesQuery, ListEnrollmentsQuery,
    ListSubjectsQuery, ListTeacherAssignmentsQuery, PatchCourseRequest,
    PatchCourseSubjectRequest, PatchSubjectRequest, PatchTeacherAssignmentRequest,
    SubjectResponse, TeacherAssignmentResponse, UpdateEnrollmentStatusRequest,
};
use crate::modules::enrollments::services;

// ── Subjects ───────────────────────────────────────────────────────────

pub async fn create_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectManage>,
    Json(req): Json<CreateSubjectRequest>,
) -> Result<(StatusCode, Json<SubjectResponse>), AppError> {
    let response = services::create_subject(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_subjects(
    State(state): State<AppState>,
    _: RequirePermission<SubjectRead>,
    Query(query): Query<ListSubjectsQuery>,
) -> Result<Json<Page<SubjectResponse>>, AppError> {
    let response = services::list_subjects(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<SubjectResponse>, AppError> {
    let response = services::get_subject(&state, id).await?;
    Ok(Json(response))
}

pub async fn delete_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_subject(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_subject(
    State(state): State<AppState>,
    _: RequirePermission<SubjectManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<PatchSubjectRequest>,
) -> Result<Json<SubjectResponse>, AppError> {
    let response = services::patch_subject(&state, id, req).await?;
    Ok(Json(response))
}

// ── Courses ────────────────────────────────────────────────────────────

pub async fn create_course(
    State(state): State<AppState>,
    _: RequirePermission<CourseManage>,
    Json(req): Json<CreateCourseRequest>,
) -> Result<(StatusCode, Json<CourseResponse>), AppError> {
    let response = services::create_course(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_courses(
    State(state): State<AppState>,
    _: RequirePermission<CourseRead>,
    Query(query): Query<ListCoursesQuery>,
) -> Result<Json<Page<CourseResponse>>, AppError> {
    let response = services::list_courses(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_course(
    State(state): State<AppState>,
    _: RequirePermission<CourseRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<CourseResponse>, AppError> {
    let response = services::get_course(&state, id).await?;
    Ok(Json(response))
}

pub async fn delete_course(
    State(state): State<AppState>,
    _: RequirePermission<CourseManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_course(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_course(
    State(state): State<AppState>,
    _: RequirePermission<CourseManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<PatchCourseRequest>,
) -> Result<Json<CourseResponse>, AppError> {
    let response = services::patch_course(&state, id, req).await?;
    Ok(Json(response))
}

// ── Course subjects (sub-recurso de /courses/{id}/subjects) ──────────

pub async fn create_course_subject(
    State(state): State<AppState>,
    _: RequirePermission<CourseSubjectManage>,
    Path(course_id): Path<Uuid>,
    Json(req): Json<CreateCourseSubjectRequest>,
) -> Result<(StatusCode, Json<CourseSubjectResponse>), AppError> {
    let response = services::create_course_subject(&state, course_id, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_course_subjects(
    State(state): State<AppState>,
    _: RequirePermission<CourseSubjectRead>,
    Path(course_id): Path<Uuid>,
    Query(query): Query<ListCourseSubjectsQuery>,
) -> Result<Json<Page<CourseSubjectResponse>>, AppError> {
    let response = services::list_course_subjects(&state, course_id, query).await?;
    Ok(Json(response))
}

pub async fn delete_course_subject(
    State(state): State<AppState>,
    _: RequirePermission<CourseSubjectManage>,
    Path((course_id, subject_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    services::delete_course_subject(&state, course_id, subject_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_course_subject(
    State(state): State<AppState>,
    _: RequirePermission<CourseSubjectManage>,
    Path((course_id, subject_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PatchCourseSubjectRequest>,
) -> Result<Json<CourseSubjectResponse>, AppError> {
    let response = services::patch_course_subject(&state, course_id, subject_id, req).await?;
    Ok(Json(response))
}

// ── Teacher assignments ────────────────────────────────────────────────

pub async fn create_teacher_assignment(
    State(state): State<AppState>,
    _: RequirePermission<TeacherAssignmentManage>,
    Json(req): Json<CreateTeacherAssignmentRequest>,
) -> Result<(StatusCode, Json<TeacherAssignmentResponse>), AppError> {
    let response = services::create_teacher_assignment(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_teacher_assignments(
    State(state): State<AppState>,
    _: RequirePermission<TeacherAssignmentRead>,
    Query(query): Query<ListTeacherAssignmentsQuery>,
) -> Result<Json<Page<TeacherAssignmentResponse>>, AppError> {
    let response = services::list_teacher_assignments(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_teacher_assignment(
    State(state): State<AppState>,
    _: RequirePermission<TeacherAssignmentRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<TeacherAssignmentResponse>, AppError> {
    let response = services::get_teacher_assignment(&state, id).await?;
    Ok(Json(response))
}

pub async fn delete_teacher_assignment(
    State(state): State<AppState>,
    _: RequirePermission<TeacherAssignmentManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_teacher_assignment(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_teacher_assignment(
    State(state): State<AppState>,
    _: RequirePermission<TeacherAssignmentManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<PatchTeacherAssignmentRequest>,
) -> Result<Json<TeacherAssignmentResponse>, AppError> {
    let response = services::patch_teacher_assignment(&state, id, req).await?;
    Ok(Json(response))
}

// ── Enrollments ────────────────────────────────────────────────────────

pub async fn create_enrollment(
    State(state): State<AppState>,
    _: RequirePermission<EnrollmentManage>,
    Json(req): Json<CreateEnrollmentRequest>,
) -> Result<(StatusCode, Json<EnrollmentResponse>), AppError> {
    let response = services::create_enrollment(&state, req).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn list_enrollments(
    State(state): State<AppState>,
    _: RequirePermission<EnrollmentRead>,
    Query(query): Query<ListEnrollmentsQuery>,
) -> Result<Json<Page<EnrollmentResponse>>, AppError> {
    let response = services::list_enrollments(&state, query).await?;
    Ok(Json(response))
}

pub async fn get_enrollment(
    State(state): State<AppState>,
    _: RequirePermission<EnrollmentRead>,
    Path(id): Path<Uuid>,
) -> Result<Json<EnrollmentResponse>, AppError> {
    let response = services::get_enrollment(&state, id).await?;
    Ok(Json(response))
}

pub async fn patch_enrollment(
    State(state): State<AppState>,
    _: RequirePermission<EnrollmentManage>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEnrollmentStatusRequest>,
) -> Result<Json<EnrollmentResponse>, AppError> {
    let response = services::patch_enrollment(&state, id, req).await?;
    Ok(Json(response))
}

pub async fn delete_enrollment(
    State(state): State<AppState>,
    _: RequirePermission<EnrollmentManage>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::delete_enrollment(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
