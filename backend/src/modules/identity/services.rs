use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use chrono::Utc;
use getrandom::fill;
use sea_orm::{ActiveModelTrait, DatabaseTransaction, Set, TransactionTrait};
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

const PASSWORD_MIN_LENGTH: usize = 8;
const PASSWORD_MAX_LENGTH: usize = 128;
const EMAIL_MAX_LENGTH: usize = 254;

fn normalize_email(raw: &str) -> String {
    raw.trim().to_lowercase()
}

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
    let normalized_email = normalize_email(&req.email);

    let txn = state.db.begin().await?;

    if repositories::any_user_exists_in_txn(&txn).await? {
        return Err(AppError::BootstrapDone);
    }
    if repositories::email_taken_in_txn(&txn, &normalized_email).await? {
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
        email: Set(Some(normalized_email.clone())),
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
        Some(employee_id),
        &normalized_email,
        &password_hash,
        UserStatus::Active,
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

    let email = normalize_email(&req.email);
    let found = repositories::find_user_with_role_by_email(&state.db, &email).await?;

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
        employee_id: found.user.employee_id,
        email: found.user.email,
        role: role.as_claim().to_string(),
    })
}

async fn insert_user_in_txn(
    txn: &DatabaseTransaction,
    user_id: Uuid,
    employee_id: Option<Uuid>,
    email: &str,
    password_hash: &str,
    status: UserStatus,
) -> Result<(), AppError> {
    repositories::insert_user_with_password(txn, user_id, employee_id, email, password_hash, status)
        .await
}

fn validate_bootstrap_request(req: &BootstrapRequest) -> Result<(), AppError> {
    if req.email.trim().is_empty() {
        return Err(AppError::Validation("email is required".into()));
    }
    if !req.email.contains('@') || req.email.len() > EMAIL_MAX_LENGTH {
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

// ── Gestión de usuarios (backfill mini) ───────────────────────────────

use crate::core::audit::{AuditEntry, insert_audit_log};
use crate::core::pagination::{Page, build_page};
use crate::entities::users as users_entity;
use crate::modules::identity::dto::{
    AdminResetPasswordRequest, CreateUserRequest, ListUsersQuery, UpdateUserRequest, UserResponse,
};
use std::collections::HashMap;

pub async fn create_user(
    state: &AppState,
    actor_user_id: Uuid,
    actor_employee_id: Option<Uuid>,
    req: CreateUserRequest,
) -> Result<UserResponse, AppError> {
    validate_create_user(&req)?;
    let status = match req.status.as_deref() {
        Some(s) => parse_user_status(s)?,
        None => UserStatus::Active,
    };
    let status_str = user_status_to_str(status.clone());
    let password_hash = hash_password(&req.password)?;
    let normalized_email = normalize_email(&req.email);

    let employee = repositories::find_employee_active(&state.db, req.employee_id)
        .await?
        .ok_or_else(|| AppError::Validation("employee_id not found or deleted".into()))?;

    let txn = state.db.begin().await?;
    if repositories::email_taken_in_txn(&txn, &normalized_email).await? {
        return Err(AppError::Conflict {
            code: "user_email_taken",
            message: "A user with this email already exists.".into(),
        });
    }

    let user_id = Uuid::new_v4();
    repositories::insert_user_with_password(
        &txn,
        user_id,
        Some(req.employee_id),
        &normalized_email,
        &password_hash,
        status,
    )
    .await
    .map_err(translate_user_db_err)?;

    let after_value = serde_json::json!({
        "id": user_id,
        "employee_id": req.employee_id,
        "email": normalized_email,
        "status": status_str,
    });
    let entry = AuditEntry {
        actor_user_id: Some(actor_user_id),
        actor_employee_id,
        entity_table: "user",
        entity_id: user_id,
        action: "create",
        before_data: None,
        after_data: Some(after_value),
        reason: None,
    };
    insert_audit_log(&txn, &entry).await?;

    txn.commit().await?;

    let user = repositories::find_user_by_id(&state.db, user_id)
        .await?
        .ok_or_else(|| AppError::Internal("user not found after insert".into()))?;
    Ok(to_user_response(&user, Some(&employee)))
}

pub async fn list_users(
    state: &AppState,
    query: ListUsersQuery,
) -> Result<Page<UserResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let fetch_limit = (limit as u64).saturating_add(1);

    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(crate::core::pagination::decode_cursor(c)?),
        None => None,
    };
    let status = match query.status.as_deref() {
        Some(s) => Some(parse_user_status(s)?),
        None => None,
    };

    let rows = repositories::list_users_paginated(
        &state.db,
        cursor,
        fetch_limit,
        status,
        query.email.clone(),
        query.employee_id,
    )
    .await?;

    let emp_ids: Vec<Uuid> = rows.iter().filter_map(|r| r.employee_id).collect();
    let emps = repositories::list_employees_by_ids(&state.db, emp_ids).await?;
    let emp_map: HashMap<Uuid, employees::Model> = emps.into_iter().map(|m| (m.id, m)).collect();

    let responses: Vec<UserResponse> = rows
        .iter()
        .map(|u| {
            let emp = u.employee_id.and_then(|eid| emp_map.get(&eid));
            to_user_response(u, emp)
        })
        .collect();

    Ok(build_page(responses, limit, |r| (r.created_at, r.id)))
}

