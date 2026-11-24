//! RBAC: roles, permisos y extractor `RequirePermission`.
//!
//! La matriz replica la del backend legacy (`backend/src/core/authz.rs`) y es
//! la autoridad del sistema. El frontend mantiene un espejo en
//! `frontend/src/app/core/auth/permissions.ts`.
//!
//! Roles (derivados de `employees.employee_type` en el claim `role`):
//! - `director` y `coordinator`: todo salvo la identidad del plantel y la
//!   escritura de evaluaciones/notas (exclusiva de docentes); conservan la
//!   consolidación oficial de resultados.
//! - `administrative`: lectura general y gestión de estudiantes, representantes
//!   e inscripciones; audita notas pero no consolida resultados.
//! - `teacher`: lectura general, evaluaciones/calificaciones y el cierre
//!   descriptivo de Preescolar de su alcance.

use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use loco_rs::prelude::*;

use crate::auth::CurrentUser;
use crate::errors;

/// Rol RBAC incrustado en el claim `role` del JWT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Director,
    Coordinator,
    Administrative,
    Teacher,
}

impl Role {
    /// Convierte el claim `role` del JWT en un `Role` conocido.
    #[must_use]
    pub fn from_claim(claim: &str) -> Option<Self> {
        match claim {
            "director" => Some(Self::Director),
            "coordinator" => Some(Self::Coordinator),
            "administrative" => Some(Self::Administrative),
            "teacher" => Some(Self::Teacher),
            _ => None,
        }
    }

