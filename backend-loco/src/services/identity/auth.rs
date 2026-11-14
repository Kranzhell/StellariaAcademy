//! Casos de uso de autenticación del dominio de identidad.
//!
//! Reciben `AppContext` (DB, config, mailer) y DTOs de `views/`; devuelven
//! modelos o DTOs. No conocen extractores HTTP ni `StatusCode`: el controlador
//! extrae los claims, valida la forma y renderiza.

use loco_rs::{auth::jwt, model::ModelError, prelude::*};
use serde_json::Map;
use uuid::Uuid;

use crate::{
    errors,
    mailers::auth::AuthMailer,
    models::{
        _entities::{employees, sea_orm_active_enums::EmployeeType},
        users::{self, Model},
    },
    views::auth::{
        BootstrapParams, CurrentResponse, ForgotParams, LoginParams, LoginResponse, ResetParams,
    },
};

/// Crea el primer usuario del sistema (Director de facto) de forma idempotente
/// y segura ante concurrencia.
///
/// El advisory lock transaccional serializa dos bootstraps simultáneos: el
/// segundo espera, ve que ya existe un usuario y responde `409 bootstrap_done`.
///
/// # Errors
///
/// Cuando ya existe al menos un usuario o la persistencia falla.
pub async fn bootstrap(
    ctx: &AppContext,
    params: &BootstrapParams,
) -> Result<(Model, &'static str)> {
    let txn = ctx.db.begin().await?;
    users::acquire_bootstrap_lock(&txn).await?;

    if Model::any_exists(&txn).await? {
        return Err(errors::bootstrap_done());
    }

    let user = Model::insert_with_password(&txn, &params.username, &params.email, &params.password)
        .await?;
    txn.commit().await?;

    let role = resolve_role(&ctx.db, user.employee_id).await?;
    Ok((user, role))
}

/// Inicia sesión y firma el JWT con claims tipados.
///
/// `identifier` acepta email o alias de acceso. La verificación de relleno
/// iguala el tiempo de un email inexistente con el de una contraseña
/// incorrecta (anti-enumeración por timing).
///
/// # Errors
///
/// Credenciales inválidas, usuario inactivo o fallo al firmar el token.
pub async fn login(ctx: &AppContext, params: &LoginParams) -> Result<LoginResponse> {
    let user = match Model::find_by_identifier(&ctx.db, &params.identifier).await {
        Ok(user) => user,
        Err(ModelError::EntityNotFound) => {
            users::verify_dummy_password(&params.password);
            return Err(errors::invalid_credentials());
        }
        Err(err) => return Err(err.into()),
    };

    if !user.verify_password(&params.password) {
        return Err(errors::invalid_credentials());
    }

    if !matches!(
        user.status,
        crate::models::_entities::sea_orm_active_enums::UserStatus::Active
    ) {
        return Err(errors::inactive_user());
    }

    let role = resolve_role(&ctx.db, user.employee_id).await?;
    let jwt_config = ctx.config.get_jwt_config()?;
    let token = generate_jwt(&user, &jwt_config.secret, jwt_config.expiration, role)?;

    Ok(LoginResponse::new(
        &user,
        &token,
        role,
        jwt_config.expiration,
    ))
}

/// Genera un token de recuperación y lo envía por correo (stub en dev/test).
///
/// Nunca revela si el email existe: un email desconocido responde igual que
/// uno conocido.
///
/// # Errors
///
/// Cuando falla la persistencia del token o el envío del correo.
pub async fn forgot(ctx: &AppContext, params: &ForgotParams) -> Result<()> {
    let Ok(user) = Model::find_by_email(&ctx.db, &params.email).await else {
        return Ok(());
    };

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&ctx.db)
        .await?;

    AuthMailer::forgot_password(ctx, &user).await?;

    Ok(())
}

/// Restablece la contraseña con el token de recuperación.
///
/// Un token inexistente o expirado no revela nada: responde como éxito.
///
/// # Errors
///
/// Cuando falla la persistencia de la nueva contraseña.
pub async fn reset(ctx: &AppContext, params: &ResetParams) -> Result<()> {
    let Ok(user) = Model::find_by_reset_token(&ctx.db, &params.token).await else {
        tracing::info!("reset token not found");
        return Ok(());
    };

    user.into_active_model()
        .reset_password(&ctx.db, &params.password)
        .await?;

    Ok(())
}

/// Devuelve el usuario autenticado a partir de los claims del JWT.
///
/// # Errors
///
/// Cuando el usuario ya no existe o falla la consulta.
pub async fn current(ctx: &AppContext, user_id: Uuid, role: &str) -> Result<CurrentResponse> {
    let model = Model::find_by_id(&ctx.db, &user_id.to_string()).await?;
    Ok(CurrentResponse::new(&model, role))
}

/// Deriva el rol RBAC del usuario a partir de `employees.employee_type`.
///
/// Sin empleado vinculado (`employee_id = null`) el usuario es el Director de
/// facto del estado pre-wizard.
///
/// # Errors
///
/// Cuando el empleado vinculado no existe o falla la consulta.
pub async fn resolve_role(
    db: &DatabaseConnection,
    employee_id: Option<Uuid>,
) -> ModelResult<&'static str> {
    let Some(employee_id) = employee_id else {
        return Ok("director");
    };

    let employee = employees::Entity::find_by_id(employee_id)
        .one(db)
        .await?
        .ok_or(ModelError::EntityNotFound)?;

    Ok(match employee.employee_type {
        EmployeeType::Director => "director",
        EmployeeType::Coordinator => "coordinator",
        EmployeeType::Teacher => "teacher",
        EmployeeType::Administrative => "administrative",
    })
}

/// Firma un JWT con los claims tipados del sistema:
/// `sub` (UUID del usuario), `username`, `email`, `role` y `employee_id`.
fn generate_jwt(user: &Model, secret: &str, expiration: u64, role: &str) -> Result<String> {
    let mut claims = Map::new();
    claims.insert("username".to_string(), serde_json::json!(user.username));
    claims.insert("email".to_string(), serde_json::json!(user.email));
    claims.insert("role".to_string(), serde_json::json!(role));
    claims.insert(
        "employee_id".to_string(),
        match user.employee_id {
            Some(id) => serde_json::json!(id.to_string()),
            None => serde_json::Value::Null,
        },
    );

    jwt::JWT::new(secret)
        .generate_token(expiration, user.id.to_string(), claims)
        .map_err(|_| errors::internal_error())
}
