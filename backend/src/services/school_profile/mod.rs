//! Identidad del plantel: membrete y logo configurables por la Dirección.
//!
//! `cache` mantiene la fila singleton en memoria, dentro de `shared_store`, de
//! modo que ni los boletines Typst ni los endpoints HTTP repiten la consulta a
//! PostgreSQL. Las mutaciones transaccionales viven en este módulo.

pub mod cache;

use std::sync::Arc;

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait, QuerySelect, TransactionTrait};
use typst::foundations::Bytes;
use typst::visualize::{ExchangeFormat, RasterFormat, RasterImage};
use uuid::Uuid;

pub use cache::{CachedSchoolProfile, LogoAsset, SchoolProfileCache};

use crate::{
    errors,
    services::audit::{self, AuditActor, AuditEvent},
    views::school_profile::{UpdateSchoolProfileRequest, normalized_tax_id, optional_text},
};

/// Id lógico usado en la auditoría de la fila singleton (`id` es `smallint`).
const AUDIT_ENTITY_ID: Uuid = Uuid::from_u128(1);

const MAX_LOGO_BYTES: usize = 1_000_000;
const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const JPEG_MAGIC: [u8; 3] = [0xFF, 0xD8, 0xFF];

/// Actualiza los textos del membrete en una transacción y refresca la caché
/// directamente desde el `Model` persistido, sin un `SELECT` extra.
///
/// # Errors
///
/// `400 validation_error` si el payload no pasó validación; error de BD.
pub async fn update_texts(
    ctx: &AppContext,
    req: &UpdateSchoolProfileRequest,
    actor: &AuditActor,
) -> Result<Arc<CachedSchoolProfile>> {
    let trimmed = req.trimmed();
    let txn = ctx.db.begin().await?;
    let current = crate::models::school_profile::Entity::find_by_id(
        crate::models::school_profile::SCHOOL_PROFILE_ID,
    )
    .lock_exclusive()
    .one(&txn)
    .await?
    .ok_or_else(|| errors::not_found_error("School profile was not found"))?;

    let before = snapshot(&current);
    let mut active: crate::models::school_profile::ActiveModel = current.into();
    if let Some(value) = trimmed.country_header {
        active.country_header = ActiveValue::Set(value);
    }
    if let Some(value) = trimmed.school_name {
        active.school_name = ActiveValue::Set(optional_text(Some(value)));
    }
    if let Some(value) = trimmed.ministry_header {
        active.ministry_header = ActiveValue::Set(value);
    }
    if let Some(value) = trimmed.tax_id {
        active.tax_id = ActiveValue::Set(normalized_tax_id(Some(value)));
    }
    if let Some(value) = trimmed.dea_code {
        active.dea_code = ActiveValue::Set(optional_text(Some(value)));
    }
    if let Some(value) = trimmed.location {
        active.location = ActiveValue::Set(optional_text(Some(value)));
    }
    active.updated_at = ActiveValue::Set(chrono::Utc::now().into());
    let saved = active.update(&txn).await?;

    audit::record(
        &txn,
        actor,
        &AuditEvent::new(
            "school_profile",
            AUDIT_ENTITY_ID,
            audit::action::SCHOOL_PROFILE_UPDATED,
        )
        .before(before)
        .after(snapshot(&saved)),
    )
    .await?;
    txn.commit().await?;

    Ok(cache::replace(ctx, &saved).await)
}

/// Guarda el logo tras validar magic bytes **y decodificación real** con las
/// utilidades raster de Typst: un archivo truncado no puede romper el PDF.
///
/// # Errors
///
/// `400 validation_error` si el tipo, tamaño o contenido no son válidos.
pub async fn set_logo(
    ctx: &AppContext,
    bytes: Vec<u8>,
    actor: &AuditActor,
) -> Result<Arc<CachedSchoolProfile>> {
    let mime = validate_logo(&bytes).map_err(errors::validation_error)?;
    let txn = ctx.db.begin().await?;
    let current = crate::models::school_profile::Entity::find_by_id(
        crate::models::school_profile::SCHOOL_PROFILE_ID,
    )
    .lock_exclusive()
    .one(&txn)
    .await?
    .ok_or_else(|| errors::not_found_error("School profile was not found"))?;

    let before = snapshot(&current);
    let mut active: crate::models::school_profile::ActiveModel = current.into();
    active.logo_bytes = ActiveValue::Set(Some(bytes));
    active.logo_mime_type = ActiveValue::Set(Some(mime.to_owned()));
    active.updated_at = ActiveValue::Set(chrono::Utc::now().into());
    let saved = active.update(&txn).await?;

    audit::record(
        &txn,
        actor,
        &AuditEvent::new(
            "school_profile",
            AUDIT_ENTITY_ID,
            audit::action::SCHOOL_PROFILE_LOGO_UPDATED,
        )
        .before(before)
        .after(snapshot(&saved)),
    )
    .await?;
    txn.commit().await?;

    Ok(cache::replace(ctx, &saved).await)
}

