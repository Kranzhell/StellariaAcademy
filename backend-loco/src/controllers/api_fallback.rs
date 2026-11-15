//! Fallback JSON para rutas de API inexistentes.
//!
//! `StaticAssets` sirve `index.html` para cualquier ruta no registrada (SPA).
//! Esta ruta catch-all, registrada al final del router con `any`, garantiza que
//! cualquier verbo sobre `/api/v1/*` sin handler responda el contrato de error
//! de la API en vez del HTML del frontend.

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
