use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::pagination::PaginationParams;

#[derive(Debug, Deserialize)]
pub struct BootstrapRequest {
    pub first_names: String,
    pub last_names: String,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub gender: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub email: String,
    pub password: String,
    pub position: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BootstrapResponse {
    pub user_id: Uuid,
    pub employee_id: Uuid,
    pub person_id: Uuid,
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub user_id: Uuid,
    /// `employee_id` asociado al usuario. `None` cuando el usuario no está
    /// vinculado a un empleado (casos administrativos sin perfil laboral).
    /// El frontend lo usa para filtrar alcances homeroom en `enrollment`
    /// cuando el rol es `Teacher`.
    pub employee_id: Option<Uuid>,
    pub email: String,
    pub role: String,
}

// ── Gestión de usuarios (backfill mini) ───────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub employee_id: Uuid,
    pub email: String,
    pub password: String,
    /// `"active"`, `"inactive"` o `"blocked"`. Default `"active"`.
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub email: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AdminResetPasswordRequest {
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub employee_id: Option<Uuid>,
    pub email: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub employee: Option<UserEmployeeSummary>,
}

#[derive(Debug, Serialize)]
pub struct UserEmployeeSummary {
    pub id: Uuid,
    pub employee_code: Option<String>,
    pub employee_type: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListUsersQuery {
    #[serde(flatten)]
    pub pagination: PaginationParams,
    pub status: Option<String>,
    pub email: Option<String>,
    pub employee_id: Option<Uuid>,
}
