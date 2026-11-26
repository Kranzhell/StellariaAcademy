//! Casos de uso de autenticación del dominio de identidad.
//!
//! Reciben `AppContext` (DB, config, mailer) y DTOs de `views/`; devuelven
//! modelos o DTOs. No conocen extractores HTTP ni `StatusCode`: el controlador
//! extrae los claims, valida la forma y renderiza.

use loco_rs::{auth::jwt, config::Mailer, model::ModelError, prelude::*};
use sea_orm::{ActiveModelTrait, ActiveValue, entity::prelude::DateTimeWithTimeZone};
use serde_json::Map;
use uuid::Uuid;

use crate::{
    errors,
    mailers::auth::AuthMailer,
    models::{
        _entities::{
            employees,
            sea_orm_active_enums::{EmployeeType, GenderType, UserStatus},
        },
        people,
        users::{self, Model},
    },
    services::school_profile::cache,
    views::{
        auth::{
            BootstrapParams, ChangePasswordRequest, CurrentResponse, ForgotParams, LoginParams,
            LoginResponse, PublicContextResponse, ResetParams,
        },
        directory::parse_document_type,
    },
};

/// Crea el primer usuario del sistema (Director de facto) de forma idempotente
/// y segura ante concurrencia.
///
/// En una sola transacción crea la persona, el empleado
/// (`employee_type = 'director'`) y el usuario ya vinculado por `employee_id`:
/// el Director nace completo y no hay estado intermedio pre-wizard. El
/// `people.email` hereda el email de acceso.
///
/// El advisory lock transaccional serializa dos bootstraps simultáneos: el
/// segundo espera, ve que ya existe un usuario y responde `409 bootstrap_done`.
///
/// # Errors
///
/// Cuando ya existe al menos un usuario, el documento no es válido o la
/// persistencia falla.
pub async fn bootstrap(
    ctx: &AppContext,
    params: &BootstrapParams,
) -> Result<(Model, &'static str)> {
    // Cerrado tras el setup inicial: se comprueba antes de abrir la transacción.
    if !crate::app_settings::bootstrap_enabled(ctx) {
        return Err(errors::bootstrap_disabled());
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    users::acquire_bootstrap_lock(&txn).await?;

    if Model::any_exists(&txn).await? {
        return Err(errors::bootstrap_done());
    }

    let document_type = params
        .document_type
        .as_deref()
        .map(parse_document_type)
        .transpose()
        .map_err(errors::validation_error)?;
    let document_number = match (document_type, params.document_number.as_deref()) {
        (Some(document_type), Some(raw)) => Some(people::normalize_document(document_type, raw)),
        _ => None,
    };

    let person = people::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        first_names: ActiveValue::Set(params.first_names.trim().to_string()),
        last_names: ActiveValue::Set(params.last_names.trim().to_string()),
        document_type: ActiveValue::Set(document_type),
        document_number: ActiveValue::Set(document_number),
        birth_date: ActiveValue::Set(None),
        gender: ActiveValue::Set(GenderType::Unspecified),
        address: ActiveValue::Set(None),
        phone: ActiveValue::Set(None),
        email: ActiveValue::Set(Some(users::normalize_email(&params.email))),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;

    let employee = employees::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        person_id: ActiveValue::Set(person.id),
        employee_code: ActiveValue::Set(None),
        employee_type: ActiveValue::Set(EmployeeType::Director),
        position: ActiveValue::Set(None),
        specialty: ActiveValue::Set(None),
        hired_on: ActiveValue::Set(Some(chrono::Local::now().date_naive())),
        ended_on: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;

    let user = Model::insert_with_password(
        &txn,
        &params.username,
        &params.email,
        &params.password,
        Some(employee.id),
    )
    .await?;
    txn.commit().await?;

    let role = resolve_role(&ctx.db, user.employee_id).await?;
    Ok((user, role))
}

/// Indica si hay SMTP realmente utilizable, sin exponer host ni credenciales.
///
/// Función pura y unit-testeable: un mailer en modo stub, sin bloque `smtp`,
/// con `enable: false` o con un host vacío nunca cuenta como configurado.
#[must_use]
pub fn smtp_configured(mailer: Option<&Mailer>) -> bool {
    mailer.is_some_and(|mailer| {
        !mailer.stub
            && mailer
                .smtp
                .as_ref()
                .is_some_and(|smtp| smtp.enable && !smtp.host.trim().is_empty())
    })
}

/// Contexto público del asistente de configuración: estado de la instalación,
/// disponibilidad de SMTP y encabezado del plantel (sin secretos ni bytes).
///
/// # Errors
///
/// Cuando falla la consulta de usuarios o la carga de la caché del perfil.
pub async fn public_context(ctx: &AppContext) -> Result<PublicContextResponse> {
    let initialized = Model::any_exists(&ctx.db).await?;
    let smtp_configured = smtp_configured(ctx.config.mailer.as_ref());

    let profile = cache::cached(ctx).await?;
    let logo = if profile.has_logo() {
        Some((profile.etag(), "/api/v1/auth/public-logo".to_owned()))
    } else {
        None
    };

    let setup_available = !initialized && crate::app_settings::bootstrap_enabled(ctx);

    Ok(PublicContextResponse::new(
        initialized,
        smtp_configured,
        profile.school_name.clone(),
        logo,
        setup_available,
    ))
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

/// Cambia la contraseña del usuario autenticado.
///
/// Verifica la contraseña actual antes de re-hashear la nueva. Un fallo de
/// credencial responde `400 invalid_current_password`: el interceptor de
/// sesión del frontend solo cierra la sesión con `401` (salvo login/bootstrap),
/// así que un `401` aquí desloguearía al usuario por un simple error de tecleo.
/// Reutilizar la contraseña vigente se rechaza con `400 password_not_changed`.
/// El JWT en curso no se invalida: el cambio surte efecto en el próximo login.
///
/// # Errors
///
/// Cuando la contraseña actual no coincide, la nueva es igual, el usuario no
/// existe o falla la persistencia.
pub async fn change_password(
    ctx: &AppContext,
    user_id: Uuid,
    req: &ChangePasswordRequest,
) -> Result<()> {
    let model = Model::find_by_id(&ctx.db, &user_id.to_string()).await?;

    // La contraseña actual incorrecta es un error de validación (400), no de
    // autenticación (401): el token presentado es perfectamente válido.
    if !model.verify_password(&req.current_password) {
        return Err(errors::business_rule(
            "invalid_current_password",
            "Current password is incorrect",
        ));
    }
    if model.verify_password(&req.new_password) {
        return Err(errors::business_rule(
            "password_not_changed",
            "New password must be different from the current one",
        ));
    }

    model
        .into_active_model()
        .change_password(&ctx.db, &req.new_password)
        .await?;
    Ok(())
}

/// Devuelve el usuario autenticado a partir de los claims del JWT, con el
/// perfil legal (persona) y laboral (empleado) resueltos desde la base.
///
/// # Errors
///
/// Cuando el usuario ya no existe o falla la consulta.
pub async fn current(ctx: &AppContext, user_id: Uuid, role: &str) -> Result<CurrentResponse> {
    let model = Model::find_by_id(&ctx.db, &user_id.to_string()).await?;

    let employee = match model.employee_id {
        Some(employee_id) => {
            employees::Entity::find_by_id(employee_id)
                .one(&ctx.db)
                .await?
        }
        None => None,
    };
    let person = match employee.as_ref() {
        Some(employee) => {
            people::Entity::find_by_id(employee.person_id)
                .one(&ctx.db)
                .await?
        }
        None => None,
    };

    Ok(CurrentResponse::new(&model, role).with_profile(person.as_ref(), employee.as_ref()))
}

/// Deriva el rol RBAC del usuario a partir de `employees.employee_type`.
///
/// Sin empleado vinculado (`employee_id = null`) **falla cerrado**: ningún
/// flujo de producción crea cuentas huérfanas, y conceder Dirección por
/// defecto sería una escalada de privilegios.
///
/// # Errors
///
/// `401 invalid_token` cuando no hay empleado vinculado o no existe.
pub async fn resolve_role(
    db: &DatabaseConnection,
    employee_id: Option<Uuid>,
) -> Result<&'static str> {
    let Some(employee_id) = employee_id else {
        return Err(errors::invalid_token());
    };

    let employee = employees::Entity::find_by_id(employee_id)
        .one(db)
        .await?
        .ok_or_else(errors::invalid_token)?;

    Ok(role_from_employee(&employee))
}

fn role_from_employee(employee: &employees::Model) -> &'static str {
    match employee.employee_type {
        EmployeeType::Director => "director",
        EmployeeType::Coordinator => "coordinator",
        EmployeeType::Teacher => "teacher",
        EmployeeType::Administrative => "administrative",
    }
}

