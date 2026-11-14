use crate::{
    auth::CurrentUser,
    errors,
    mailers::auth::AuthMailer,
    models::{
        _entities::sea_orm_active_enums::UserStatus,
        users::{self, LoginParams},
    },
    views::auth::{CurrentResponse, LoginResponse},
};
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

/// Rol provisional del usuario mientras no exista el wizard del director.
///
/// Fase 0: solo puede existir el usuario creado por bootstrap, que es el
/// Director de facto. En Fase 1 el rol se deriva de `employees.employee_type`
/// consultando el empleado vinculado (`users.employee_id`).
fn provisional_role(_user: &users::Model) -> &'static str {
    "director"
}

/// Inicia sesión y devuelve un JWT con claims tipados (`sub`, `email`, `role`,
/// `employee_id`).
#[debug_handler]
async fn login(State(ctx): State<AppContext>, Json(params): Json<LoginParams>) -> Result<Response> {
    let Ok(user) = users::Model::find_by_email(&ctx.db, &params.email).await else {
        tracing::debug!(
            email = params.email,
            "login attempt with non-existent email"
        );
        return Err(errors::invalid_credentials());
    };

    if !user.verify_password(&params.password) {
        return Err(errors::invalid_credentials());
    }

    if !matches!(user.status, UserStatus::Active) {
        return Err(errors::inactive_user());
    }

    let role = provisional_role(&user);
    let jwt_secret = ctx.config.get_jwt_config()?;
    let token = user
        .generate_jwt(
            &jwt_secret.secret,
            jwt_secret.expiration,
            role,
            user.employee_id,
        )
        .map_err(|_| errors::internal_error())?;

    format::json(LoginResponse::new(&user, &token, role))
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
        .add("/login", post(login))
        .add("/forgot", post(forgot))
        .add("/reset", post(reset))
        .add("/current", get(current))
}
