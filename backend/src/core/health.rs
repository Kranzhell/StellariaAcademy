use axum::Json;
use sea_orm::ConnectionTrait;

use crate::core::errors::AppError;
use crate::core::state::AppState;

/// Liveness: el proceso responde. No depende de la base de datos.
pub async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

/// Readiness: la base de datos responde.
pub async fn readyz(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Result<Json<serde_json::Value>, AppError> {
    state
        .db
        .execute_unprepared("SELECT 1")
        .await
        .map_err(|_| AppError::Internal("database not ready".into()))?;
    Ok(Json(serde_json::json!({ "status": "ready" })))
}