/// Quita el logo y actualiza la caché con el `Model` persistido.
///
/// # Errors
///
/// Error de BD o auditoría.
pub async fn clear_logo(ctx: &AppContext, actor: &AuditActor) -> Result<Arc<CachedSchoolProfile>> {
    let txn = ctx.db.begin().await?;
    let current = crate::models::school_profile::Entity::find_by_id(
        crate::models::school_profile::SCHOOL_PROFILE_ID,
    )
    .lock_exclusive()
    .one(&txn)
    .await?
    .ok_or_else(|| errors::not_found_error("School profile was not found"))?;

    let before = snapshot(&current);
    let mut active: crate::models::school_profile::ActiveModel = current.into();
    active.logo_bytes = ActiveValue::Set(None);
    active.logo_mime_type = ActiveValue::Set(None);
    active.updated_at = ActiveValue::Set(chrono::Utc::now().into());
    let saved = active.update(&txn).await?;

    audit::record(
        &txn,
        actor,
        &AuditEvent::new(
            "school_profile",
            AUDIT_ENTITY_ID,
            audit::action::SCHOOL_PROFILE_LOGO_REMOVED,
        )
        .before(before)
        .after(snapshot(&saved)),
    )
    .await?;
    txn.commit().await?;

    Ok(cache::replace(ctx, &saved).await)
}

/// Valida tamaño, magic bytes y decodificación; devuelve el MIME real.
///
/// # Errors
///
/// Mensaje listo para `400 validation_error`.
pub fn validate_logo(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.is_empty() {
        return Err("logo file is empty".to_owned());
    }
    if bytes.len() > MAX_LOGO_BYTES {
        return Err("logo file exceeds the 1 MB limit".to_owned());
    }
    let format = ExchangeFormat::detect(bytes)
        .filter(|format| matches!(format, ExchangeFormat::Png | ExchangeFormat::Jpg))
        .ok_or_else(|| "logo must be a PNG or JPEG image".to_owned())?;
    let (mime, magic_ok) = match format {
        ExchangeFormat::Png => ("image/png", bytes.starts_with(&PNG_MAGIC)),
        ExchangeFormat::Jpg => ("image/jpeg", bytes.starts_with(&JPEG_MAGIC)),
        _ => return Err("logo must be a PNG or JPEG image".to_owned()),
    };
    if !magic_ok {
        return Err("logo has an invalid image signature".to_owned());
    }
    RasterImage::plain(Bytes::new(bytes.to_vec()), RasterFormat::Exchange(format))
        .map_err(|error| format!("logo image cannot be decoded: {error}"))?;
    Ok(mime)
}

fn snapshot(model: &crate::models::school_profile::Model) -> serde_json::Value {
    serde_json::json!({
        "country_header": model.country_header,
        "school_name": model.school_name,
        "ministry_header": model.ministry_header,
        "tax_id": model.tax_id,
        "dea_code": model.dea_code,
        "location": model.location,
        "has_logo": model.logo_bytes.is_some(),
        "logo_mime_type": model.logo_mime_type,
        "updated_at": model.updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_1X1: [u8; 69] = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8,
        0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0xc9, 0xfe, 0x92, 0xef, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn accepts_a_real_png() {
        assert_eq!(validate_logo(&PNG_1X1).expect("PNG válido"), "image/png");
    }

    #[test]
    fn rejects_truncated_and_non_raster_images() {
        let truncated = &PNG_1X1[..40];
        assert!(validate_logo(truncated).is_err());
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>";
        assert!(validate_logo(svg).is_err());
        let oversized = vec![0_u8; MAX_LOGO_BYTES + 1];
        assert!(validate_logo(&oversized).is_err());
    }
}
