//! Alcance del docente autenticado sobre los recursos que la matriz RBAC
//! marca con `*Read` para `Role::Teacher`. Se compone como unión de:
//!
//! - **D5 base** ([ADR-0009](https://docs/decisions/0009-teacher-scope-model.md)):
//!   `course_subject_id` donde el docente tiene una `teacher_assignments`
//!   activa (no soft-deleted, `status = 'active'`) en un curso del año
//!   escolar activo.
//! - **D5-bis homeroom-view** ([ADR-0010](https://docs/decisions/0010-teacher-scope-revision.md)):
//!   `course_subject_id` de los cursos donde el docente figura como
//!   `homeroom_teacher_id` en el año escolar activo. Subconjunto exclusivo
//!   de la base ∩ homeroom: se reporta en `base_course_subject_ids` para
//!   no fragmentar el conteo.
//!
//! Los recursos que la matriz excluye del filtro (`Enrollment*`,
//! `Student*`, `Classroom*`, `Person*`, `Subject*`, `Course*`,
//! `CourseSubject*`, `TeacherAssignment*`, `AcademicCalendar*`,
//! `Enrollment*`) no usan este extractor. Solo `Grade*` y
//! `schedule_slots` lo aplican.

use std::collections::HashSet;

use axum::{extract::FromRequestParts, http::request::Parts};
use uuid::Uuid;

use crate::core::authz::Role;
use crate::core::errors::AppError;
use crate::core::extraction::AuthUser;
use crate::core::state::AppState;
use crate::modules::identity::repositories as identity_repositories;
use crate::modules::scope::repositories as scope_repositories;

#[derive(Debug, Clone)]
pub struct TeacherScope {
    pub employee_id: Option<Uuid>,
    pub base_course_subject_ids: HashSet<Uuid>,
    pub homeroom_only_course_subject_ids: HashSet<Uuid>,
}

impl TeacherScope {
    pub fn empty() -> Self {
        Self {
            employee_id: None,
            base_course_subject_ids: HashSet::new(),
            homeroom_only_course_subject_ids: HashSet::new(),
        }
    }

    /// `true` cuando el extractor se construyó a partir de un usuario con
    /// `Role::Teacher`. Para `Director`, `Coordinator` y
    /// `Administrative` devuelve `false` y los conjuntos están vacíos,
    /// lo que indica "no aplicar filtro de alcance".
    pub fn is_teacher(&self) -> bool {
        self.employee_id.is_some()
    }

    /// Lista de `course_subject_id` visibles en lectura (base ∪ homeroom).
    /// Para usuarios no-docente devuelve `Vec::new()` como sentinel de
    /// "sin filtro".
    pub fn read_course_subject_ids(&self) -> Vec<Uuid> {
        if !self.is_teacher() {
            return Vec::new();
        }
        let mut all: Vec<Uuid> = self.base_course_subject_ids.iter().copied().collect();
        all.extend(self.homeroom_only_course_subject_ids.iter().copied());
        all
    }

    /// Lista de `course_subject_id` visibles en lectura sobre los
    /// recursos que NO admiten homeroom-view (p. ej. `evaluations`).
    /// Solo base; el homeroom-view es exclusivo de `Grade*` per
    /// ADR-0009 D4 + ADR-0010 D5-bis.
    pub fn read_course_subject_ids_no_homeroom(&self) -> Vec<Uuid> {
        if !self.is_teacher() {
            return Vec::new();
        }
        self.base_course_subject_ids.iter().copied().collect()
    }

    /// ¿El usuario puede leer filas sobre este `course_subject_id`?
    /// No-docente siempre ve todo.
    pub fn allows_read(&self, course_subject_id: Uuid) -> bool {
        if !self.is_teacher() {
            return true;
        }
        self.base_course_subject_ids.contains(&course_subject_id)
            || self.homeroom_only_course_subject_ids.contains(&course_subject_id)
    }

    /// ¿El usuario puede escribir filas sobre este `course_subject_id`?
    /// El homeroom-view es solo lectura, así que no-docente siempre
    /// puede escribir y docente solo sobre la base.
    pub fn allows_write(&self, course_subject_id: Uuid) -> bool {
        if !self.is_teacher() {
            return true;
        }
        self.base_course_subject_ids.contains(&course_subject_id)
    }
}

impl FromRequestParts<AppState> for TeacherScope {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = AuthUser::from_request_parts(parts, state).await?;
        let role = Role::from_claim(&auth.role)?;
        if role != Role::Teacher {
            return Ok(TeacherScope::empty());
        }
        let employee_id =
            identity_repositories::find_employee_by_user_id(&state.db, auth.user_id)
                .await?
                .ok_or_else(|| {
                    AppError::Internal(format!(
                        "teacher user {} has no employee_id",
                        auth.user_id
                    ))
                })?;
        scope_repositories::compute_teacher_scope(&state.db, employee_id).await
    }
}
