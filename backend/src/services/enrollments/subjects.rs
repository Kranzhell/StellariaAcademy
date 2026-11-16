//! Casos de uso de matrículas: materias.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, DbErr, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::AcademicStage,
        subjects::{ActiveModel, Model},
    },
    services::directory::{trimmed_opt, trimmed_text, unique_violation_constraint},
    services::enrollments::subject_scope::SubjectScope,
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
///
/// Con `stage` (y opcionalmente `level_number`) filtra por el alcance que
/// codifica `subjects.code`. El filtro se resuelve en Rust sobre el catálogo
/// activo —es pequeño y el alcance no es una columna— y luego se repagina el
/// vector para conservar el contrato de `Page`.
///
/// # Errors
///
/// `400 validation_error` si la etapa no es oficial o si `level_number` llega
/// sin `stage`.
pub async fn list(ctx: &AppContext, query: &ListSubjectsQuery) -> Result<Page<SubjectResponse>> {
    if query.stage.is_none() && query.level_number.is_none() {
        let page = Model::paginate_active(&ctx.db, &query.pagination, query.is_specialty).await?;
        return Ok(Page::from_query(page));
    }

    let stage = query
        .stage
        .as_deref()
        .map(parse_stage)
        .transpose()
        .map_err(errors::validation_error)?;
    if stage.is_none() && query.level_number.is_some() {
        return Err(errors::validation_error(
            "stage is required when level_number is provided",
        ));
    }

    let subjects: Vec<SubjectResponse> = Model::list_active(&ctx.db, query.is_specialty)
        .await?
        .into_iter()
        .filter(|subject| {
            let scope = SubjectScope::parse(subject.code.as_deref()).unwrap_or_default();
            match (stage, query.level_number) {
                (Some(stage), Some(level_number)) => scope.matches_level(stage, level_number),
                (Some(stage), None) => scope.matches_stage(stage),
                (None, _) => true,
            }
        })
        .map(SubjectResponse::from)
        .collect();

    Ok(paginate_items(subjects, &query.pagination))
}

/// Interpreta el `stage` recibido por la API.
fn parse_stage(raw: &str) -> Result<AcademicStage, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "preschool" => Ok(AcademicStage::Preschool),
        "primary" => Ok(AcademicStage::Primary),
        "high_school" => Ok(AcademicStage::HighSchool),
        other => Err(format!("invalid stage '{other}'")),
    }
}

/// Pagina en memoria un vector ya filtrado, conservando la metadata de Loco.
fn paginate_items<T>(items: Vec<T>, query: &loco_rs::model::query::PaginationQuery) -> Page<T> {
    let page = query.page.max(1);
    let page_size = query.page_size.max(1);
    let total_items = items.len() as u64;
    let total_pages = total_items.div_ceil(page_size);
    let start = (page - 1).saturating_mul(page_size).min(total_items) as usize;
    let items = items
        .into_iter()
        .skip(start)
        .take(page_size as usize)
        .collect();
    Page {
        items,
        page,
        page_size,
        total_pages,
        total_items,
    }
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
