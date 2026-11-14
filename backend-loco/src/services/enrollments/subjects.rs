//! Casos de uso de matrículas: materias.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, DbErr, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::subjects::{ActiveModel, Model},
    services::directory::{trimmed_opt, trimmed_text, unique_violation_constraint},
    views::{
        common::Page,
        enrollments::{
            CreateSubjectRequest, ListSubjectsQuery, SubjectResponse, UpdateSubjectRequest,
        },
    },
};

/// Crea una materia. La escala de calificación no se persiste: se deriva de la
/// etapa del nivel del curso.
///
/// # Errors
///
/// `409 subject_code_taken` / `409 subject_name_taken` si hay duplicados
/// activos.
pub async fn create(ctx: &AppContext, req: &CreateSubjectRequest) -> Result<SubjectResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        code: ActiveValue::Set(trimmed_opt(&req.code)),
        name: ActiveValue::Set(req.name.trim().to_string()),
        is_specialty: ActiveValue::Set(req.is_specialty),
        report_card_order: ActiveValue::Set(req.report_card_order),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await
    .map_err(map_subject_unique)?;
    txn.commit().await?;
    Ok(SubjectResponse::from(&model))
}

/// Lista materias activas paginadas (`page`/`page_size`).
pub async fn list(ctx: &AppContext, query: &ListSubjectsQuery) -> Result<Page<SubjectResponse>> {
    let page = Model::paginate_active(&ctx.db, &query.pagination, query.is_specialty).await?;
    Ok(Page::from_query(page))
}

/// Devuelve una materia activa por id.
///
/// # Errors
///
/// `404` si no existe o está borrada.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<SubjectResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    Ok(SubjectResponse::from(&model))
}

/// Edita una materia activa. `code: Some("")` limpia el código.
///
/// # Errors
///
/// `404` si no existe; `409 subject_code_taken` / `409 subject_name_taken`.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateSubjectRequest,
) -> Result<SubjectResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    if let Some(code) = req.code.as_deref() {
        active.code = ActiveValue::Set(trimmed_text(code));
    }
    if let Some(name) = req.name.as_deref() {
        active.name = ActiveValue::Set(name.trim().to_string());
    }
    if let Some(is_specialty) = req.is_specialty {
        active.is_specialty = ActiveValue::Set(is_specialty);
    }
    if let Some(report_card_order) = req.report_card_order {
        active.report_card_order = ActiveValue::Set(Some(report_card_order));
    }
    let updated = active.update(&ctx.db).await.map_err(map_subject_unique)?;
    Ok(SubjectResponse::from(&updated))
}

/// Aplica soft-delete a una materia activa.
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

/// Traduce las violaciones de los índices únicos de `subjects`.
fn map_subject_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_subjects_code_active") => errors::business_conflict(
            "subject_code_taken",
            "A subject with this code already exists",
        ),
        Some("ux_subjects_name_active") => errors::business_conflict(
            "subject_name_taken",
            "A subject with this name already exists",
        ),
        _ => err.into(),
    }
}
