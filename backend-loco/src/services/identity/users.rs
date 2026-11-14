//! Casos de uso de gestión de usuarios del dominio de identidad.

use loco_rs::{model::ModelError, prelude::*};
use uuid::Uuid;

use crate::models::{
    _entities::academic_audit_logs,
    users::{self, Model},
};

/// Actualiza el alias de acceso de un usuario y registra el cambio en
/// `academic_audit_logs` dentro de la misma transacción.
///
/// Valida la regla canónica del alias y la unicidad case-insensitive. No hay
/// cooldown en esta fase (ver ADR-0001).
///
/// # Errors
///
/// Cuando el alias es inválido, ya existe, el usuario no existe o falla la
/// persistencia.
pub async fn update_username(
    ctx: &AppContext,
    user_id: Uuid,
    new_username: &str,
    actor_user_id: Option<Uuid>,
) -> ModelResult<Model> {
    users::validate_username(new_username).map_err(|message| ModelError::msg(&message))?;
    let normalized = users::normalize_username(new_username);
    let txn = ctx.db.begin().await?;

    let current = users::Entity::find_by_id(user_id)
        .one(&txn)
        .await?
        .ok_or(ModelError::EntityNotFound)?;

    if current.username == normalized {
        return Ok(current);
    }

    if Model::username_exists(&txn, &normalized).await? {
        return Err(ModelError::EntityAlreadyExists);
    }

    let before = current.username.clone();
    let mut active: users::ActiveModel = current.into();
    active.username = ActiveValue::Set(normalized.clone());
    let updated = active.update(&txn).await.map_err(ModelError::from)?;

    academic_audit_logs::ActiveModel {
        actor_user_id: ActiveValue::Set(actor_user_id),
        entity_table: ActiveValue::Set("users".to_string()),
        entity_id: ActiveValue::Set(user_id),
        action: ActiveValue::Set("update_username".to_string()),
        before_data: ActiveValue::Set(Some(serde_json::json!({ "username": before }))),
        after_data: ActiveValue::Set(Some(serde_json::json!({ "username": normalized }))),
        ..Default::default()
    }
    .insert(&txn)
    .await
    .map_err(ModelError::from)?;

    txn.commit().await?;
    Ok(updated)
}
