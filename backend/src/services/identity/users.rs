//! Casos de uso de gestión de usuarios del dominio de identidad.

use loco_rs::{model::ModelError, prelude::*};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::academic_audit_logs,
        employees,
        users::{self, Model},
    },
    services::directory::unique_violation_constraint,
    views::{
        common::Page,
        users::{CreateUserRequest, ListUsersQuery, ResetUserPasswordRequest, UserResponse},
    },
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

/// Habilita el acceso al sistema de un empleado existente.
///
/// El alias y el email se normalizan y validan con las mismas reglas que
/// `/auth/bootstrap`; la cuenta queda vinculada por `employee_id` y el rol
/// efectivo se deriva de `employee_type` al iniciar sesión.
///
/// # Errors
///
/// `404` si el empleado no existe o está borrado; `409
/// employee_already_has_user`, `username_taken` o `email_taken`; error de
/// persistencia en otro caso.
pub async fn create(ctx: &AppContext, req: &CreateUserRequest) -> Result<UserResponse> {
    let txn = ctx.db.begin().await?;

    let employee = employees::Entity::find_by_id(req.employee_id)
        .filter(employees::Column::DeletedAt.is_null())
        .one(&txn)
        .await?
        .ok_or_else(|| errors::not_found_error("Employee not found"))?;

    if Model::find_by_employee_id(&txn, employee.id)
        .await?
        .is_some()
    {
        return Err(errors::business_conflict(
            "employee_already_has_user",
            "This employee already has a user account",
        ));
    }

    let username = users::normalize_username(&req.username);
    let email = users::normalize_email(&req.email);
    if Model::username_exists(&txn, &username).await? {
        return Err(errors::username_taken());
    }
    if Model::email_exists(&txn, &email).await? {
        return Err(errors::email_taken());
    }

    let user =
        Model::insert_with_password(&txn, &username, &email, &req.password, Some(employee.id))
            .await
            .map_err(map_user_insert_violation)?;
    txn.commit().await?;

    Ok(UserResponse::new(&user))
}

/// Lista cuentas paginadas, con filtro opcional por empleado.
///
/// # Errors
///
/// Cuando falla la consulta paginada.
pub async fn list(ctx: &AppContext, query: &ListUsersQuery) -> Result<Page<UserResponse>> {
    let page = Model::paginate(&ctx.db, &query.pagination, query.employee_id).await?;
    Ok(Page::from_query(page))
}

/// Devuelve una cuenta por id.
///
/// # Errors
///
/// `404` si no existe.
pub async fn get(ctx: &AppContext, user_id: Uuid) -> Result<UserResponse> {
    let user = users::Entity::find_by_id(user_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("User not found"))?;
    Ok(UserResponse::new(&user))
}

/// Restablece la contraseña de una cuenta (reset administrativo directo).
///
/// Invalida cualquier token de recuperación pendiente.
///
/// # Errors
///
/// `404` si la cuenta no existe; error de persistencia en otro caso.
pub async fn reset_password(
    ctx: &AppContext,
    user_id: Uuid,
    req: &ResetUserPasswordRequest,
) -> Result<UserResponse> {
    let user = Model::find_by_id(&ctx.db, &user_id.to_string())
        .await
        .map_err(|err| match err {
            ModelError::EntityNotFound => errors::not_found_error("User not found"),
            other => other.into(),
        })?;

    let updated = user
        .into_active_model()
        .reset_password(&ctx.db, &req.password)
        .await?;
    Ok(UserResponse::new(&updated))
}

/// Traduce las violaciones de unicidad de `users` a `409` estables.
pub(crate) fn map_user_insert_violation(err: ModelError) -> Error {
    match err {
        ModelError::DbErr(db_err) => {
            let constraint = unique_violation_constraint(&db_err).map(str::to_string);
            match constraint.as_deref() {
                Some("ux_users_username_lower") => errors::username_taken(),
                Some("ux_users_email_lower") => errors::email_taken(),
                Some("users_employee_id_key") => errors::business_conflict(
                    "employee_already_has_user",
                    "This employee already has a user account",
                ),
                _ => db_err.into(),
            }
        }
        other => other.into(),
    }
}
