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

/// Lista los 15 niveles sembrados, ordenados por etapa y número.
///
/// La etapa Bachillerato está apagada (Etapa 6): sus niveles se exponen con
/// `is_active = false` aunque `m0002` los haya sembrado activos.
///
/// # Errors
///
/// Cuando falla la consulta.
pub async fn list(ctx: &AppContext) -> Result<Vec<AcademicLevelResponse>> {
    let levels = AcademicLevel::list_all(&ctx.db).await?;
    Ok(levels
        .iter()
        .map(AcademicLevelResponse::from)
        .map(normalize)
        .collect())
}

/// Devuelve un nivel por id.
///
/// # Errors
///
/// Cuando no existe.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<AcademicLevelResponse> {
    let level = AcademicLevel::find_by_uuid(&ctx.db, id).await?;
    Ok(normalize(AcademicLevelResponse::from(&level)))
}

/// Habilita o deshabilita un nivel.
///
/// Los niveles se siembran con la migración: no se crean ni se borran, solo se
/// marca cuáles imparte el colegio. Bachillerato está apagado (Etapa 6): sus
/// niveles no se pueden activar.
///
/// # Errors
///
/// `404` cuando el nivel no existe; `409 high_school_stage_disabled` cuando el
/// nivel pertenece a Bachillerato.
pub async fn update_is_active(
    ctx: &AppContext,
    id: Uuid,
    is_active: bool,
) -> Result<AcademicLevelResponse> {
    let level = AcademicLevel::find_by_uuid(&ctx.db, id).await?;
    if level.stage == AcademicStage::HighSchool {
        return Err(errors::high_school_stage_disabled());
    }
    let mut active: LevelActive = level.into();
    active.is_active = ActiveValue::Set(is_active);
    let updated = active.update(&ctx.db).await?;
    Ok(AcademicLevelResponse::from(&updated))
}

/// Fuerza `is_active = false` en los niveles de Bachillerato.
///
/// `m0002` sembró esos niveles activos y las migraciones no se tocan; el
/// apagado de la etapa se aplica en la capa de servicio.
fn normalize(mut level: AcademicLevelResponse) -> AcademicLevelResponse {
    if level.stage == "high_school" {
        level.is_active = false;
    }
    level
}
