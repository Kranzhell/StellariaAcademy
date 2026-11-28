//! Alcance de acceso de grading por rol y `TeacherScope`.
//!
//! - `Full`: `director`/`coordinator` leen y escriben todo.
//! - `ReadOnly`: `administrative` lee todo, nunca escribe.
//! - `Teacher`: lee sus asignaciones activas y, como Docente Guía, las materias
//!   de su sección (`via_homeroom_view`); escribe **solo** sus asignaciones.
//!
//! El controlador construye el alcance; los servicios lo reciben y aplican.

use loco_rs::prelude::*;
use uuid::Uuid;

use crate::{
    errors,
    models::course_subjects,
    services::{audit::AuditActor, teaching::teacher_scope::TeacherScope},
};

#[derive(Debug, Clone)]
enum AccessKind {
    Full,
    ReadOnly,
    Teacher(TeacherScope),
}

/// Alcance resuelto para una petición de grading.
#[derive(Debug, Clone)]
pub struct GradingAccess {
    kind: AccessKind,
    user_id: Option<Uuid>,
    employee_id: Option<Uuid>,
}

impl GradingAccess {
    /// Acceso total (`director`/`coordinator`).
    #[must_use]
    pub fn full(user_id: Option<Uuid>, employee_id: Option<Uuid>) -> Self {
        Self {
            kind: AccessKind::Full,
            user_id,
            employee_id,
        }
    }

    /// Solo lectura global (`administrative`).
    #[must_use]
    pub fn read_only(user_id: Option<Uuid>, employee_id: Option<Uuid>) -> Self {
        Self {
            kind: AccessKind::ReadOnly,
            user_id,
            employee_id,
        }
    }

    /// Acceso docente acotado por `TeacherScope`.
    #[must_use]
    pub fn teacher(user_id: Option<Uuid>, employee_id: Option<Uuid>, scope: TeacherScope) -> Self {
        Self {
            kind: AccessKind::Teacher(scope),
            user_id,
            employee_id,
        }
    }

    /// Empleado autenticado, para sellar `created_by`/`graded_by`/`closed_by`.
    #[must_use]
    pub fn actor_employee_id(&self) -> Option<Uuid> {
        self.employee_id
    }

    /// Actor de auditoría: cuenta autenticada y empleado vinculado.
    #[must_use]
    pub fn audit_actor(&self) -> AuditActor {
        AuditActor::new(self.user_id, self.employee_id)
    }

    /// `true` cuando el solicitante es docente (acceso acotado).
    #[must_use]
    pub fn is_teacher(&self) -> bool {
        matches!(self.kind, AccessKind::Teacher(_))
    }

    /// `true` cuando el solicitante solo puede leer (rol `administrative`).
    #[must_use]
    pub fn is_read_only(&self) -> bool {
        matches!(self.kind, AccessKind::ReadOnly)
    }

    /// `true` cuando el docente es Docente Guía / Profesor Guía del curso.
    /// Habilita la lectura del boletín integral de la sección.
    #[must_use]
    pub fn is_homeroom_of(&self, course_id: Uuid) -> bool {
        match &self.kind {
            AccessKind::Teacher(scope) => scope.homeroom_course_ids().contains(&course_id),
            _ => false,
        }
    }

    /// Lectura permitida: total para roles globales; para docentes, asignación
    /// directa o sección guiada.
    #[must_use]
    pub fn can_read(&self, course_subject: &course_subjects::Model) -> bool {
        match &self.kind {
            AccessKind::Full | AccessKind::ReadOnly => true,
            AccessKind::Teacher(scope) => {
                scope.can_write_course_subject(course_subject.id)
                    || scope
                        .homeroom_course_ids()
                        .contains(&course_subject.course_id)
            }
        }
    }

    /// Escritura permitida: total para `director`/`coordinator`; para docentes
    /// **solo** asignación directa activa (`via_homeroom_view` jamás escribe).
    #[must_use]
    pub fn can_write(&self, course_subject: &course_subjects::Model) -> bool {
        match &self.kind {
            AccessKind::Full => true,
            AccessKind::ReadOnly => false,
            AccessKind::Teacher(scope) => scope.can_write_course_subject(course_subject.id),
        }
    }

