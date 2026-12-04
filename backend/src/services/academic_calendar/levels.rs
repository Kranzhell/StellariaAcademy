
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

pub async fn list(ctx: &AppContext) -> Result<Vec<AcademicLevelResponse>> {
    let levels = AcademicLevel::list_all(&ctx.db).await?;
    Ok(levels.iter().map(AcademicLevelResponse::from).collect())
}

pub async fn get(ctx: &AppContext, id: Uuid) -> Result<AcademicLevelResponse> {
    let level = AcademicLevel::find_by_uuid(&ctx.db, id).await?;
    if level.stage == AcademicStage::HighSchool {
        return Err(errors::not_found_error("Academic level was not found"));
    }
    Ok(AcademicLevelResponse::from(&level))
}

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
