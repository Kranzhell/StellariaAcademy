
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue};
use uuid::Uuid;

use serde::Serialize;

use crate::{
    core::enums::{academic_stage_to_str, grading_regime_to_str},
    errors,
    models::{
        _entities::{academic_levels, sea_orm_active_enums::AcademicStage},
        academic_levels::{ActiveModel as LevelActive, Model as AcademicLevel},
    },
};

#[derive(Debug, Serialize)]
pub struct AcademicLevelResponse {
    pub id: Uuid,
    pub level_number: i16,
    pub name: String,
    pub stage: String,
    pub grading_regime: String,
    pub stage_order: i16,
    pub is_active: bool,
}

impl From<&academic_levels::Model> for AcademicLevelResponse {
    fn from(model: &academic_levels::Model) -> Self {
        Self {
            id: model.id,
            level_number: model.level_number,
            name: model.name.clone(),
            stage: academic_stage_to_str(model.stage).to_string(),
            grading_regime: grading_regime_to_str(model.grading_regime).to_string(),
            stage_order: model.stage_order,
            is_active: model.is_active,
        }
    }
}

impl From<academic_levels::Model> for AcademicLevelResponse {
    fn from(model: academic_levels::Model) -> Self {
        Self::from(&model)
    }
}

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
