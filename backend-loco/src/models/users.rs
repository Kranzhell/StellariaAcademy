use async_trait::async_trait;
use chrono::{Duration, offset::Local};
use loco_rs::{auth::jwt, hash, prelude::*};
use serde::{Deserialize, Serialize};
use serde_json::Map;
use std::sync::LazyLock;
use uuid::Uuid;

pub use super::_entities::users::{self, ActiveModel, Entity, Model};
use super::_entities::{academic_audit_logs, employees, sea_orm_active_enums::EmployeeType};

/// Expiración del token de recuperación de contraseña (forgot/reset).
pub const RESET_TOKEN_EXPIRATION_MIN: i64 = 30;

/// Longitud mínima y máxima permitida para contraseñas.
pub const PASSWORD_MIN_LENGTH: usize = 8;
pub const PASSWORD_MAX_LENGTH: usize = 128;

/// Longitud mínima y máxima permitida para el alias de acceso.
pub const USERNAME_MIN_LENGTH: usize = 3;
pub const USERNAME_MAX_LENGTH: usize = 32;

/// Advisory lock que serializa el bootstrap entre procesos/peticiones.
///
/// Es una primitiva de bloqueo (sin semántica de negocio ni mapeo de entidad),
/// por lo que se ejecuta como SQL directo — misma excepción justificada que el
/// `SELECT 1` de los health checks.
const BOOTSTRAP_ADVISORY_LOCK_SQL: &str =
    "SELECT pg_advisory_xact_lock(hashtext('stellaria_bootstrap')::bigint)";

/// Hash Argon2 de relleno para que un login con email inexistente tarde lo
/// mismo que uno con contraseña incorrecta (anti-enumeración por timing).
static DUMMY_PASSWORD_HASH: LazyLock<String> = LazyLock::new(|| {
    hash::hash_password("stellaria-dummy-password")
        .expect("el hash de relleno Argon2 debe poder calcularse")
});

/// Credenciales de login. `identifier` acepta email o `username`.
#[derive(Debug, Deserialize, Serialize)]
pub struct LoginParams {
    pub identifier: String,
    pub password: String,
}

/// Parámetros de creación de usuario (bootstrap del director).
#[derive(Debug, Deserialize, Serialize)]
pub struct RegisterParams {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Validate, Deserialize)]
pub struct Validator {
    #[validate(custom(function = "validate_username_field"))]
    pub username: String,
    #[validate(email(message = "invalid email"))]
    pub email: String,
}

impl Validatable for ActiveModel {
    fn validator(&self) -> Box<dyn Validate> {
        Box::new(Validator {
            username: self.username.as_ref().to_owned(),
            email: self.email.as_ref().to_owned(),
        })
    }
}

/// Normaliza un email para almacenamiento y búsqueda (minúsculas + sin
/// espacios). Los índices únicos funcionales de la base cubren `LOWER(email)`.
#[must_use]
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Normaliza el alias de acceso (minúsculas + sin espacios).
///
/// La forma canónica se persiste en `users.username`; el índice único
/// `ux_users_username_lower` protege la unicidad case-insensitive.
#[must_use]
pub fn normalize_username(username: &str) -> String {
    username.trim().to_lowercase()
}

/// Valida la regla canónica del alias de acceso:
///
/// * 3–32 caracteres tras normalizar.
/// * Empieza por letra ASCII.
/// * Solo `[a-z0-9._]`.
/// * Sin puntos consecutivos ni punto final.
///
/// Acepta mayúsculas en la entrada: se normalizan antes de validar.
///
/// # Errors
///
/// Cuando el alias no cumple la regla; el mensaje está listo para el
/// contrato HTTP (`400 validation_error`).
pub fn validate_username(username: &str) -> std::result::Result<(), String> {
    let candidate = normalize_username(username);
    let length = candidate.chars().count();

    if !(USERNAME_MIN_LENGTH..=USERNAME_MAX_LENGTH).contains(&length) {
        return Err(format!(
            "Username must be between {USERNAME_MIN_LENGTH} and {USERNAME_MAX_LENGTH} characters long"
        ));
    }

    let mut chars = candidate.chars();
    if !chars.next().is_some_and(|first| first.is_ascii_lowercase()) {
        return Err("Username must start with a letter".to_string());
    }

    if !candidate
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_')
    {
        return Err(
            "Username may only contain lowercase letters, digits, dots and underscores".to_string(),
        );
    }

    if candidate.contains("..") {
        return Err("Username cannot contain consecutive dots".to_string());
    }

    if candidate.ends_with('.') {
        return Err("Username cannot end with a dot".to_string());
    }

    Ok(())
}

