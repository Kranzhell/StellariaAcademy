
use axum::response::Response;
use loco_rs::prelude::*;

use crate::errors;

async fn api_not_found() -> Result<Response> {
    Err(errors::not_found_error("API route was not found"))
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/{*path}", axum::routing::any(api_not_found))
}
