//! Render compartido del logo del plantel: ETag, 304 condicional y bytes en
//! memoria. Lo usan el endpoint autenticado de `/school-profile/logo` y el
//! endpoint público de `/auth/public-logo`; solo cambia la directiva de caché.

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, StatusCode, header};
use loco_rs::prelude::*;

use crate::{errors, services::school_profile::cache::CachedSchoolProfile};

/// Renderiza el logo cacheado, responde `404` si no hay logo y `304` cuando
/// `If-None-Match` coincide con el ETag (etag exacta, `W/{etag}` o `*`).
///
/// El cuerpo comparte el mismo `Arc<[u8]>` de la caché: no copia la imagen.
pub fn render_logo(
    profile: &CachedSchoolProfile,
    headers: &HeaderMap,
    cache_control: &'static str,
) -> Result<Response> {
    let logo = profile
        .logo
        .as_ref()
        .ok_or_else(|| errors::not_found_error("School logo was not set"))?;
    let etag = profile.etag();

    if let Some(candidate) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
    {
        let weak = format!("W/{etag}");
        let matches = candidate.split(',').any(|value| {
            let value = value.trim();
            value == "*" || value == etag || value == weak
        });
        if matches {
            return format::render()
                .status(StatusCode::NOT_MODIFIED)
                .header(header::ETAG, etag)
                .header(header::CACHE_CONTROL, cache_control)
                .empty();
        }
    }

    let mime = if logo.path == "/logo.jpg" {
        "image/jpeg"
    } else {
        "image/png"
    };
    format::render()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ETAG, etag)
        .header(header::CACHE_CONTROL, cache_control)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .response()
        .body(Body::from(Bytes::from_owner(logo.bytes.clone())))
        .map_err(Into::into)
}
