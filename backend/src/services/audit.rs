
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, ConnectionTrait};
use serde_json::Value;
use uuid::Uuid;

use crate::models::academic_audit_logs::ActiveModel;

#[derive(Debug, Clone, Copy, Default)]
pub struct AuditActor {
    pub user_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
}

impl AuditActor {
    #[must_use]
    pub fn new(user_id: Option<Uuid>, employee_id: Option<Uuid>) -> Self {
        Self {
            user_id,
            employee_id,
        }
    }

    #[must_use]
    pub fn system() -> Self {
        Self::default()
    }
}

pub mod action {
    pub const SCHOOL_YEAR_STATUS_CHANGED: &str = "school_year.status_changed";
    pub const SCHOOL_YEAR_ANNUAL_CONSOLIDATED: &str = "school_year.annual_results_consolidated";
    pub const SCHOOL_YEAR_STRUCTURE_CLONED: &str = "school_year.structure_cloned";
    pub const ENROLLMENT_STATUS_RESOLVED: &str = "enrollment.status_resolved_on_close";
    pub const ENROLLMENT_PROMOTED_BATCH: &str = "enrollment.promoted_in_batch";
    pub const ENROLLMENT_PROMOTED_YEAR: &str = "enrollment.promoted_in_year";
    pub const ENROLLMENT_STATUS_CHANGED: &str = "enrollment.status_changed";
    pub const ENROLLMENT_SECTION_CHANGED: &str = "enrollment.section_changed";
    pub const TERM_FORCE_OPEN_CHANGED: &str = "academic_term.force_open_changed";
    pub const COURSE_HOMEROOM_CHANGED: &str = "course.homeroom_changed";
    pub const COURSE_TEAM_CHANGED: &str = "course.team_changed";
    pub const COURSE_CAPACITY_CHANGED: &str = "course.capacity_changed";
    pub const TEACHER_ASSIGNMENT_CREATED: &str = "teacher_assignment.created";
    pub const TEACHER_ASSIGNMENT_UPDATED: &str = "teacher_assignment.updated";
    pub const TEACHER_ASSIGNMENT_DELETED: &str = "teacher_assignment.deleted";
    pub const GRADE_CREATED: &str = "grade.created";
    pub const GRADE_REPLACED: &str = "grade.replaced";
    pub const GRADE_VOIDED: &str = "grade.voided";
    pub const ANNUAL_RESULT_CALCULATED: &str = "annual_result.calculated";
    pub const SCHOOL_PROFILE_UPDATED: &str = "school_profile.updated";
    pub const SCHOOL_PROFILE_LOGO_UPDATED: &str = "school_profile.logo_updated";
    pub const SCHOOL_PROFILE_LOGO_REMOVED: &str = "school_profile.logo_removed";
}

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

    #[must_use]
    pub fn before(mut self, before: Value) -> Self {
        self.before = Some(before);
        self
    }

    #[must_use]
    pub fn after(mut self, after: Value) -> Self {
        self.after = Some(after);
        self
    }

    #[must_use]
    pub fn reason(mut self, reason: &'a str) -> Self {
        self.reason = Some(reason);
        self
    }
}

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
