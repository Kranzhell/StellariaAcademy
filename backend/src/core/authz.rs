use axum::{extract::FromRequestParts, http::request::Parts};

use crate::core::errors::AppError;
use crate::core::extraction::AuthUser;
use crate::core::state::AppState;

/// Rol derivado de `employees.employee_type` e incrustado en el JWT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Director,
    Coordinator,
    Administrative,
    Teacher,
}

impl Role {
    /// Convierte el claim `role` del JWT en un `Role` conocido.
    pub fn from_claim(claim: &str) -> Result<Self, AppError> {
        match claim {
            "director" => Ok(Self::Director),
            "coordinator" => Ok(Self::Coordinator),
            "administrative" => Ok(Self::Administrative),
            "teacher" => Ok(Self::Teacher),
            _ => Err(AppError::Forbidden),
        }
    }

    /// Devuelve el texto del claim que se incrusta en el JWT.
    pub fn as_claim(&self) -> &'static str {
        match self {
            Self::Director => "director",
            Self::Coordinator => "coordinator",
            Self::Administrative => "administrative",
            Self::Teacher => "teacher",
        }
    }

    /// Indica si el rol dispone de un permiso dado.
    pub fn has_permission(&self, perm: Permission) -> bool {
        match self {
            Self::Director | Self::Coordinator => matches!(
                perm,
                Permission::AcademicCalendarManage
                    | Permission::AcademicCalendarRead
                    | Permission::PersonManage
                    | Permission::PersonRead
                    | Permission::EmployeeManage
                    | Permission::EmployeeRead
                    | Permission::StudentManage
                    | Permission::StudentRead
                    | Permission::GuardianManage
                    | Permission::GuardianRead
                    | Permission::SubjectManage
                    | Permission::SubjectRead
                    | Permission::CourseManage
                    | Permission::CourseRead
                    | Permission::CourseSubjectManage
                    | Permission::CourseSubjectRead
                    | Permission::TeacherAssignmentManage
                    | Permission::TeacherAssignmentRead
                    | Permission::EnrollmentManage
                    | Permission::EnrollmentRead
                    | Permission::ClassroomManage
                    | Permission::ClassroomRead
                    | Permission::ScheduleManage
                    | Permission::ScheduleRead
                    | Permission::EvaluationManage
                    | Permission::EvaluationRead
                    | Permission::GradeManage
                    | Permission::GradeRead
                    | Permission::UserManage
                    | Permission::UserRead
            ),
            Self::Administrative => matches!(
                perm,
                Permission::AcademicCalendarRead
                    | Permission::PersonRead
                    | Permission::EmployeeRead
                    | Permission::StudentManage
                    | Permission::StudentRead
                    | Permission::GuardianManage
                    | Permission::GuardianRead
                    | Permission::SubjectRead
                    | Permission::CourseRead
                    | Permission::CourseSubjectRead
                    | Permission::TeacherAssignmentRead
                    | Permission::EnrollmentManage
                    | Permission::EnrollmentRead
                    | Permission::ClassroomRead
                    | Permission::ScheduleRead
                    | Permission::EvaluationRead
                    | Permission::GradeRead
            ),
            Self::Teacher => matches!(
                perm,
                Permission::AcademicCalendarRead
                    | Permission::PersonRead
                    | Permission::StudentRead
                    | Permission::GuardianRead
                    | Permission::SubjectRead
                    | Permission::CourseRead
                    | Permission::CourseSubjectRead
                    | Permission::TeacherAssignmentRead
                    | Permission::EnrollmentRead
                    | Permission::ScheduleRead
                    | Permission::ClassroomRead
                    | Permission::EvaluationRead
                    | Permission::EvaluationManage
                    | Permission::GradeRead
                    | Permission::GradeManage
            ),
        }
    }
}

/// Permisos aplicados por los extractores `RequirePermission`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    AcademicCalendarManage,
    AcademicCalendarRead,
    PersonManage,
    PersonRead,
    EmployeeManage,
    EmployeeRead,
    StudentManage,
    StudentRead,
    GuardianManage,
    GuardianRead,
    SubjectManage,
    SubjectRead,
    CourseManage,
    CourseRead,
    CourseSubjectManage,
    CourseSubjectRead,
    TeacherAssignmentManage,
    TeacherAssignmentRead,
    EnrollmentManage,
    EnrollmentRead,
    ClassroomManage,
    ClassroomRead,
    ScheduleManage,
    ScheduleRead,
    EvaluationManage,
    EvaluationRead,
    GradeManage,
    GradeRead,
    UserManage,
    UserRead,
}

/// Trait marcador para un permiso concreto, usado por `RequirePermission`.
pub trait PermissionMarker: Send + Sync + 'static {
    const PERMISSION: Permission;
}

pub struct AcademicCalendarManage;
impl PermissionMarker for AcademicCalendarManage {
    const PERMISSION: Permission = Permission::AcademicCalendarManage;
}

pub struct AcademicCalendarRead;
impl PermissionMarker for AcademicCalendarRead {
    const PERMISSION: Permission = Permission::AcademicCalendarRead;
}

