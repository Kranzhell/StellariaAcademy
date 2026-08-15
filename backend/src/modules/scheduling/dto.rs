use sea_orm::entity::prelude::DateTimeWithTimeZone;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

// ── Classrooms ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateClassroomRequest {
    pub code: String,
    pub name: Option<String>,
    pub capacity: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct ClassroomResponse {
    pub id: Uuid,
    pub code: String,
    pub name: Option<String>,
    pub capacity: Option<i32>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListClassroomsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
}

/// PATCH parcial de un classroom activo. Todos los campos son opcionales;
/// el ausente se conserva.
#[derive(Debug, Default, Deserialize)]
pub struct PatchClassroomRequest {
    pub code: Option<String>,
    pub name: Option<Option<String>>,
    pub capacity: Option<Option<i32>>,
}

// ── Schedule slots ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateScheduleSlotRequest {
    pub school_year_id: Uuid,
    pub term_id: Option<Uuid>,
    pub course_id: Uuid,
    pub course_subject_id: Uuid,
    pub teacher_assignment_id: Uuid,
    pub classroom_id: Option<Uuid>,
    /// 1 = lunes … 7 = domingo.
    pub day_of_week: i16,
    pub starts_at: chrono::NaiveTime,
    pub ends_at: chrono::NaiveTime,
}

#[derive(Debug, Serialize)]
pub struct ScheduleSlotResponse {
    pub id: Uuid,
    pub school_year_id: Uuid,
    pub term_id: Option<Uuid>,
    pub course_id: Uuid,
    pub course_subject_id: Uuid,
    pub teacher_assignment_id: Uuid,
    pub classroom_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: chrono::NaiveTime,
    pub ends_at: chrono::NaiveTime,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    pub school_year: Option<SchoolYearSlotSummary>,
    pub term: Option<TermSlotSummary>,
    pub course: Option<CourseSlotSummary>,
    pub course_subject: Option<CourseSubjectSlotSummary>,
    pub teacher_assignment: Option<TeacherAssignmentSlotSummary>,
    pub classroom: Option<ClassroomSlotSummary>,
}

#[derive(Debug, Serialize)]
pub struct SchoolYearSlotSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct TermSlotSummary {
    pub id: Uuid,
    pub term_number: i16,
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CourseSlotSummary {
    pub id: Uuid,
    pub section: String,
    pub school_year_id: Uuid,
    pub academic_level_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct CourseSubjectSlotSummary {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct TeacherAssignmentSlotSummary {
    pub id: Uuid,
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct ClassroomSlotSummary {
    pub id: Uuid,
    pub code: String,
    pub name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListScheduleSlotsQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub school_year_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub teacher_employee_id: Option<Uuid>,
    pub classroom_id: Option<Uuid>,
    pub day_of_week: Option<i16>,
}

/// PATCH parcial de un schedule_slot activo. Todos los campos son
/// opcionales; el ausente se conserva. Cambiar time/course/teacher
/// revalida las EXCLUDE GIST del esquema.
#[derive(Debug, Default, Deserialize)]
pub struct PatchScheduleSlotRequest {
    pub term_id: Option<Option<Uuid>>,
    pub classroom_id: Option<Option<Uuid>>,
    pub day_of_week: Option<i16>,
    pub starts_at: Option<chrono::NaiveTime>,
    pub ends_at: Option<chrono::NaiveTime>,
}