pub async fn get_user(state: &AppState, id: Uuid) -> Result<UserResponse, AppError> {
    let user = repositories::find_user_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let employee = match user.employee_id {
        Some(eid) => repositories::find_employee_by_id(&state.db, eid).await?,
        None => None,
    };
    Ok(to_user_response(&user, employee.as_ref()))
}

pub async fn update_user(
    state: &AppState,
    actor_user_id: Uuid,
    actor_employee_id: Option<Uuid>,
    id: Uuid,
    req: UpdateUserRequest,
) -> Result<UserResponse, AppError> {
    validate_update_user(&req)?;

    let current = repositories::find_user_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let normalized_new_email = req.email.as_deref().map(|e| e.trim().to_lowercase());
    let new_email_changed = match &normalized_new_email {
        Some(e) => *e != current.email.to_lowercase(),
        None => false,
    };
    let new_status = req.status.as_deref().map(parse_user_status).transpose()?;
    let new_status_changed = match (&new_status, &current.status) {
        (Some(n), c) => n != c,
        _ => false,
    };

    if !new_email_changed && !new_status_changed {
        // Nada que cambiar.
        let employee = match current.employee_id {
            Some(eid) => repositories::find_employee_by_id(&state.db, eid).await?,
            None => None,
        };
        return Ok(to_user_response(&current, employee.as_ref()));
    }

    if new_email_changed {
        let email = normalized_new_email
            .as_deref()
            .expect("new_email_changed implies normalized_new_email is Some");
        if repositories::email_taken_excluding(&state.db, email, id).await? {
            return Err(AppError::Conflict {
                code: "user_email_taken",
                message: "A user with this email already exists.".into(),
            });
        }
    }

    let txn = state.db.begin().await?;
    if new_email_changed {
        let email = normalized_new_email
            .as_deref()
            .expect("new_email_changed implies normalized_new_email is Some");
        repositories::update_user_email(&txn, id, email).await?;
    }
    if let Some(s) = new_status.clone() {
        repositories::update_user_status(&txn, id, s).await?;
    }

    let before_value = serde_json::json!({
        "id": current.id,
        "email": current.email,
        "status": user_status_to_str(current.status.clone()),
    });
    let after_user = repositories::find_user_by_id(&txn, id)
        .await?
        .ok_or_else(|| AppError::Internal("user not found after update".into()))?;
    let after_value = serde_json::json!({
        "id": after_user.id,
        "email": after_user.email,
        "status": user_status_to_str(after_user.status.clone()),
    });
    let entry = AuditEntry {
        actor_user_id: Some(actor_user_id),
        actor_employee_id,
        entity_table: "user",
        entity_id: id,
        action: "update",
        before_data: Some(before_value),
        after_data: Some(after_value),
        reason: None,
    };
    insert_audit_log(&txn, &entry).await?;
    txn.commit().await?;

    let updated = repositories::find_user_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::Internal("user not found after update".into()))?;
    let employee = match updated.employee_id {
        Some(eid) => repositories::find_employee_by_id(&state.db, eid).await?,
        None => None,
    };
    Ok(to_user_response(&updated, employee.as_ref()))
}

/// Soft delete: cambia el status a `blocked`. Mantiene trazabilidad
/// (la fila sigue existiendo, no se elimina físicamente).
pub async fn delete_user(
    state: &AppState,
    actor_user_id: Uuid,
    actor_employee_id: Option<Uuid>,
    actor_role: &str,
    id: Uuid,
) -> Result<(), AppError> {
    if actor_role == "director" && actor_user_id == id {
        return Err(AppError::Conflict {
            code: "user_cannot_remove_self",
            message: "A user cannot block themselves.".into(),
        });
    }

    let current = repositories::find_user_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if current.status == UserStatus::Blocked {
        return Err(AppError::Conflict {
            code: "user_already_blocked",
            message: "User is already blocked.".into(),
        });
    }

    let txn = state.db.begin().await?;
    repositories::update_user_status(&txn, id, UserStatus::Blocked).await?;

    let before_value = serde_json::json!({
        "id": current.id,
        "email": current.email,
        "status": user_status_to_str(current.status.clone()),
    });
    let entry = AuditEntry {
        actor_user_id: Some(actor_user_id),
        actor_employee_id,
        entity_table: "user",
        entity_id: id,
        action: "block",
        before_data: Some(before_value),
        after_data: None,
        reason: None,
    };
    insert_audit_log(&txn, &entry).await?;
    txn.commit().await?;
    Ok(())
}

