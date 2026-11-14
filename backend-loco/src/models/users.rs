use async_trait::async_trait;
use chrono::{Duration, offset::Local};
use loco_rs::{auth::jwt, hash, prelude::*};
use serde::{Deserialize, Serialize};
use serde_json::Map;
use uuid::Uuid;

pub use super::_entities::users::{self, ActiveModel, Entity, Model};

/// Expiración del token de recuperación de contraseña (forgot/reset).
pub const RESET_TOKEN_EXPIRATION_MIN: i64 = 30;

/// Longitud mínima y máxima permitida para contraseñas.
pub const PASSWORD_MIN_LENGTH: usize = 8;
pub const PASSWORD_MAX_LENGTH: usize = 128;

#[derive(Debug, Deserialize, Serialize)]
pub struct LoginParams {
    pub email: String,
    pub password: String,
}

/// Parámetros de creación de usuario (bootstrap del director).
#[derive(Debug, Deserialize, Serialize)]
pub struct RegisterParams {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Validate, Deserialize)]
pub struct Validator {
    #[validate(length(min = 2, message = "Name must be at least 2 characters long."))]
    pub name: String,
    #[validate(email(message = "invalid email"))]
    pub email: String,
}

impl Validatable for ActiveModel {
    fn validator(&self) -> Box<dyn Validate> {
        Box::new(Validator {
            name: self.name.as_ref().to_owned(),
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

#[async_trait::async_trait]
impl ActiveModelBehavior for super::_entities::users::ActiveModel {
    async fn before_save<C>(mut self, _db: &C, insert: bool) -> Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        self.validate()?;

        // Normalización defensiva del email en toda escritura.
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
    /// Cuando el email ya existe o la persistencia falla.
    pub async fn create_with_password(
        db: &DatabaseConnection,
        params: &RegisterParams,
    ) -> ModelResult<Self> {
        let normalized = normalize_email(&params.email);
        let txn = db.begin().await?;

        if users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::Email, &normalized)
                    .build(),
            )
            .one(&txn)
            .await?
            .is_some()
        {
            return Err(ModelError::EntityAlreadyExists {});
        }

        let password_hash =
            hash::hash_password(&params.password).map_err(|e| ModelError::Any(e.into()))?;
        let user = users::ActiveModel {
            name: ActiveValue::set(params.name.clone()),
            email: ActiveValue::set(normalized),
            password_hash: ActiveValue::set(password_hash),
            ..Default::default()
        }
        .insert(&txn)
        .await?;

        txn.commit().await?;

        Ok(user)
    }

    /// Genera un JWT con los claims tipados del sistema:
    /// `sub` (UUID del usuario), `email`, `role` y `employee_id`.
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
