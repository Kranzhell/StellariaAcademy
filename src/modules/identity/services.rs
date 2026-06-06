use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use getrandom::fill;
use sea_orm::{
    entity::prelude::DateTimeWithTimeZone, ActiveModelTrait, ConnectionTrait, Set, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::sea_orm_active_enums::{DocumentType, EmployeeType, GenderType, UserStatus};
use crate::entities::{employees, people};
use crate::modules::identity::dto::*;
use crate::modules::identity::repositories;

const JWT_EXPIRATION_HOURS: i64 = 24;

pub async fn bootstrap_user(
    db: &sea_orm::DatabaseConnection,
    req: BootstrapRequest,
) -> Result<BootstrapResponse, AppError> {
    validate_bootstrap_request(&req)?;

    if repositories::any_user_exists(db).await? {
        return Err(AppError::BootstrapDone);
    }

    if repositories::find_user_by_email(db, &req.email).await?.is_some() {
        return Err(AppError::EmailTaken);
    }

    let document_type = parse_document_type(req.document_type.as_deref())?;
    let gender = parse_gender(req.gender.as_deref())?;

    let password_hash = hash_password(&req.password)?;
    let person_id = Uuid::new_v4();
    let employee_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();
    let now = Utc::now();
    let now_dtwtz: DateTimeWithTimeZone = now.into();
    let today = now.date_naive();

    let txn = db.begin().await?;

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

    let sql = format!(
        r#"
        INSERT INTO users
            (id, employee_id, email, password_hash, status, created_at, updated_at)
        VALUES ('{}', '{}', '{}'::citext, '{}', 'active'::user_status, '{}', '{}')
        "#,
        user_id,
        employee_id,
        sql_escape(&req.email),
        sql_escape(&password_hash),
        now.to_rfc3339(),
        now.to_rfc3339(),
    );
    txn.execute_unprepared(&sql).await?;

    txn.commit().await?;

    Ok(BootstrapResponse {
        user_id,
        employee_id,
        person_id,
        email: req.email,
    })
}

pub async fn login_user(
    db: &sea_orm::DatabaseConnection,
    req: LoginRequest,
) -> Result<LoginResponse, AppError> {
    let user = repositories::find_user_by_email(db, &req.email)
        .await?
        .ok_or(AppError::InvalidCredentials)?;

    let password_hash = user
        .password_hash
        .as_deref()
        .ok_or(AppError::InvalidCredentials)?;

    if !verify_password(&req.password, password_hash)? {
        return Err(AppError::InvalidCredentials);
    }

    if user.status != UserStatus::Active {
        return Err(AppError::InactiveUser);
    }

    let (token, expires_at) = issue_token(user.id, &user.email)?;
    Ok(LoginResponse {
        token,
        expires_at,
        user_id: user.id,
        email: user.email,
    })
}

fn validate_bootstrap_request(req: &BootstrapRequest) -> Result<(), AppError> {
    if req.email.trim().is_empty() {
        return Err(AppError::Validation("email is required".into()));
    }
    if req.password.len() < 8 {
        return Err(AppError::Validation(
            "password must be at least 8 characters".into(),
        ));
    }
    if req.first_names.trim().is_empty() || req.last_names.trim().is_empty() {
        return Err(AppError::Validation(
            "first_names and last_names are required".into(),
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
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Internal(format!("argon2 parse: {e}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    email: String,
    exp: i64,
    iat: i64,
}

fn issue_token(
    user_id: Uuid,
    email: &str,
) -> Result<(String, chrono::DateTime<chrono::Utc>), AppError> {
    let secret = std::env::var("JWT_SECRET")
        .map_err(|_| AppError::Config("JWT_SECRET not set".into()))?;
    if secret.len() < 32 {
        return Err(AppError::Config(
            "JWT_SECRET must be at least 32 characters".into(),
        ));
    }

    let now = Utc::now();
    let exp = now + Duration::hours(JWT_EXPIRATION_HOURS);
    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        exp: exp.timestamp(),
        iat: now.timestamp(),
    };
    let token = jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("jwt: {e}")))?;
    Ok((token, exp))
}

fn sql_escape(s: &str) -> String {
    s.replace('\'', "''")
}
