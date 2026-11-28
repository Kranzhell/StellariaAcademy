//! Auditoría académica transaccional.
//!
//! Registra eventos críticos en `academic_audit_logs` (tabla append-only de
//! `m0001`). El helper acepta cualquier [`ConnectionTrait`], de modo que cada
//! servicio lo ejecuta dentro de la **misma transacción** que la mutación
//! principal: si la mutación o la traza fallan, se revierte todo.
//!
//! `actor_user_id` identifica la cuenta que ejecutó la acción y
//! `actor_employee_id` el empleado vinculado en el JWT. Las acciones son
//! códigos estables (≤ 50 caracteres, CHECK de la tabla) y no se renombran sin
//! migración de datos.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, ConnectionTrait};
use serde_json::Value;
use uuid::Uuid;

use crate::models::academic_audit_logs::ActiveModel;

/// Actor responsable de un cambio auditado.
#[derive(Debug, Clone, Copy, Default)]
pub struct AuditActor {
    /// `users.id` de la cuenta autenticada.
    pub user_id: Option<Uuid>,
    /// `employees.id` vinculado a la cuenta.
    pub employee_id: Option<Uuid>,
}

impl AuditActor {
    /// Construye el actor a partir de los datos del token/servicio.
    #[must_use]
    pub fn new(user_id: Option<Uuid>, employee_id: Option<Uuid>) -> Self {
        Self {
            user_id,
            employee_id,
        }
    }

    /// Actor sin identidad (procesos internos y seeds).
    #[must_use]
    pub fn system() -> Self {
        Self::default()
    }
}

/// Acciones estables registradas en la auditoría.
///
/// El `varchar(50)` de la tabla y su CHECK dejan margen suficiente; cualquier
/// acción nueva debe mantenerse dentro de ese límite.
pub mod action {
    /// Transición `planned → active` o `active → closed` de `school_years`.
    pub const SCHOOL_YEAR_STATUS_CHANGED: &str = "school_year.status_changed";
    /// Consolidación anual de definitivas disparada desde el año escolar.
    pub const SCHOOL_YEAR_ANNUAL_CONSOLIDATED: &str = "school_year.annual_results_consolidated";
    /// Clonación de estructura (cursos, pensum, equipo y especialistas) desde
    /// otro año escolar (ADR-0026).
    pub const SCHOOL_YEAR_STRUCTURE_CLONED: &str = "school_year.structure_cloned";
    /// Resolución automática de matrículas al cerrar el año (ADR-0025).
    pub const ENROLLMENT_STATUS_RESOLVED: &str = "enrollment.status_resolved_on_close";
    /// Promoción en lote de una sección al año siguiente (ADR-0025).
    pub const ENROLLMENT_PROMOTED_BATCH: &str = "enrollment.promoted_in_batch";
    /// Promoción de todas las matrículas promocionables de un año (ADR-0027).
    pub const ENROLLMENT_PROMOTED_YEAR: &str = "enrollment.promoted_in_year";
    /// Cambio rápido de estado de una matrícula, con motivo opcional (ADR-0027).
    pub const ENROLLMENT_STATUS_CHANGED: &str = "enrollment.status_changed";
    /// Traslado de una matrícula a otra sección del mismo año (ADR-0027).
    pub const ENROLLMENT_SECTION_CHANGED: &str = "enrollment.section_changed";
    /// Activación o desactivación de `academic_terms.force_open`.
    pub const TERM_FORCE_OPEN_CHANGED: &str = "academic_term.force_open_changed";
    /// Reemplazo o desvinculación de `courses.homeroom_teacher_id`.
    pub const COURSE_HOMEROOM_CHANGED: &str = "course.homeroom_changed";
    /// Reemplazo o desvinculación del auxiliar/suplente del curso.
    pub const COURSE_TEAM_CHANGED: &str = "course.team_changed";
    /// Ampliación o reducción del cupo de una sección.
    pub const COURSE_CAPACITY_CHANGED: &str = "course.capacity_changed";
    /// Alta de una asignación docente.
    pub const TEACHER_ASSIGNMENT_CREATED: &str = "teacher_assignment.created";
    /// Edición de una asignación docente.
    pub const TEACHER_ASSIGNMENT_UPDATED: &str = "teacher_assignment.updated";
    /// Baja lógica de una asignación docente.
    pub const TEACHER_ASSIGNMENT_DELETED: &str = "teacher_assignment.deleted";
    /// Registro de una nota nueva.
    pub const GRADE_CREATED: &str = "grade.created";
    /// Sustitución de una nota vigente (corrección con motivo).
    pub const GRADE_REPLACED: &str = "grade.replaced";
    /// Anulación de una nota con motivo.
    pub const GRADE_VOIDED: &str = "grade.voided";
    /// Cierre anual de una materia de curso.
    pub const ANNUAL_RESULT_CALCULATED: &str = "annual_result.calculated";
    /// Edición del membrete de la identidad del plantel.
    pub const SCHOOL_PROFILE_UPDATED: &str = "school_profile.updated";
    /// Alta o reemplazo del logo del plantel.
    pub const SCHOOL_PROFILE_LOGO_UPDATED: &str = "school_profile.logo_updated";
    /// Retirada del logo del plantel.
    pub const SCHOOL_PROFILE_LOGO_REMOVED: &str = "school_profile.logo_removed";
}

/// Evento a persistir en `academic_audit_logs`.
#[derive(Debug)]
pub struct AuditEvent<'a> {
    entity_table: &'a str,
    entity_id: Uuid,
    action: &'a str,
    before: Option<Value>,
    after: Option<Value>,
    reason: Option<&'a str>,
}

impl<'a> AuditEvent<'a> {
    /// Evento mínimo sin snapshots.
    #[must_use]
    pub fn new(entity_table: &'a str, entity_id: Uuid, action: &'a str) -> Self {
        Self {
            entity_table,
            entity_id,
            action,
            before: None,
            after: None,
            reason: None,
        }
    }

    /// Estado previo del campo o entidad afectada.
    #[must_use]
    pub fn before(mut self, before: Value) -> Self {
        self.before = Some(before);
        self
    }

    /// Estado posterior del campo o entidad afectada.
    #[must_use]
    pub fn after(mut self, after: Value) -> Self {
        self.after = Some(after);
        self
    }

    /// Motivo legible (p. ej. el motivo de anulación de una nota).
    #[must_use]
    pub fn reason(mut self, reason: &'a str) -> Self {
        self.reason = Some(reason);
        self
    }
}

/// Inserta una traza de auditoría con la conexión/transacción recibida.
///
/// # Errors
///
/// Cuando la inserción falla; el llamador debe propagar el error dentro de su
/// transacción para revertir también la mutación.
pub async fn record<C: ConnectionTrait>(
    db: &C,
    actor: &AuditActor,
    event: &AuditEvent<'_>,
) -> Result<()> {
    ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        actor_user_id: ActiveValue::Set(actor.user_id),
        actor_employee_id: ActiveValue::Set(actor.employee_id),
        entity_table: ActiveValue::Set(event.entity_table.to_string()),
        entity_id: ActiveValue::Set(event.entity_id),
        action: ActiveValue::Set(event.action.to_string()),
        before_data: ActiveValue::Set(event.before.clone()),
        after_data: ActiveValue::Set(event.after.clone()),
        reason: ActiveValue::Set(event.reason.map(str::to_string)),
        occurred_at: ActiveValue::Set(chrono::Utc::now().into()),
    }
    .insert(db)
    .await?;
    Ok(())
}
