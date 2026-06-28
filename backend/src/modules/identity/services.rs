use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use chrono::Utc;
use getrandom::fill;
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseTransaction, Set, TransactionTrait,
    sea_query::{Alias, Expr, IntoTableRef, Query, TableRef, Value},
};
use std::sync::OnceLock;
use uuid::Uuid;

use crate::core::authz::Role;
use crate::core::errors::AppError;
use crate::core::jwt::{Claims, encode_token};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{DocumentType, EmployeeType, GenderType, UserStatus};
use crate::entities::{employees, people};
use crate::modules::identity::dto::*;
use crate::modules::identity::repositories;

const PASSWORD_MIN_LENGTH: usize = 15;
const PASSWORD_MAX_LENGTH: usize = 128;

fn dummy_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| {
        let salt =
            SaltString::from_b64("ZHVtbXlzYWx0ZHVtbXlzYWx0ZHVtbXk").expect("valid base64 salt");
        Argon2::default()
            .hash_password(b"dummy-password-for-timing", &salt)
            .expect("argon2 hash of constant input cannot fail")
            .to_string()
    })
    .as_str()
}

pub async fn bootstrap_user(
    state: &AppState,
    req: BootstrapRequest,
    provided_token: Option<&str>,
) -> Result<BootstrapResponse, AppError> {
    // Si hay BOOTSTRAP_TOKEN configurado, exigir coincidencia resistente a diferencias
    // temporales. Si no coincide (ausente o distinto), responder igual que si el
    // bootstrap ya estuviera hecho o deshabilitado: 404 not_found.
    if let Some(expected) = state.config.bootstrap_token.as_deref() {
        match provided_token {
            Some(given)
                if constant_time_eq::constant_time_eq(given.as_bytes(), expected.as_bytes()) => {}
            _ => return Err(AppError::NotFound),
        }
    }

    validate_bootstrap_request(&req)?;

    let document_type = parse_document_type(req.document_type.as_deref())?;
    let gender = parse_gender(req.gender.as_deref())?;
    let password_hash = hash_password(&req.password)?;

    let person_id = Uuid::new_v4();
    let employee_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();
    let now = Utc::now();
    let now_dtwtz: sea_orm::entity::prelude::DateTimeWithTimeZone = now.into();
    let today = now.date_naive();

    let txn = state.db.begin().await?;

    if repositories::any_user_exists_in_txn(&txn).await? {
        return Err(AppError::BootstrapDone);
    }
    if repositories::email_taken_in_txn(&txn, &req.email).await? {
        return Err(AppError::EmailTaken);
    }

    people::ActiveModel {
        id: Set(person_id),
        first_names: Set(req.first_names.clone()),
        last_names: Set(req.last_names.clone()),
        document_type: Set(document_type),
        document_number: Set(req.document_number.clone()),
        birth_date: Set(None),
        gender: Set(gender),
        address: Set(req.address.clone()),
        phone: Set(req.phone.clone()),
        created_at: Set(now_dtwtz),
        updated_at: Set(now_dtwtz),
        deleted_at: Set(None),
    }
    .insert(&txn)
    .await?;

    employees::ActiveModel {
        id: Set(employee_id),
        person_id: Set(person_id),
        employee_code: Set(None),
        employee_type: Set(EmployeeType::Director),
        position: Set(req.position.clone()),
        specialty: Set(None),
        hired_on: Set(Some(today)),
        ended_on: Set(None),
        created_at: Set(now_dtwtz),
        updated_at: Set(now_dtwtz),
        deleted_at: Set(None),
    }
    .insert(&txn)
    .await?;

    insert_user_in_txn(
        &txn,
        user_id,
        employee_id,
        &req.email,
        &password_hash,
        now_dtwtz,
    )
    .await?;

    txn.commit().await?;

    Ok(BootstrapResponse {
        user_id,
        employee_id,
        person_id,
        email: req.email,
    })
}

pub async fn login_user(state: &AppState, req: LoginRequest) -> Result<LoginResponse, AppError> {
    validate_login_request(&req)?;

    let found = repositories::find_user_with_role_by_email(&state.db, &req.email).await?;

    let hash_to_verify = found
        .as_ref()
        .and_then(|f| f.user.password_hash.as_deref())
        .unwrap_or_else(|| dummy_hash());

    let password_ok = verify_password(&req.password, hash_to_verify)?;

    let found = match found {
        Some(f) if password_ok && f.user.status == UserStatus::Active => f,
        _ => return Err(AppError::InvalidCredentials),
    };

    let role = Role::from_claim(match found.employee_type {
        EmployeeType::Teacher => "teacher",
        EmployeeType::Administrative => "administrative",
        EmployeeType::Director => "director",
        EmployeeType::Coordinator => "coordinator",
    })?;

    let claims = Claims::new(
        found.user.id,
        &found.user.email,
        role.as_claim(),
        &state.config.jwt_issuer,
        &state.config.jwt_audience,
        state.config.jwt_expiration_hours,
    );
    let token = encode_token(&claims, &state.jwt)?;
    let expires_at = chrono::DateTime::from_timestamp(claims.exp, 0).unwrap_or_else(Utc::now);

    Ok(LoginResponse {
        token,
        expires_at,
        user_id: found.user.id,
        email: found.user.email,
        role: role.as_claim().to_string(),
    })
}