pub struct PersonManage;
impl PermissionMarker for PersonManage {
    const PERMISSION: Permission = Permission::PersonManage;
}

pub struct PersonRead;
impl PermissionMarker for PersonRead {
    const PERMISSION: Permission = Permission::PersonRead;
}

pub struct EmployeeManage;
impl PermissionMarker for EmployeeManage {
    const PERMISSION: Permission = Permission::EmployeeManage;
}

pub struct EmployeeRead;
impl PermissionMarker for EmployeeRead {
    const PERMISSION: Permission = Permission::EmployeeRead;
}

pub struct StudentManage;
impl PermissionMarker for StudentManage {
    const PERMISSION: Permission = Permission::StudentManage;
}

pub struct StudentRead;
impl PermissionMarker for StudentRead {
    const PERMISSION: Permission = Permission::StudentRead;
}

pub struct GuardianManage;
impl PermissionMarker for GuardianManage {
    const PERMISSION: Permission = Permission::GuardianManage;
}

pub struct GuardianRead;
impl PermissionMarker for GuardianRead {
    const PERMISSION: Permission = Permission::GuardianRead;
}

pub struct SubjectManage;
impl PermissionMarker for SubjectManage {
    const PERMISSION: Permission = Permission::SubjectManage;
}

pub struct SubjectRead;
impl PermissionMarker for SubjectRead {
    const PERMISSION: Permission = Permission::SubjectRead;
}

pub struct CourseManage;
impl PermissionMarker for CourseManage {
    const PERMISSION: Permission = Permission::CourseManage;
}

pub struct CourseRead;
impl PermissionMarker for CourseRead {
    const PERMISSION: Permission = Permission::CourseRead;
}

pub struct CourseSubjectManage;
impl PermissionMarker for CourseSubjectManage {
    const PERMISSION: Permission = Permission::CourseSubjectManage;
}

pub struct CourseSubjectRead;
impl PermissionMarker for CourseSubjectRead {
    const PERMISSION: Permission = Permission::CourseSubjectRead;
}

pub struct TeacherAssignmentManage;
impl PermissionMarker for TeacherAssignmentManage {
    const PERMISSION: Permission = Permission::TeacherAssignmentManage;
}

pub struct TeacherAssignmentRead;
impl PermissionMarker for TeacherAssignmentRead {
    const PERMISSION: Permission = Permission::TeacherAssignmentRead;
}

pub struct EnrollmentManage;
impl PermissionMarker for EnrollmentManage {
    const PERMISSION: Permission = Permission::EnrollmentManage;
}

pub struct EnrollmentRead;
impl PermissionMarker for EnrollmentRead {
    const PERMISSION: Permission = Permission::EnrollmentRead;
}

pub struct ClassroomManage;
impl PermissionMarker for ClassroomManage {
    const PERMISSION: Permission = Permission::ClassroomManage;
}

pub struct ClassroomRead;
impl PermissionMarker for ClassroomRead {
    const PERMISSION: Permission = Permission::ClassroomRead;
}

pub struct ScheduleManage;
impl PermissionMarker for ScheduleManage {
    const PERMISSION: Permission = Permission::ScheduleManage;
}

pub struct ScheduleRead;
impl PermissionMarker for ScheduleRead {
    const PERMISSION: Permission = Permission::ScheduleRead;
}

pub struct EvaluationManage;
impl PermissionMarker for EvaluationManage {
    const PERMISSION: Permission = Permission::EvaluationManage;
}

pub struct EvaluationRead;
impl PermissionMarker for EvaluationRead {
    const PERMISSION: Permission = Permission::EvaluationRead;
}

pub struct GradeManage;
impl PermissionMarker for GradeManage {
    const PERMISSION: Permission = Permission::GradeManage;
}

pub struct GradeRead;
impl PermissionMarker for GradeRead {
    const PERMISSION: Permission = Permission::GradeRead;
}

pub struct UserManage;
impl PermissionMarker for UserManage {
    const PERMISSION: Permission = Permission::UserManage;
}

pub struct UserRead;
impl PermissionMarker for UserRead {
    const PERMISSION: Permission = Permission::UserRead;
}

/// Extractor que exige que el usuario autenticado disponga de un permiso.
///
/// Se usa como parámetro de handler con un tipo marcador:
///
/// ```ignore
/// async fn handler(
///     _: RequirePermission<AcademicCalendarManage>,
/// ) -> Result<Json<...>, AppError> { ... }
/// ```
pub struct RequirePermission<P: PermissionMarker>(pub std::marker::PhantomData<P>);

impl<P: PermissionMarker> FromRequestParts<AppState> for RequirePermission<P> {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_user = AuthUser::from_request_parts(parts, state).await?;
        let role = Role::from_claim(&auth_user.role)?;
        if role.has_permission(P::PERMISSION) {
            Ok(Self(std::marker::PhantomData))
        } else {
            Err(AppError::Forbidden)
        }
    }
}