    /// `true` cuando el docente ve la materia únicamente por ser Docente Guía.
    #[must_use]
    pub fn via_homeroom_view(&self, course_subject: &course_subjects::Model) -> bool {
        match &self.kind {
            AccessKind::Teacher(scope) => {
                scope
                    .homeroom_course_ids()
                    .contains(&course_subject.course_id)
                    && !scope.can_write_course_subject(course_subject.id)
            }
            _ => false,
        }
    }

    /// Exige permiso de lectura sobre la materia de curso.
    ///
    /// # Errors
    ///
    /// `403 forbidden` fuera del alcance.
    pub fn ensure_read(&self, course_subject: &course_subjects::Model) -> Result<()> {
        if self.can_read(course_subject) {
            Ok(())
        } else {
            Err(errors::forbidden())
        }
    }

    /// Exige permiso de escritura sobre la materia de curso.
    ///
    /// # Errors
    ///
    /// `403 forbidden` fuera del alcance o en solo lectura.
    pub fn ensure_write(&self, course_subject: &course_subjects::Model) -> Result<()> {
        if self.can_write(course_subject) {
            Ok(())
        } else {
            Err(errors::forbidden())
        }
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::entity::prelude::DateTimeWithTimeZone;
    use uuid::Uuid;

    use super::*;

    fn course_subject(course_id: u128, id: u128) -> course_subjects::Model {
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        course_subjects::Model {
            id: Uuid::from_u128(id),
            course_id: Uuid::from_u128(course_id),
            subject_id: Uuid::from_u128(999),
            weekly_hours: 4,
            report_card_order: None,
            subject_name_snapshot: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }

    fn scope(direct: Vec<Uuid>, homeroom: Vec<Uuid>) -> TeacherScope {
        TeacherScope::new(direct, homeroom)
    }

    #[test]
    fn full_access_reads_and_writes_everything() {
        let access = GradingAccess::full(Some(Uuid::from_u128(2)), Some(Uuid::from_u128(1)));
        let cs = course_subject(10, 20);
        assert!(access.can_read(&cs));
        assert!(access.can_write(&cs));
        assert!(!access.via_homeroom_view(&cs));
        assert_eq!(access.actor_employee_id(), Some(Uuid::from_u128(1)));
        assert_eq!(access.audit_actor().user_id, Some(Uuid::from_u128(2)));
    }

    #[test]
    fn read_only_never_writes() {
        let access = GradingAccess::read_only(None, None);
        let cs = course_subject(10, 20);
        assert!(access.can_read(&cs));
        assert!(!access.can_write(&cs));
        assert!(access.ensure_write(&cs).is_err());
    }

    #[test]
    fn teacher_without_scope_neither_reads_nor_writes() {
        let access = GradingAccess::teacher(
            Some(Uuid::from_u128(2)),
            Some(Uuid::from_u128(1)),
            scope(vec![], vec![]),
        );
        let cs = course_subject(10, 20);
        assert!(access.is_teacher());
        assert!(!access.can_read(&cs));
        assert!(!access.can_write(&cs));
        assert!(access.ensure_read(&cs).is_err());
    }

    #[test]
    fn teacher_direct_assignment_reads_and_writes() {
        let access = GradingAccess::teacher(
            Some(Uuid::from_u128(2)),
            Some(Uuid::from_u128(1)),
            scope(vec![Uuid::from_u128(20)], vec![]),
        );
        let cs = course_subject(10, 20);
        assert!(access.can_read(&cs));
        assert!(access.can_write(&cs));
        assert!(!access.via_homeroom_view(&cs));
    }

    #[test]
    fn teacher_homeroom_reads_without_writing() {
        let access = GradingAccess::teacher(
            Some(Uuid::from_u128(2)),
            Some(Uuid::from_u128(1)),
            scope(vec![], vec![Uuid::from_u128(10)]),
        );
        let cs = course_subject(10, 20);
        assert!(access.can_read(&cs));
        assert!(!access.can_write(&cs));
        assert!(access.via_homeroom_view(&cs));
        assert!(access.is_homeroom_of(Uuid::from_u128(10)));
        assert!(!access.is_read_only());
        assert!(access.ensure_write(&cs).is_err());
    }

    #[test]
    fn only_read_only_access_reports_read_only() {
        assert!(GradingAccess::read_only(None, None).is_read_only());
        assert!(!GradingAccess::full(None, None).is_read_only());
        assert!(!GradingAccess::full(None, None).is_homeroom_of(Uuid::from_u128(10)));
    }
}
