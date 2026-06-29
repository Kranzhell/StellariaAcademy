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
