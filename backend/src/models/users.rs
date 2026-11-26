use async_trait::async_trait;
use chrono::{Duration, offset::Local};
use loco_rs::{
    hash,
    model::query::{PageResponse, PaginationQuery, fetch_page},
    prelude::*,
};
use rand::{TryRngCore, rngs::OsRng};
use sea_orm::QueryTrait;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use uuid::Uuid;

pub use super::_entities::users::{self, ActiveModel, Entity, Model};
use super::_entities::{employees, people};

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

/// Adquiere el advisory lock transaccional que serializa el bootstrap entre
/// procesos/peticiones (primitiva de bloqueo, sin semántica de entidad).
///
/// # Errors
///
/// Cuando falla la ejecución del lock en la base de datos.
pub(crate) async fn acquire_bootstrap_lock(db: &impl ConnectionTrait) -> ModelResult<()> {
    db.execute_unprepared(BOOTSTRAP_ADVISORY_LOCK_SQL).await?;
    Ok(())
}

/// Parámetros de creación de usuario (bootstrap del director).
///
/// Los DTOs HTTP viven en `views/auth.rs`; esto es el input del modelo.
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
    validate_username_email(&params.username, &params.email)?;
    validate_password(&params.password)
}

/// Valida alias y email sin exigir contraseña: las altas gestionadas por
/// Dirección/Coordinación reciben una clave temporal generada por el sistema.
///
/// # Errors
///
/// Cuando el alias o el email no cumplen las reglas canónicas.
pub fn validate_username_email(username: &str, email: &str) -> std::result::Result<(), String> {
    let validator = Validator {
        username: normalize_username(username),
        email: normalize_email(email),
    };
    validator::Validate::validate(&validator).map_err(|err| err.to_string())
}

/// Genera la contraseña temporal entregada una sola vez al administrador.
///
/// 12 caracteres alfanuméricos elegidos con `OsRng` (CSPRNG) de un alfabeto
/// sin `0/O/1/I/l`. Cumple la política mínima de 8 caracteres y eleva el
/// espacio de claves muy por encima de los 10.000 valores anteriores.
const TEMPORARY_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
const TEMPORARY_PASSWORD_LEN: usize = 12;

