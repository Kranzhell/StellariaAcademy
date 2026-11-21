//! Casos de uso del directorio: representantes.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        guardians::{self, ActiveModel},
        people,
    },
    services::directory::{resolve_or_create_person, trimmed_opt, trimmed_text},
    views::{
        common::Page,
        directory::{
            CreateGuardianRequest, GuardianResponse, ListGuardiansQuery, UpdateGuardianRequest,
        },
    },
};

/// Crea un representante reutilizando una persona o creando una nueva en la
/// misma transacción.
///
/// # Errors
///
/// `400` si los datos no son válidos; `404` si `person_id` no existe;
/// `409 person_already_guardian`.
pub async fn create(ctx: &AppContext, req: &CreateGuardianRequest) -> Result<GuardianResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();

    let txn = ctx.db.begin().await?;
    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;

    if guardians::Model::exists_for_person(&txn, person_id).await? {
        return Err(errors::business_conflict(
            "person_already_guardian",
            "This person is already registered as a guardian",
        ));
    }

    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        person_id: ActiveValue::Set(person_id),
        occupation: ActiveValue::Set(trimmed_opt(&req.occupation)),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;
    txn.commit().await?;

    let person = people::Model::find_active_by_id(&ctx.db, person_id).await?;
    Ok(GuardianResponse::from_parts(&model, &person))
}

/// Lista representantes activos paginados.
pub async fn list(ctx: &AppContext, query: &ListGuardiansQuery) -> Result<Page<GuardianResponse>> {
    let page = guardians::Model::paginate_directory(&ctx.db, &query.pagination, query.q.as_deref())
        .await?;
    Ok(Page::map(page, |(guardian, person)| {
        let person = person.expect("guardian.person_id is NOT NULL and FK-enforced");
        GuardianResponse::from_parts(&guardian, &person)
    }))
}

/// Devuelve un representante activo por id.
///
/// # Errors
///
/// `404` si no existe o está borrado.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<GuardianResponse> {
    let (guardian, person) = guardians::Model::find_active_with_person(&ctx.db, id).await?;
    Ok(GuardianResponse::from_parts(&guardian, &person))
}

/// Edita la ocupación de un representante activo. Cadena vacía la limpia.
///
/// # Errors
///
/// `404` si no existe.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateGuardianRequest,
) -> Result<GuardianResponse> {
    let (model, person) = guardians::Model::find_active_with_person(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    if let Some(occupation) = req.occupation.as_deref() {
        active.occupation = ActiveValue::Set(trimmed_text(occupation));
    }
    let updated = active.update(&ctx.db).await?;
    Ok(GuardianResponse::from_parts(&updated, &person))
}

/// Aplica soft-delete a un representante activo.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrado.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let (model, _person) = guardians::Model::find_active_with_person(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}