/// Identidad viva resuelta en base de datos en cada petición autenticada.
#[derive(Debug, Clone, Copy)]
pub struct LiveIdentity {
    pub must_change_password: bool,
    pub role: &'static str,
    pub employee_id: Option<Uuid>,
}

/// Resuelve el estado y el rol **actuales** del usuario, sin fiarse del claim
/// `role` del JWT: una degradación, baja o bloqueo debe surtir efecto de
/// inmediato aunque el token siga vigente.
///
/// # Errors
///
/// `401 invalid_token` si el usuario/empleado ya no existe; `403 inactive_user`
/// si la cuenta está bloqueada o el empleado fue dado de baja.
pub async fn live_identity(db: &DatabaseConnection, user_id: Uuid) -> Result<LiveIdentity> {
    let user = match Model::find_by_id(db, &user_id.to_string()).await {
        Ok(user) => user,
        Err(ModelError::EntityNotFound) => return Err(errors::invalid_token()),
        Err(err) => return Err(err.into()),
    };
    if user.status != UserStatus::Active {
        return Err(errors::inactive_user());
    }
    let Some(employee_id) = user.employee_id else {
        return Err(errors::invalid_token());
    };
    let employee = employees::Entity::find_by_id(employee_id)
        .filter(employees::Column::DeletedAt.is_null())
        .one(db)
        .await?
        .ok_or_else(errors::invalid_token)?;
    if employee
        .ended_on
        .is_some_and(|ended| ended < chrono::Local::now().date_naive())
    {
        return Err(errors::inactive_user());
    }

    Ok(LiveIdentity {
        must_change_password: user.must_change_password,
        role: role_from_employee(&employee),
        employee_id: Some(employee.id),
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

#[cfg(test)]
mod tests {
    use loco_rs::config::{Mailer, SmtpMailer};

    use super::*;

    fn smtp(enable: bool, host: &str) -> SmtpMailer {
        SmtpMailer {
            enable,
            host: host.to_owned(),
            port: 587,
            secure: false,
            tls: None,
            auth: None,
            hello_name: None,
        }
    }

    #[test]
    fn smtp_configured_is_false_without_a_usable_smtp() {
        assert!(!smtp_configured(None));

        let stub = Mailer {
            smtp: Some(smtp(true, "smtp.example.com")),
            stub: true,
        };
        assert!(!smtp_configured(Some(&stub)), "stub siempre gana");

        let disabled = Mailer {
            smtp: Some(smtp(false, "smtp.example.com")),
            stub: false,
        };
        assert!(!smtp_configured(Some(&disabled)));

        let blank_host = Mailer {
            smtp: Some(smtp(true, "   ")),
            stub: false,
        };
        assert!(!smtp_configured(Some(&blank_host)));

        let no_smtp = Mailer {
            smtp: None,
            stub: false,
        };
        assert!(!smtp_configured(Some(&no_smtp)));
    }

    #[test]
    fn smtp_configured_is_true_with_enabled_smtp_and_host() {
        let mailer = Mailer {
            smtp: Some(smtp(true, "smtp.example.com")),
            stub: false,
        };
        assert!(smtp_configured(Some(&mailer)));
    }
}