async fn insert_user_in_txn(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    employee_id: Uuid,
    email: &str,
    password_hash: &str,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<(), AppError> {
    let table: TableRef = (Alias::new("public"), Alias::new("users")).into_table_ref();

    let stmt = Query::insert()
        .into_table(table)
        .columns([
            Alias::new("id"),
            Alias::new("employee_id"),
            Alias::new("email"),
            Alias::new("password_hash"),
            Alias::new("status"),
            Alias::new("created_at"),
            Alias::new("updated_at"),
        ])
        .values_panic([
            user_id.into(),
            employee_id.into(),
            Expr::cust_with_values("$1::citext", vec![Value::from(email.to_string())]),
            password_hash.to_string().into(),
            Expr::cust_with_values("$1::user_status", vec![Value::from("active".to_string())]),
            now.into(),
            now.into(),
        ])
        .to_owned();

    let result = txn.execute(&stmt).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::Internal("user insert affected 0 rows".into()));
    }
    Ok(())
}

fn validate_bootstrap_request(req: &BootstrapRequest) -> Result<(), AppError> {
    if req.email.trim().is_empty() {
        return Err(AppError::Validation("email is required".into()));
    }
    if !req.email.contains('@') || req.email.len() > 254 {
        return Err(AppError::Validation("invalid email format".into()));
    }
    if req.password.len() < PASSWORD_MIN_LENGTH {
        return Err(AppError::Validation(format!(
            "password must be at least {PASSWORD_MIN_LENGTH} characters"
        )));
    }
    if req.password.len() > PASSWORD_MAX_LENGTH {
        return Err(AppError::Validation(format!(
            "password must be at most {PASSWORD_MAX_LENGTH} characters"
        )));
    }
    if req.first_names.trim().is_empty() || req.last_names.trim().is_empty() {
        return Err(AppError::Validation(
            "first_names and last_names are required".into(),
        ));
    }
    if req.first_names.len() > 100 || req.last_names.len() > 100 {
        return Err(AppError::Validation(
            "first_names and last_names must be at most 100 characters".into(),
        ));
    }
    match (req.document_type.as_deref(), req.document_number.as_deref()) {
        (Some(_), None) | (None, Some(_)) => {
            return Err(AppError::Validation(
                "document_type and document_number must be provided together".into(),
            ));
        }
        _ => {}
    }
    if let Some(num) = req.document_number.as_deref()
        && num.len() > 30
    {
        return Err(AppError::Validation(
            "document_number must be at most 30 characters".into(),
        ));
    }
    Ok(())
}

fn validate_login_request(req: &LoginRequest) -> Result<(), AppError> {
    if req.email.trim().is_empty() {
        return Err(AppError::Validation("email is required".into()));
    }
    if req.password.len() > PASSWORD_MAX_LENGTH {
        return Err(AppError::Validation(format!(
            "password must be at most {PASSWORD_MAX_LENGTH} characters"
        )));
    }
    Ok(())
}

fn parse_document_type(doc_type: Option<&str>) -> Result<Option<DocumentType>, AppError> {
    match doc_type {
        Some("V") => Ok(Some(DocumentType::V)),
        Some("E") => Ok(Some(DocumentType::E)),
        Some("P") => Ok(Some(DocumentType::P)),
        Some(other) => Err(AppError::Validation(format!(
            "invalid document_type '{other}' (expected V|E|P)"
        ))),
        None => Ok(None),
    }
}

fn parse_gender(gender: Option<&str>) -> Result<GenderType, AppError> {
    match gender {
        Some("male") => Ok(GenderType::Male),
        Some("female") => Ok(GenderType::Female),
        Some("other") => Ok(GenderType::Other),
        Some("unspecified") | None => Ok(GenderType::Unspecified),
        Some(other) => Err(AppError::Validation(format!("invalid gender '{other}'"))),
    }
}

fn hash_password(password: &str) -> Result<String, AppError> {
    let mut salt_bytes = [0u8; 16];
    fill(&mut salt_bytes).map_err(|e| AppError::Internal(format!("getrandom: {e}")))?;
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|e| AppError::Internal(format!("salt encode: {e}")))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("argon2: {e}")))
}

fn verify_password(password: &str, hash: &str) -> Result<bool, AppError> {
    let parsed =
        PasswordHash::new(hash).map_err(|e| AppError::Internal(format!("argon2 parse: {e}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}
