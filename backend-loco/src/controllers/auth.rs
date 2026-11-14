use crate::{
    auth::CurrentUser,
    errors,
    mailers::auth::AuthMailer,
    models::{
        _entities::sea_orm_active_enums::UserStatus,
        users::{self, LoginParams},
    },
    views::auth::{BootstrapResponse, CurrentResponse, LoginResponse},
};
use axum::http::StatusCode;
use loco_rs::model::ModelError;
use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct ForgotParams {
    pub email: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ResetParams {
    pub token: String,
    pub password: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BootstrapParams {
    pub username: String,
    pub email: String,
    pub password: String,
}

/// Crea el primer usuario del sistema (Director de facto).
///
/// Idempotente: si ya existe al menos un usuario responde `409 bootstrap_done`.
/// El advisory lock transaccional del modelo cierra la carrera entre dos
/// bootstrap concurrentes. No devuelve token: el cliente inicia sesión después.
#[debug_handler]
async fn bootstrap(
    State(ctx): State<AppContext>,
    Json(params): Json<BootstrapParams>,
) -> Result<Response> {
    let register = users::RegisterParams {
        username: params.username,
        email: params.email,
        password: params.password,
    };

    users::validate_register_params(&register).map_err(errors::validation_error)?;

    let user = match users::Model::bootstrap(&ctx.db, &register).await {
        Ok(user) => user,
        Err(ModelError::EntityAlreadyExists) => return Err(errors::bootstrap_done()),
        Err(err) => return Err(err.into()),
    };

    let role = user.resolve_role(&ctx.db).await?;

    format::render()
        .status(StatusCode::CREATED)
        .json(BootstrapResponse::new(&user, role))
}

/// Inicia sesión y devuelve un JWT con claims tipados (`sub`, `username`,
/// `email`, `role`, `employee_id`).
///
/// `identifier` acepta el email o el alias de acceso (`username`). El rol se
/// deriva de `employees.employee_type`; mientras el Director no complete el
/// wizard (`employee_id = null`) el claim es `director`.
#[debug_handler]
async fn login(State(ctx): State<AppContext>, Json(params): Json<LoginParams>) -> Result<Response> {
    let user = match users::Model::find_by_identifier(&ctx.db, &params.identifier).await {
        Ok(user) => user,
        Err(ModelError::EntityNotFound) => {
            // Verificación de relleno: iguala el tiempo con el camino real y
            // evita enumerar usuarios por timing.
            users::verify_dummy_password(&params.password);
            return Err(errors::invalid_credentials());
        }
        Err(err) => return Err(err.into()),
    };

    if !user.verify_password(&params.password) {
        return Err(errors::invalid_credentials());
    }

    if !matches!(user.status, UserStatus::Active) {
        return Err(errors::inactive_user());
    }

    let role = user.resolve_role(&ctx.db).await?;
    let jwt_secret = ctx.config.get_jwt_config()?;
    let token = user
        .generate_jwt(
            &jwt_secret.secret,
            jwt_secret.expiration,
            role,
            user.employee_id,
        )
        .map_err(|_| errors::internal_error())?;

    format::json(LoginResponse::new(
        &user,
        &token,
        role,
        jwt_secret.expiration,
    ))
}

/// Genera un token de recuperación y envía el email (mailer stub en dev/test).
/// Nunca revela si el email existe.
#[debug_handler]
async fn forgot(
    State(ctx): State<AppContext>,
    Json(params): Json<ForgotParams>,
) -> Result<Response> {
    let Ok(user) = users::Model::find_by_email(&ctx.db, &params.email).await else {
        return format::json(());
    };

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&ctx.db)
        .await?;

    AuthMailer::forgot_password(&ctx, &user).await?;

    format::json(())
}

/// Restablece la contraseña con el token de recuperación.
#[debug_handler]
async fn reset(State(ctx): State<AppContext>, Json(params): Json<ResetParams>) -> Result<Response> {
    users::validate_password(&params.password).map_err(errors::validation_error)?;

    let Ok(user) = users::Model::find_by_reset_token(&ctx.db, &params.token).await else {
        tracing::info!("reset token not found");
        return format::json(());
    };

    user.into_active_model()
        .reset_password(&ctx.db, &params.password)
        .await?;

    format::json(())
}

/// Devuelve el usuario autenticado a partir de los claims tipados.
#[debug_handler]
async fn current(user: CurrentUser, State(ctx): State<AppContext>) -> Result<Response> {
    let model = users::Model::find_by_id(&ctx.db, &user.0.sub.to_string()).await?;
    format::json(CurrentResponse::new(&model, &user.0.role))
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1/auth")
        .add("/bootstrap", post(bootstrap))
        .add("/login", post(login))
        .add("/forgot", post(forgot))
        .add("/reset", post(reset))
        .add("/current", get(current))
}
