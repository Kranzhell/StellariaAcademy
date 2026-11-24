//! Casos de uso del calendario académico: niveles.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::AcademicStage,
        academic_levels::{ActiveModel as LevelActive, Model as AcademicLevel},
    },
    views::academic_calendar::AcademicLevelResponse,
};

/// Lista los nueve niveles impartidos, ordenados por etapa y número.
///
/// Los niveles de Bachillerato siguen sembrados en la base (`m0002`, apagados
/// por `m0004`) pero el filtro de `list_all` los deja fuera del contrato.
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
    if level.stage == AcademicStage::HighSchool {
        return Err(errors::not_found_error("Academic level was not found"));
    }
    Ok(AcademicLevelResponse::from(&level))
}

/// Habilita o deshabilita un nivel.
///
/// Los niveles se siembran con la migración: no se crean ni se borran, solo se
/// marca cuáles imparte el colegio. Los niveles fuera del alcance (Bachillerato)
/// no son visibles y responden `404`.
///
/// # Errors
///
/// `404` cuando el nivel no existe o está fuera del alcance.
pub async fn update_is_active(
    ctx: &AppContext,
    id: Uuid,
    is_active: bool,
) -> Result<AcademicLevelResponse> {
    let level = AcademicLevel::find_by_uuid(&ctx.db, id).await?;
    if level.stage == AcademicStage::HighSchool {
        return Err(errors::not_found_error("Academic level was not found"));
    }
    let mut active: LevelActive = level.into();
    active.is_active = ActiveValue::Set(is_active);
    let updated = active.update(&ctx.db).await?;
    Ok(AcademicLevelResponse::from(&updated))
}
