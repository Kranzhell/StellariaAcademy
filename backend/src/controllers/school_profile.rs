//! Controlador de la identidad del plantel: HTTP fino.
//!
//! La lectura exige solo sesión autenticada; las mutaciones exigen
//! `SchoolProfileManage` (exclusivo de la Dirección). El logo nunca viaja en
//! JSON: se sirve por separado con ETag.

use axum::body::{Body, Bytes};
use axum::extract::{Multipart, State};
use axum::http::{StatusCode, header};
use loco_rs::prelude::*;

use crate::{
    auth::CurrentUser,
    core::authz::{RequirePermission, SchoolProfileManage},
    services::{
        audit::AuditActor,
        school_profile::{self, cache},
    },
    views::school_profile::{SchoolProfileResponse, UpdateSchoolProfileRequest},
};

#[debug_handler]
async fn get_profile(State(ctx): State<AppContext>, _user: CurrentUser) -> Result<Response> {
    let profile = cache::cached(&ctx).await?;
    format::json(SchoolProfileResponse::from(profile.as_ref()))
}

#[debug_handler]
async fn patch_profile(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<SchoolProfileManage>,
    axum::Json(req): axum::Json<UpdateSchoolProfileRequest>,
) -> Result<Response> {
    req.validate().map_err(crate::errors::validation_error)?;
    let profile = school_profile::update_texts(&ctx, &req, &actor(&user)).await?;
    format::json(SchoolProfileResponse::from(profile.as_ref()))
}

#[debug_handler]
async fn put_logo(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<SchoolProfileManage>,
    mut multipart: Multipart,
) -> Result<Response> {
    let mut bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| crate::errors::validation_error("invalid multipart body"))?
    {
        if field.name() == Some("file") {
            bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|_| crate::errors::validation_error("could not read logo field"))?
                    .to_vec(),
            );
            break;
        }
    }
    let bytes = bytes.ok_or_else(|| crate::errors::validation_error("missing 'file' field"))?;
    let profile = school_profile::set_logo(&ctx, bytes, &actor(&user)).await?;
    format::json(SchoolProfileResponse::from(profile.as_ref()))
}

#[debug_handler]
async fn delete_logo(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<SchoolProfileManage>,
) -> Result<Response> {
    let profile = school_profile::clear_logo(&ctx, &actor(&user)).await?;
    format::json(SchoolProfileResponse::from(profile.as_ref()))
}

#[debug_handler]
async fn get_logo(
    State(ctx): State<AppContext>,
    headers: axum::http::HeaderMap,
    _user: CurrentUser,
) -> Result<Response> {
    let profile = cache::cached(&ctx).await?;
    let logo = profile
        .logo
        .as_ref()
        .ok_or_else(|| crate::errors::not_found_error("School logo was not set"))?;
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
                .header(header::CACHE_CONTROL, "private, must-revalidate")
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
        .header(header::CACHE_CONTROL, "private, must-revalidate")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .response()
        // Comparte el mismo `Arc` con la caché: no se copia el buffer de la imagen.
        .body(Body::from(Bytes::from_owner(logo.bytes.clone())))
        .map_err(Into::into)
}

fn actor(user: &CurrentUser) -> AuditActor {
    AuditActor::new(Some(user.0.sub), user.0.employee_id)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/school-profile", get(get_profile).patch(patch_profile))
        .add(
            "/school-profile/logo",
            get(get_logo).put(put_logo).delete(delete_logo),
        )
}
