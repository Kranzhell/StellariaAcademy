//! Casos de uso del calendario académico: niveles.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue};
use uuid::Uuid;

use crate::{
    models::academic_levels::{ActiveModel as LevelActive, Model as AcademicLevel},
    views::academic_calendar::AcademicLevelResponse,
};

/// Lista los 15 niveles sembrados, ordenados por etapa y número.
///
/// # Errors
///
/// Cuando falla la consulta.
pub async fn list(ctx: &AppContext) -> Result<Vec<AcademicLevelResponse>> {
    let levels = AcademicLevel::list_all(&ctx.db).await?;
    Ok(levels.iter().map(AcademicLevelResponse::from).collect())
}

/// Devuelve un nivel por id.
///
/// # Errors
///
/// Cuando no existe.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<AcademicLevelResponse> {
    let level = AcademicLevel::find_by_uuid(&ctx.db, id).await?;
    Ok(AcademicLevelResponse::from(&level))
}

/// Habilita o deshabilita un nivel.
///
/// Los niveles se siembran con la migración: no se crean ni se borran, solo se
/// marca cuáles imparte el colegio.
///
/// # Errors
///
/// Cuando el nivel no existe o falla la actualización.
pub async fn update_is_active(
    ctx: &AppContext,
    id: Uuid,
    is_active: bool,
) -> Result<AcademicLevelResponse> {
    let level = AcademicLevel::find_by_uuid(&ctx.db, id).await?;
    let mut active: LevelActive = level.into();
    active.is_active = ActiveValue::Set(is_active);
    let updated = active.update(&ctx.db).await?;
    Ok(AcademicLevelResponse::from(&updated))
}
