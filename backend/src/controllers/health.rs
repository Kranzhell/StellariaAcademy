use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use loco_rs::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
struct HealthStatus {
    ok: bool,
}

async fn healthz() -> Result<Response> {
    format::json(HealthStatus { ok: true })
}

async fn readyz(State(ctx): State<AppContext>) -> (StatusCode, Response) {
    match ctx.db.ping().await {
        Ok(()) => (
            StatusCode::OK,
            format::json(HealthStatus { ok: true }).into_response(),
        ),
        Err(error) => {
            tracing::error!(err.msg = %error, err.detail = ?error, "readiness_db_ping_error");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                format::json(HealthStatus { ok: false }).into_response(),
            )
        }
    }
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/healthz", get(healthz))
        .add("/readyz", get(readyz))
}
