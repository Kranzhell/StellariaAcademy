//! Casos de uso de horarios: aulas.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, DbErr, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::classrooms::{ActiveModel, Model},
    services::directory::{trimmed_opt, unique_violation_constraint},
    views::{
        common::Page,
        scheduling::{
            ClassroomResponse, CreateClassroomRequest, DEFAULT_CLASSROOM_CAPACITY,
            ListClassroomsQuery, UpdateClassroomRequest,
        },
    },
};

/// Crea un aula. `capacity` toma el valor recibido o el default de 30.
///
/// # Errors
///
/// `409 classroom_code_taken` si el código ya existe.
pub async fn create(ctx: &AppContext, req: &CreateClassroomRequest) -> Result<ClassroomResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        code: ActiveValue::Set(req.code.trim().to_string()),
        name: ActiveValue::Set(trimmed_opt(&req.name)),
        capacity: ActiveValue::Set(req.capacity.unwrap_or(DEFAULT_CLASSROOM_CAPACITY)),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await
    .map_err(map_classroom_unique)?;
    txn.commit().await?;
    Ok(ClassroomResponse::from(&model))
}

/// Lista aulas activas paginadas (`page`/`page_size`).
pub async fn list(
    ctx: &AppContext,
    query: &ListClassroomsQuery,
) -> Result<Page<ClassroomResponse>> {
    let page = Model::paginate_active(&ctx.db, &query.pagination, query.q.as_deref()).await?;
    Ok(Page::from_query(page))
}

/// Devuelve un aula activa por id.
///
/// # Errors
///
/// `404` si no existe o está borrada.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<ClassroomResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    Ok(ClassroomResponse::from(&model))
}

/// Edita un aula activa. `name: null` limpia el nombre.
///
/// # Errors
///
/// `404` si no existe o está borrada; `409 classroom_code_taken`.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateClassroomRequest,
) -> Result<ClassroomResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    if let Some(code) = req.code.as_deref() {
        active.code = ActiveValue::Set(code.trim().to_string());
    }
    if let Some(name) = req.name.as_ref() {
        active.name = ActiveValue::Set(trimmed_opt(name));
    }
    if let Some(capacity) = req.capacity {
        active.capacity = ActiveValue::Set(capacity);
    }
    let updated = active.update(&ctx.db).await.map_err(map_classroom_unique)?;
    Ok(ClassroomResponse::from(&updated))
}

/// Aplica soft-delete a un aula activa.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrada.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}

/// Traduce la violación del índice único de aulas (el código es único en toda
/// la tabla, también frente a aulas borradas lógicamente).
fn map_classroom_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("classrooms_code_key") => errors::business_conflict(
            "classroom_code_taken",
            "A classroom with this code already exists",
        ),
        _ => err.into(),
    }
}