#[must_use]
pub fn temporary_password() -> String {
    // Rechazo de los bytes sobrantes para evitar sesgo del módulo.
    let limit = (256 / TEMPORARY_ALPHABET.len()) * TEMPORARY_ALPHABET.len();
    let mut rng = OsRng;
    let mut bytes = [0_u8; TEMPORARY_PASSWORD_LEN];
    rng.try_fill_bytes(&mut bytes)
        .expect("el CSPRNG del sistema debe estar disponible");

    bytes
        .into_iter()
        .map(|mut byte| {
            while usize::from(byte) >= limit {
                rng.try_fill_bytes(std::slice::from_mut(&mut byte))
                    .expect("el CSPRNG del sistema debe estar disponible");
            }
            char::from(TEMPORARY_ALPHABET[usize::from(byte) % TEMPORARY_ALPHABET.len()])
        })
        .collect()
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

    /// Busca el usuario vinculado a un empleado (a lo sumo uno por el
    /// `UNIQUE(employee_id)`).
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub async fn find_by_employee_id(
        db: &impl ConnectionTrait,
        employee_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(users::Entity::find()
            .filter(
                model::query::condition()
                    .eq(users::Column::EmployeeId, employee_id)
                    .build(),
            )
            .one(db)
            .await?)
    }

    /// Lista usuarios paginados con su empleado (LEFT JOIN), con filtros
    /// opcionales por empleado, estado y búsqueda libre.
    ///
    /// El `LEFT JOIN` es imprescindible: las cuentas sin `employee_id` deben
    /// seguir apareciendo. La búsqueda por nombre/apellido del empleado se
    /// resuelve con subconsultas (`people` → `employees` → `users`) para no
    /// duplicar filas en el `COUNT` de la paginación.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta paginada.
    pub async fn paginate_directory(
        db: &DatabaseConnection,
        query: &PaginationQuery,
        employee_id: Option<Uuid>,
        status: Option<crate::models::_entities::sea_orm_active_enums::UserStatus>,
        q: Option<&str>,
    ) -> Result<PageResponse<(Self, Option<employees::Model>)>> {
        let mut select = users::Entity::find().find_also_related(employees::Entity);
        if let Some(employee_id) = employee_id {
            select = select.filter(users::Column::EmployeeId.eq(employee_id));
        }
        if let Some(status) = status {
            select = select.filter(users::Column::Status.eq(status));
        }
        if let Some(term) = q.map(str::trim).filter(|term| !term.is_empty()) {
            let pattern = format!("%{}%", term.to_lowercase());
            let matching_people = people::Entity::find()
                .select_only()
                .column(people::Column::Id)
                .filter(
                    Condition::any()
                        .add(people::Column::FirstNames.ilike(pattern.clone()))
                        .add(people::Column::LastNames.ilike(pattern.clone())),
                )
                .into_query();
            let matching_employees = employees::Entity::find()
                .select_only()
                .column(employees::Column::Id)
                .filter(employees::Column::PersonId.in_subquery(matching_people))
                .into_query();
            select = select.filter(
                Condition::any()
                    .add(users::Column::Username.ilike(pattern.clone()))
                    .add(users::Column::Email.ilike(pattern.clone()))
                    .add(users::Column::EmployeeId.in_subquery(matching_employees)),
            );
        }
        let select = select
            .order_by_desc(users::Column::CreatedAt)
            .order_by_desc(users::Column::Id);
        fetch_page(db, select, query).await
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

        let user = Self::insert_with_password(
            &txn,
            &params.username,
            &params.email,
            &params.password,
            None,
        )
        .await?;
        txn.commit().await?;

        Ok(user)
    }

    /// Indica si existe al menos un usuario.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub(crate) async fn any_exists(db: &impl ConnectionTrait) -> ModelResult<bool> {
        Ok(users::Entity::find().one(db).await?.is_some())
    }

    pub(crate) async fn email_exists(
        db: &impl ConnectionTrait,
        normalized: &str,
    ) -> ModelResult<bool> {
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

    pub(crate) async fn username_exists(
        db: &impl ConnectionTrait,
        normalized: &str,
    ) -> ModelResult<bool> {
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

    /// Inserta un usuario normalizando alias/email y hasheando la contraseña.
    ///
    /// Es una primitiva de persistencia: la orquestación (bootstrap, creación
    /// con reglas) vive en `services/identity/`. El `employee_id` se vincula en
    /// la misma inserción cuando el alta crea persona y empleado (bootstrap).
    /// Las cuentas creadas aquí no exigen cambio de contraseña.
    ///
    /// # Errors
    ///
    /// Cuando el hash falla o la inserción viola una restricción.
    pub(crate) async fn insert_with_password(
        db: &impl ConnectionTrait,
        username: &str,
        email: &str,
        password: &str,
        employee_id: Option<Uuid>,
    ) -> ModelResult<Self> {
        Self::insert_with_password_flags(db, username, email, password, employee_id, false).await
    }

    /// Variante para altas con clave temporal: la cuenta nace con
    /// `must_change_password = true` y el sistema entregará la clave una sola
    /// vez en la respuesta HTTP.
    ///
    /// # Errors
    ///
    /// Cuando el hash falla o la inserción viola una restricción.
    pub(crate) async fn insert_with_password_flags(
        db: &impl ConnectionTrait,
        username: &str,
        email: &str,
        password: &str,
        employee_id: Option<Uuid>,
        must_change_password: bool,
    ) -> ModelResult<Self> {
        let password_hash = hash::hash_password(password).map_err(|e| ModelError::Any(e.into()))?;

        users::ActiveModel {
            username: ActiveValue::set(normalize_username(username)),
            email: ActiveValue::set(normalize_email(email)),
            password_hash: ActiveValue::set(password_hash),
            employee_id: ActiveValue::set(employee_id),
            must_change_password: ActiveValue::set(must_change_password),
            ..Default::default()
        }
        .insert(db)
        .await
        .map_err(ModelError::from)
    }

    /// Indica si la cuenta debe cambiar su contraseña antes de usar la API.
    ///
    /// # Errors
    ///
    /// Cuando el usuario no existe o falla la consulta.
    pub async fn must_change_password(db: &DatabaseConnection, user_id: Uuid) -> ModelResult<bool> {
        let user = users::Entity::find_by_id(user_id).one(db).await?;
        user.map(|user| user.must_change_password)
            .ok_or(ModelError::EntityNotFound)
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
        self,
        db: &DatabaseConnection,
        password: &str,
    ) -> ModelResult<Model> {
        self.reset_password_flags(db, password, false).await
    }

    /// Variante para el reset administrativo: fuerza el cambio obligatorio en
    /// la misma transición (el reset por email conserva el flag del usuario).
    ///
    /// # Errors
    ///
    /// Cuando falla el hash o la actualización en base de datos.
    pub async fn reset_password_flags(
        mut self,
        db: &DatabaseConnection,
        password: &str,
        force_change: bool,
    ) -> ModelResult<Model> {
        self.password_hash =
            ActiveValue::set(hash::hash_password(password).map_err(|e| ModelError::Any(e.into()))?);
        self.reset_token = ActiveValue::Set(None);
        self.reset_sent_at = ActiveValue::Set(None);
        self.must_change_password = ActiveValue::Set(force_change);
        self.update(db).await.map_err(ModelError::from)
    }

    /// Cambia la contraseña propia: re-hashea, limpia el flag de cambio
    /// obligatorio en el mismo UPDATE y conserva el JWT en curso (el flag no
    /// viaja en el token, se resuelve en base de datos).
    ///
    /// # Errors
    ///
    /// Cuando falla el hash o la actualización en base de datos.
    pub async fn change_password(
        mut self,
        db: &DatabaseConnection,
        password: &str,
    ) -> ModelResult<Model> {
        self.password_hash =
            ActiveValue::set(hash::hash_password(password).map_err(|e| ModelError::Any(e.into()))?);
        self.must_change_password = ActiveValue::Set(false);
        self.update(db).await.map_err(ModelError::from)
    }
}