    /// Texto del claim que se incrusta en el JWT.
    #[must_use]
    pub fn as_claim(&self) -> &'static str {
        match self {
            Self::Director => "director",
            Self::Coordinator => "coordinator",
            Self::Administrative => "administrative",
            Self::Teacher => "teacher",
        }
    }

    /// Indica si el rol dispone de un permiso dado.
    #[must_use]
    pub fn has_permission(&self, perm: Permission) -> bool {
        match self {
            // Dirección delega la escritura de evaluaciones/notas en el docente
            // asignado, pero conserva la consolidación oficial.
            Self::Director => {
                !matches!(perm, Permission::EvaluationManage | Permission::GradeManage)
            }
            // Coordinación es "Director 2": misma matriz salvo la identidad
            // del plantel, exclusiva de Dirección (Etapa 12).
            Self::Coordinator => !matches!(
                perm,
                Permission::SchoolProfileManage
                    | Permission::EvaluationManage
                    | Permission::GradeManage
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
    TermResultManage,
    AnnualResultManage,
    UserManage,
    UserRead,
    SchoolProfileManage,
}

/// Trait marcador para un permiso concreto, usado por `RequirePermission`.
pub trait PermissionMarker: Send + Sync + 'static {
    const PERMISSION: Permission;
}

macro_rules! permission_markers {
    ($($name:ident),+ $(,)?) => {
        $(
            /// Tipo marcador del permiso homónimo.
            pub struct $name;

            impl PermissionMarker for $name {
                const PERMISSION: Permission = Permission::$name;
            }
        )+
    };
}

permission_markers!(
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
    TermResultManage,
    AnnualResultManage,
    UserManage,
    UserRead,
    SchoolProfileManage,
);

/// Extractor que exige que el usuario autenticado disponga de un permiso.
///
/// Se usa como parámetro de handler con un tipo marcador:
///
/// ```ignore
/// async fn handler(
///     _: RequirePermission<AcademicCalendarManage>,
/// ) -> Result<Response> { ... }
/// ```
///
/// Sin token válido responde `401 invalid_token`; con un rol que no tiene el
/// permiso (o un claim `role` desconocido) responde `403 forbidden`.
pub struct RequirePermission<P: PermissionMarker>(pub std::marker::PhantomData<P>);

impl<P, S> FromRequestParts<S> for RequirePermission<P>
where
    P: PermissionMarker,
    AppContext: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let user = CurrentUser::from_request_parts(parts, state).await?;
        let role = Role::from_claim(&user.0.role).ok_or_else(errors::forbidden)?;

        if role.has_permission(P::PERMISSION) {
            Ok(Self(std::marker::PhantomData))
        } else {
            Err(errors::forbidden())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_PERMISSIONS: [Permission; 33] = [
        Permission::AcademicCalendarManage,
        Permission::AcademicCalendarRead,
        Permission::PersonManage,
        Permission::PersonRead,
        Permission::EmployeeManage,
        Permission::EmployeeRead,
        Permission::StudentManage,
        Permission::StudentRead,
        Permission::GuardianManage,
        Permission::GuardianRead,
        Permission::SubjectManage,
        Permission::SubjectRead,
        Permission::CourseManage,
        Permission::CourseRead,
        Permission::CourseSubjectManage,
        Permission::CourseSubjectRead,
        Permission::TeacherAssignmentManage,
        Permission::TeacherAssignmentRead,
        Permission::EnrollmentManage,
        Permission::EnrollmentRead,
        Permission::ClassroomManage,
        Permission::ClassroomRead,
        Permission::ScheduleManage,
        Permission::ScheduleRead,
        Permission::EvaluationManage,
        Permission::EvaluationRead,
        Permission::GradeManage,
        Permission::GradeRead,
        Permission::TermResultManage,
        Permission::AnnualResultManage,
        Permission::UserManage,
        Permission::UserRead,
        Permission::SchoolProfileManage,
    ];

    fn allowed(role: Role) -> Vec<Permission> {
        ALL_PERMISSIONS
            .into_iter()
            .filter(|perm| role.has_permission(*perm))
            .collect()
    }

    #[test]
    fn director_delegates_only_evaluation_and_grade_writing() {
        let expected: Vec<Permission> = ALL_PERMISSIONS
            .into_iter()
            .filter(|perm| !matches!(perm, Permission::EvaluationManage | Permission::GradeManage))
            .collect();
        assert_eq!(allowed(Role::Director), expected);
        assert!(!Role::Director.has_permission(Permission::EvaluationManage));
        assert!(!Role::Director.has_permission(Permission::GradeManage));
        assert!(Role::Director.has_permission(Permission::TermResultManage));
        assert!(Role::Director.has_permission(Permission::AnnualResultManage));
    }

    #[test]
    fn coordinator_is_director_without_school_profile_manage() {
        let expected: Vec<Permission> = ALL_PERMISSIONS
            .into_iter()
            .filter(|perm| {
                !matches!(
                    perm,
                    Permission::SchoolProfileManage
                        | Permission::EvaluationManage
                        | Permission::GradeManage
                )
            })
            .collect();
        assert_eq!(allowed(Role::Coordinator), expected);
        assert!(!Role::Coordinator.has_permission(Permission::SchoolProfileManage));
        assert!(!Role::Coordinator.has_permission(Permission::GradeManage));
        assert!(Role::Director.has_permission(Permission::SchoolProfileManage));
    }

    #[test]
    fn administrative_matrix_is_exact() {
        assert_eq!(
            allowed(Role::Administrative),
            vec![
                Permission::AcademicCalendarRead,
                Permission::PersonRead,
                Permission::EmployeeRead,
                Permission::StudentManage,
                Permission::StudentRead,
                Permission::GuardianManage,
                Permission::GuardianRead,
                Permission::SubjectRead,
                Permission::CourseRead,
                Permission::CourseSubjectRead,
                Permission::TeacherAssignmentRead,
                Permission::EnrollmentManage,
                Permission::EnrollmentRead,
                Permission::ClassroomRead,
                Permission::ScheduleRead,
                Permission::EvaluationRead,
                Permission::GradeRead,
            ]
        );
    }

    #[test]
    fn teacher_matrix_is_exact() {
        assert_eq!(
            allowed(Role::Teacher),
            vec![
                Permission::AcademicCalendarRead,
                Permission::PersonRead,
                Permission::StudentRead,
                Permission::GuardianRead,
                Permission::SubjectRead,
                Permission::CourseRead,
                Permission::CourseSubjectRead,
                Permission::TeacherAssignmentRead,
                Permission::EnrollmentRead,
                Permission::ClassroomRead,
                Permission::ScheduleRead,
                Permission::EvaluationManage,
                Permission::EvaluationRead,
                Permission::GradeManage,
                Permission::GradeRead,
            ]
        );
    }

    #[test]
    fn teacher_cannot_manage_directory_or_calendar() {
        assert!(!Role::Teacher.has_permission(Permission::PersonManage));
        assert!(!Role::Teacher.has_permission(Permission::EmployeeRead));
        assert!(!Role::Teacher.has_permission(Permission::StudentManage));
        assert!(!Role::Teacher.has_permission(Permission::ScheduleManage));
        assert!(!Role::Teacher.has_permission(Permission::AcademicCalendarManage));
        assert!(!Role::Teacher.has_permission(Permission::UserRead));
    }

    #[test]
    fn role_claim_roundtrip() {
        for role in [
            Role::Director,
            Role::Coordinator,
            Role::Administrative,
            Role::Teacher,
        ] {
            assert_eq!(Role::from_claim(role.as_claim()), Some(role));
        }
        assert_eq!(Role::from_claim("superadmin"), None);
    }
}