/// Adaptador de [`validate_username`] para el derive `Validate`.
fn validate_username_field(value: &str) -> std::result::Result<(), validator::ValidationError> {
    validate_username(value).map_err(|message| {
        let mut error = validator::ValidationError::new("username");
        error.message = Some(message.into());
        error
    })
}

/// Valida la longitud de una contraseña. Devuelve el mensaje de error listo
/// para el contrato HTTP.
///
/// # Errors
///
/// Cuando la contraseña no cumple la longitud mínima o máxima.
pub fn validate_password(password: &str) -> std::result::Result<(), String> {
    if password.len() < PASSWORD_MIN_LENGTH {
        return Err(format!(
            "Password must be at least {PASSWORD_MIN_LENGTH} characters long"
        ));
    }
    if password.len() > PASSWORD_MAX_LENGTH {
        return Err(format!(
            "Password must be at most {PASSWORD_MAX_LENGTH} characters long"
        ));
    }
    Ok(())
}

/// Valida el payload completo de registro/bootstrap (alias, email y
/// contraseña). Devuelve el mensaje listo para `400 validation_error`.
///
/// # Errors
///
/// Cuando el alias, el email o la contraseña no cumplen las reglas.
pub fn validate_register_params(params: &RegisterParams) -> std::result::Result<(), String> {
    let validator = Validator {
        username: normalize_username(&params.username),
        email: normalize_email(&params.email),
    };
    validator::Validate::validate(&validator).map_err(|err| err.to_string())?;
    validate_password(&params.password)
}

/// Ejecuta una verificación Argon2 de relleno cuando el email no existe.
///
/// Sin esto, un login con email desconocido responde notablemente más rápido
/// que uno con contraseña incorrecta y permite enumerar usuarios.
pub fn verify_dummy_password(password: &str) {
    let _ = hash::verify_password(password, &DUMMY_PASSWORD_HASH);
}

#[async_trait::async_trait]
impl ActiveModelBehavior for super::_entities::users::ActiveModel {
    async fn before_save<C>(mut self, _db: &C, insert: bool) -> Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        self.validate()?;

        // Normalización defensiva del alias y del email en toda escritura.
        if let ActiveValue::Set(username) = &self.username {
            self.username = ActiveValue::Set(normalize_username(username));
        }
        if let ActiveValue::Set(email) = &self.email {
            self.email = ActiveValue::Set(normalize_email(email));
        }

        if insert {
            if matches!(self.id, ActiveValue::NotSet) {
                self.id = ActiveValue::Set(Uuid::new_v4());
            }
            self.api_key = ActiveValue::Set(format!("lo-{}", Uuid::new_v4()));
        }

        Ok(self)
    }
}

#[async_trait]
impl Authenticable for Model {
    async fn find_by_api_key(db: &DatabaseConnection, api_key: &str) -> ModelResult<Self> {
        Self::find_by_api_key(db, api_key).await
    }

    async fn find_by_claims_key(db: &DatabaseConnection, claims_key: &str) -> ModelResult<Self> {
        Self::find_by_id(db, claims_key).await
    }
}

