//! Controlador de la identidad del plantel: HTTP fino.
//!
//! La lectura exige solo sesión autenticada; las mutaciones exigen
//! `SchoolProfileManage` (exclusivo de la Dirección). El logo nunca viaja en
//! JSON: se sirve por separado con ETag.

use axum::extract::{DefaultBodyLimit, Multipart, State};
use loco_rs::prelude::*;

use crate::{
    auth::CurrentUser,
    controllers::logo::render_logo,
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
    render_logo(profile.as_ref(), &headers, "private, must-revalidate")
}

fn actor(user: &CurrentUser) -> AuditActor {
    AuditActor::new(Some(user.0.sub), user.0.employee_id)
}

/// Tope explícito del cuerpo en la subida: 2 MB, por encima del límite de 1 MB
/// del validador de imagen, para no leer bodies gigantes antes de rechazarlos.
const MAX_LOGO_BODY_BYTES: usize = 2_000_000;

pub fn routes() -> Routes {
    let profile = Routes::new()
        .prefix("/api/v1")
        .add("/school-profile", get(get_profile).patch(patch_profile));
    let logo = Routes::new()
        .prefix("/api/v1")
        .add(
            "/school-profile/logo",
            get(get_logo).put(put_logo).delete(delete_logo),
        )
        .layer(DefaultBodyLimit::max(MAX_LOGO_BODY_BYTES));
    profile.merge(logo)
}
