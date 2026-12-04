
use loco_rs::model::query::PaginationQuery;
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, DbErr, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        guardians,
        student_guardians::{self, ActiveModel},
        students,
    },
    services::directory::{students as students_service, unique_violation_constraint},
    views::{
        common::Page,
        directory::{LinkGuardianRequest, StudentGuardianResponse, parse_relationship},
    },
};

pub async fn link(
    ctx: &AppContext,
    student_id: Uuid,
    req: &LinkGuardianRequest,
) -> Result<StudentGuardianResponse> {
    let relationship = parse_relationship(&req.relationship).map_err(errors::validation_error)?;
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();

    let txn = ctx.db.begin().await?;
    students::Model::find_active_by_id(&txn, student_id).await?;
    guardians::Model::find_active_by_id(&txn, req.guardian_id).await?;

    if req.is_primary
        && student_guardians::Model::count_primary_for_student(&txn, student_id).await? > 0
    {
        return Err(errors::business_conflict(
            "duplicate_primary_guardian",
            "This student already has a primary guardian",
        ));
    }

    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        student_id: ActiveValue::Set(student_id),
        guardian_id: ActiveValue::Set(req.guardian_id),
        relationship: ActiveValue::Set(relationship),
        is_primary: ActiveValue::Set(req.is_primary),
        can_pick_up: ActiveValue::Set(req.can_pick_up),
        receives_notifications: ActiveValue::Set(req.receives_notifications),
        created_at: ActiveValue::Set(now),
    }
    .insert(&txn)
    .await
    .map_err(map_link_error)?;
    txn.commit().await?;

    Ok(StudentGuardianResponse::from(&model))
}

pub async fn list_for_student(
    ctx: &AppContext,
    student_id: Uuid,
    query: &PaginationQuery,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<Page<StudentGuardianResponse>> {
    students::Model::find_active_by_id(&ctx.db, student_id).await?;
    students_service::ensure_visible(ctx, student_id, visible_course_ids).await?;
    let page = student_guardians::Model::paginate_for_student(&ctx.db, student_id, query).await?;
    Ok(Page::from_query(page))
}

pub async fn unlink(ctx: &AppContext, student_id: Uuid, guardian_id: Uuid) -> Result<()> {
    let deleted = student_guardians::Model::delete_link(&ctx.db, student_id, guardian_id).await?;
    if deleted == 0 {
        return Err(errors::not_found_error(
            "The guardian is not linked to this student",
        ));
    }
    Ok(())
}

pub(crate) fn map_link_error(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_student_guardian") => errors::business_conflict(
            "student_guardian_exists",
            "This guardian is already linked to this student",
        ),
        Some("ux_student_primary_guardian") => errors::business_conflict(
            "duplicate_primary_guardian",
            "This student already has a primary guardian",
        ),
        _ => err.into(),
    }
}