pub async fn admin_reset_password(
    state: &AppState,
    actor_user_id: Uuid,
    actor_employee_id: Option<Uuid>,
    id: Uuid,
    req: AdminResetPasswordRequest,
) -> Result<(), AppError> {
    if req.new_password.len() < PASSWORD_MIN_LENGTH {
        return Err(AppError::Validation(format!(
            "new_password must be at least {PASSWORD_MIN_LENGTH} characters"
        )));
    }
    if req.new_password.len() > PASSWORD_MAX_LENGTH {
        return Err(AppError::Validation(format!(
            "new_password must be at most {PASSWORD_MAX_LENGTH} characters"
        )));
    }
    let password_hash = hash_password(&req.new_password)?;

    let _current = repositories::find_user_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let txn = state.db.begin().await?;
    repositories::update_user_password(&txn, id, &password_hash).await?;
    let entry = AuditEntry {
        actor_user_id: Some(actor_user_id),
        actor_employee_id,
        entity_table: "user",
        entity_id: id,
        action: "password_reset",
        before_data: None,
        after_data: None,
        reason: Some("admin reset"),
    };
    insert_audit_log(&txn, &entry).await?;
    txn.commit().await?;
    Ok(())
}

// ── Gestión de usuarios: helpers ──────────────────────────────────────

fn validate_create_user(req: &CreateUserRequest) -> Result<(), AppError> {
    if req.email.trim().is_empty() || !req.email.contains('@') || req.email.len() > 254 {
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
    Ok(())
}

fn validate_update_user(req: &UpdateUserRequest) -> Result<(), AppError> {
    if req.email.is_none() && req.status.is_none() {
        return Err(AppError::Validation(
            "at least one of email or status must be provided".into(),
        ));
    }
    if let Some(email) = req.email.as_deref()
        && (email.trim().is_empty() || !email.contains('@') || email.len() > 254)
    {
        return Err(AppError::Validation("invalid email format".into()));
    }
    Ok(())
}

fn parse_user_status(s: &str) -> Result<UserStatus, AppError> {
    match s {
        "active" => Ok(UserStatus::Active),
        "inactive" => Ok(UserStatus::Inactive),
        "blocked" => Ok(UserStatus::Blocked),
        other => Err(AppError::Validation(format!(
            "invalid user status '{other}'"
        ))),
    }
}

fn user_status_to_str(s: UserStatus) -> String {
    match s {
        UserStatus::Active => "active".to_string(),
        UserStatus::Inactive => "inactive".to_string(),
        UserStatus::Blocked => "blocked".to_string(),
    }
}

fn employee_type_to_str(t: EmployeeType) -> String {
    match t {
        EmployeeType::Teacher => "teacher".to_string(),
        EmployeeType::Administrative => "administrative".to_string(),
        EmployeeType::Director => "director".to_string(),
        EmployeeType::Coordinator => "coordinator".to_string(),
    }
}

fn to_user_response(u: &users_entity::Model, employee: Option<&employees::Model>) -> UserResponse {
    UserResponse {
        id: u.id,
        employee_id: u.employee_id,
        email: u.email.clone(),
        status: user_status_to_str(u.status.clone()),
        created_at: u.created_at.into(),
        updated_at: u.updated_at.into(),
        employee: employee.map(|e| crate::modules::identity::dto::UserEmployeeSummary {
            id: e.id,
            employee_code: e.employee_code.clone(),
            employee_type: employee_type_to_str(e.employee_type.clone()),
        }),
    }
}

fn translate_user_db_err(e: AppError) -> AppError {
    use crate::core::errors::{constraint_name, is_unique_violation};
    if !is_unique_violation(e.db_ref()) {
        return e;
    }
    match constraint_name(e.db_ref()) {
        Some("users_employee_id_key") => AppError::Conflict {
            code: "user_employee_already_linked",
            message: "This employee already has a user account.".into(),
        },
        Some("users_email_key") => AppError::Conflict {
            code: "user_email_taken",
            message: "A user with this email already exists.".into(),
        },
        _ => AppError::Conflict {
            code: "user_employee_already_linked",
            message: "This employee already has a user account.".into(),
        },
    }
}

trait DbErrExtForUser {
    fn db_ref(&self) -> &sea_orm::DbErr;
}

impl DbErrExtForUser for AppError {
    fn db_ref(&self) -> &sea_orm::DbErr {
        match self {
            AppError::Db(e) => e,
            _ => panic!("translate_user_db_err called on non-Db error"),
        }
    }
}
