use serde::{Deserialize, Serialize};
use uuid::Uuid;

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
    pub email: String,
    pub role: String,
}