impl Model {
    /// Busca un usuario por email (case-insensitive: el input se normaliza).
    ///
    /// # Errors
    ///
    /// Cuando no existe el usuario o hay un error de base de datos.
    pub async fn find_by_email(db: &DatabaseConnection, email: &str) -> ModelResult<Self> {
        let normalized = normalize_email(email);
        let user = users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::Email, normalized)
                    .build(),
            )
            .one(db)
            .await?;
        user.ok_or_else(|| ModelError::EntityNotFound)
    }

    /// Busca un usuario por su alias de acceso (case-insensitive: el input se
    /// normaliza antes de consultar).
    ///
    /// # Errors
    ///
    /// Cuando no existe el usuario o hay un error de base de datos.
    pub async fn find_by_username(db: &DatabaseConnection, username: &str) -> ModelResult<Self> {
        let normalized = normalize_username(username);
        let user = users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::Username, normalized)
                    .build(),
            )
            .one(db)
            .await?;
        user.ok_or_else(|| ModelError::EntityNotFound)
    }

    /// Resuelve un usuario por identificador de login: si contiene `@` se
    /// interpreta como email; en caso contrario, como alias de acceso.
    ///
    /// # Errors
    ///
    /// Cuando no existe el usuario o hay un error de base de datos.
    pub async fn find_by_identifier(
        db: &DatabaseConnection,
        identifier: &str,
    ) -> ModelResult<Self> {
        let normalized = identifier.trim();
        if normalized.contains('@') {
            Self::find_by_email(db, normalized).await
        } else {
            Self::find_by_username(db, normalized).await
        }
    }

    /// Actualiza el alias de acceso de un usuario y registra el cambio en
    /// `academic_audit_logs` dentro de la misma transacción.
    ///
    /// Se valida la regla canónica y la unicidad case-insensitive. No hay
    /// cooldown en esta fase (ver ADR-0001).
    ///
    /// # Errors
    ///
    /// Cuando el alias es inválido, ya existe, el usuario no existe o falla la
    /// persistencia.
    pub async fn update_username(
        db: &DatabaseConnection,
        user_id: Uuid,
        new_username: &str,
        actor_user_id: Option<Uuid>,
    ) -> ModelResult<Self> {
        validate_username(new_username).map_err(|message| ModelError::msg(&message))?;
        let normalized = normalize_username(new_username);
        let txn = db.begin().await?;

        let current = users::Entity::find_by_id(user_id)
            .one(&txn)
            .await?
            .ok_or(ModelError::EntityNotFound)?;

        if current.username == normalized {
            return Ok(current);
        }

        if Self::username_exists(&txn, &normalized).await? {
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

    /// Busca un usuario por su UUID público (claim `sub` del JWT).
    ///
    /// # Errors
    ///
    /// Cuando el id no es un UUID válido o no existe el usuario.
    pub async fn find_by_id(db: &DatabaseConnection, id: &str) -> ModelResult<Self> {
        let parse_uuid = Uuid::parse_str(id).map_err(|e| ModelError::Any(e.into()))?;
        let user = users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::Id, parse_uuid)
                    .build(),
            )
            .one(db)
            .await?;
        user.ok_or_else(|| ModelError::EntityNotFound)
    }

    /// Busca un usuario por su API key.
    ///
    /// # Errors
    ///
    /// Cuando no existe el usuario o hay un error de base de datos.
    pub async fn find_by_api_key(db: &DatabaseConnection, api_key: &str) -> ModelResult<Self> {
        let user = users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::ApiKey, api_key)
                    .build(),
            )
            .one(db)
            .await?;
        user.ok_or_else(|| ModelError::EntityNotFound)
    }

    /// Busca un usuario por su token de reset, validando la expiración.
    ///
    /// # Errors
    ///
    /// Cuando no existe, el token expiró o no se registró el envío.
    pub async fn find_by_reset_token(db: &DatabaseConnection, token: &str) -> ModelResult<Self> {
        let user = users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::ResetToken, token)
                    .build(),
            )
            .one(db)
            .await?;

        let user = user.ok_or_else(|| ModelError::EntityNotFound)?;
        if let Some(sent_at) = user.reset_sent_at {
            if sent_at + Duration::minutes(RESET_TOKEN_EXPIRATION_MIN) >= Local::now() {
                Ok(user)
            } else {
                tracing::debug!(user_id = user.id.to_string(), "reset token expired");
                Err(ModelError::msg("reset token expired"))
            }
        } else {
            tracing::error!(
                user_id = user.id.to_string(),
                "reset token sent time does not exist"
            );
            Err(ModelError::msg("reset token sent time not exists"))
        }
    }

    /// Verifica si la contraseña en claro coincide con el hash almacenado.
    #[must_use]
    pub fn verify_password(&self, password: &str) -> bool {
        hash::verify_password(password, &self.password_hash)
    }

    /// Crea un usuario con contraseña (hash Argon2) dentro de una transacción.
    ///
    /// # Errors
    ///
    /// Cuando el email o el alias ya existen, o la persistencia falla.
    pub async fn create_with_password(
        db: &DatabaseConnection,
        params: &RegisterParams,
    ) -> ModelResult<Self> {
        let normalized_email = normalize_email(&params.email);
        let normalized_username = normalize_username(&params.username);
        let txn = db.begin().await?;

        if Self::email_exists(&txn, &normalized_email).await?
            || Self::username_exists(&txn, &normalized_username).await?
        {
            return Err(ModelError::EntityAlreadyExists);
        }

        let user =
            Self::insert_with_password(&txn, params, &normalized_email, &normalized_username)
                .await?;
        txn.commit().await?;

        Ok(user)
    }

    /// Crea el primer usuario del sistema (Director de facto) de forma
    /// idempotente y segura ante concurrencia.
    ///
    /// El advisory lock transaccional serializa dos bootstraps simultáneos:
    /// el segundo espera, ve que ya existe un usuario y devuelve
    /// `ModelError::EntityAlreadyExists` (el controlador lo traduce a
    /// `409 bootstrap_done`).
    ///
    /// # Errors
    ///
    /// Cuando ya existe al menos un usuario o la persistencia falla.
    pub async fn bootstrap(db: &DatabaseConnection, params: &RegisterParams) -> ModelResult<Self> {
        let txn = db.begin().await?;
        txn.execute_unprepared(BOOTSTRAP_ADVISORY_LOCK_SQL).await?;

        if users::Entity::find().one(&txn).await?.is_some() {
            return Err(ModelError::EntityAlreadyExists);
        }

        let normalized_email = normalize_email(&params.email);
        let normalized_username = normalize_username(&params.username);
        let user =
            Self::insert_with_password(&txn, params, &normalized_email, &normalized_username)
                .await?;
        txn.commit().await?;

        Ok(user)
    }

    /// Deriva el rol RBAC del usuario a partir de `employees.employee_type`.
    ///
    /// Sin empleado vinculado (`employee_id = null`) el usuario es el Director
    /// de facto del estado pre-wizard.
    ///
    /// # Errors
    ///
    /// Cuando el empleado vinculado no existe o falla la consulta.
    pub async fn resolve_role(&self, db: &DatabaseConnection) -> ModelResult<&'static str> {
        let Some(employee_id) = self.employee_id else {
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

    async fn email_exists(db: &impl ConnectionTrait, normalized: &str) -> ModelResult<bool> {
        Ok(users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::Email, normalized)
                    .build(),
            )
            .one(db)
            .await?
            .is_some())
    }

    async fn username_exists(db: &impl ConnectionTrait, normalized: &str) -> ModelResult<bool> {
        Ok(users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::Username, normalized)
                    .build(),
            )
            .one(db)
            .await?
            .is_some())
    }

    async fn insert_with_password(
        db: &impl ConnectionTrait,
        params: &RegisterParams,
        normalized_email: &str,
        normalized_username: &str,
    ) -> ModelResult<Self> {
        let password_hash =
            hash::hash_password(&params.password).map_err(|e| ModelError::Any(e.into()))?;

        users::ActiveModel {
            username: ActiveValue::set(normalized_username.to_string()),
            email: ActiveValue::set(normalized_email.to_string()),
            password_hash: ActiveValue::set(password_hash),
            ..Default::default()
        }
        .insert(db)
        .await
        .map_err(ModelError::from)
    }

    /// Genera un JWT con los claims tipados del sistema:
    /// `sub` (UUID del usuario), `username`, `email`, `role` y `employee_id`.
    ///
    /// # Errors
    ///
    /// Cuando no se puede firmar el token.
    pub fn generate_jwt(
        &self,
        secret: &str,
        expiration: u64,
        role: &str,
        employee_id: Option<Uuid>,
    ) -> ModelResult<String> {
        let mut claims = Map::new();
        claims.insert("username".to_string(), serde_json::json!(self.username));
        claims.insert("email".to_string(), serde_json::json!(self.email));
        claims.insert("role".to_string(), serde_json::json!(role));
        claims.insert(
            "employee_id".to_string(),
            match employee_id {
                Some(id) => serde_json::json!(id.to_string()),
                None => serde_json::Value::Null,
            },
        );

        jwt::JWT::new(secret)
            .generate_token(expiration, self.id.to_string(), claims)
            .map_err(ModelError::from)
    }
}

impl ActiveModel {
    /// Marca el envío de un token de recuperación de contraseña.
    ///
    /// # Errors
    ///
    /// Cuando falla la actualización en base de datos.
    pub async fn set_forgot_password_sent(mut self, db: &DatabaseConnection) -> ModelResult<Model> {
        self.reset_sent_at = ActiveValue::set(Some(Local::now().into()));
        self.reset_token = ActiveValue::Set(Some(Uuid::new_v4().to_string()));
        self.update(db).await.map_err(ModelError::from)
    }

    /// Resetea la contraseña del usuario e invalida el token de reset.
    ///
    /// # Errors
    ///
    /// Cuando falla el hash o la actualización en base de datos.
    pub async fn reset_password(
        mut self,
        db: &DatabaseConnection,
        password: &str,
    ) -> ModelResult<Model> {
        self.password_hash =
            ActiveValue::set(hash::hash_password(password).map_err(|e| ModelError::Any(e.into()))?);
        self.reset_token = ActiveValue::Set(None);
        self.reset_sent_at = ActiveValue::Set(None);
        self.update(db).await.map_err(ModelError::from)
    }
}
