
use std::collections::HashMap;

use loco_rs::{model::ModelError, prelude::*};
use uuid::Uuid;

use crate::{
    core::Page,
    core::unique_violation_constraint,
    errors,
    models::{
        _entities::{academic_audit_logs, people},
        employees,
        users::{self, Model},
    },
};

use chrono::{DateTime, Utc};
use loco_rs::model::query::PaginationQuery;
use serde::{Deserialize, Serialize};

use crate::core::enums::user_status_to_str;

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub employee_id: Uuid,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Serialize)]
pub struct CreateUserResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    pub temporary_password: String,
}

#[derive(Debug, Serialize)]
pub struct ResetUserPasswordResponse {
    #[serde(flatten)]
    pub user: UserResponse,
    pub temporary_password: String,
}

#[derive(Debug, Deserialize)]
pub struct ListUsersQuery {
    pub employee_id: Option<Uuid>,
    pub q: Option<String>,
    pub status: Option<String>,
    #[serde(flatten)]
    pub pagination: PaginationQuery,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub status: String,
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    pub role: Option<String>,
    pub created_at: DateTime<Utc>,
    pub must_change_password: bool,
}

impl UserResponse {
    #[must_use]
    pub fn new(user: &Model) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            status: user_status_to_str(user.status).to_string(),
            employee_id: user.employee_id,
            employee_name: None,
            role: None,
            created_at: user.created_at.with_timezone(&Utc),
            must_change_password: user.must_change_password,
        }
    }
}

pub fn parse_status(raw: &str) -> Result<crate::models::_entities::sea_orm_active_enums::UserStatus, String> {
    match raw.trim().to_lowercase().as_str() {
        "active" => Ok(crate::models::_entities::sea_orm_active_enums::UserStatus::Active),
        "inactive" => Ok(crate::models::_entities::sea_orm_active_enums::UserStatus::Inactive),
        "blocked" => Ok(crate::models::_entities::sea_orm_active_enums::UserStatus::Blocked),
        other => Err(format!(
            "invalid status '{other}' (expected active, inactive or blocked)"
        )),
    }
}

pub async fn update_username(
    ctx: &AppContext,
    user_id: Uuid,
    new_username: &str,
    actor_user_id: Option<Uuid>,
) -> ModelResult<Model> {
    users::validate_username(new_username).map_err(|message| ModelError::msg(&message))?;
    let normalized = users::normalize_username(new_username);
    let txn = ctx.db.begin().await?;

    let current = users::Entity::find_by_id(user_id)
        .one(&txn)
        .await?
        .ok_or(ModelError::EntityNotFound)?;

    if current.username == normalized {
        return Ok(current);
    }

    if Model::username_exists(&txn, &normalized).await? {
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

pub async fn create(ctx: &AppContext, req: &CreateUserRequest) -> Result<CreateUserResponse> {
    let txn = ctx.db.begin().await?;

    let employee = employees::Entity::find_by_id(req.employee_id)
        .filter(employees::Column::DeletedAt.is_null())
        .one(&txn)
        .await?
        .ok_or_else(|| errors::not_found_error("Employee not found"))?;

    if Model::find_by_employee_id(&txn, employee.id)
        .await?
        .is_some()
    {
        return Err(errors::business_conflict(
            "employee_already_has_user",
            "This employee already has a user account",
        ));
    }

    let username = users::normalize_username(&req.username);
    let email = users::normalize_email(&req.email);
    if Model::username_exists(&txn, &username).await? {
        return Err(errors::username_taken());
    }
    if Model::email_exists(&txn, &email).await? {
        return Err(errors::email_taken());
    }

    let temporary_password = users::temporary_password();
    let user = Model::insert_with_password_flags(
        &txn,
        &username,
        &email,
        &temporary_password,
        Some(employee.id),
        true,
    )
    .await
    .map_err(map_user_insert_violation)?;
    txn.commit().await?;

    Ok(CreateUserResponse {
        user: UserResponse::new(&user),
        temporary_password,
    })
}

async fn load_people(
    db: &DatabaseConnection,
    employees: &[Option<employees::Model>],
) -> Result<HashMap<Uuid, people::Model>> {
    let person_ids: Vec<Uuid> = employees
        .iter()
        .filter_map(|employee| employee.as_ref().map(|employee| employee.person_id))
        .collect();
    if person_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let people = people::Entity::find()
        .filter(people::Column::Id.is_in(person_ids))
        .all(db)
        .await?;
    Ok(people
        .into_iter()
        .map(|person| (person.id, person))
        .collect())
}

pub async fn list(ctx: &AppContext, query: &ListUsersQuery) -> Result<Page<UserResponse>> {
    let status = query
        .status
        .as_deref()
        .map(parse_status)
        .transpose()
        .map_err(errors::validation_error)?;
    let page = Model::paginate_directory(
        &ctx.db,
        &query.pagination,
        query.employee_id,
        status,
        query.q.as_deref(),
    )
    .await?;
    let employee_rows: Vec<Option<employees::Model>> = page
        .page
        .iter()
        .map(|(_, employee)| employee.clone())
        .collect();
    let people = load_people(&ctx.db, &employee_rows).await?;
    Ok(Page::map(page, |(user, employee)| {
        let person = employee
            .as_ref()
            .and_then(|employee| people.get(&employee.person_id));
        UserResponse::from_parts(&user, employee.as_ref(), person)
    }))
}

pub async fn get(ctx: &AppContext, user_id: Uuid) -> Result<UserResponse> {
    let (user, employee) = users::Entity::find_by_id(user_id)
        .find_also_related(employees::Entity)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("User not found"))?;
    let person = match &employee {
        Some(employee) => {
            people::Entity::find_by_id(employee.person_id)
                .one(&ctx.db)
                .await?
        }
        None => None,
    };
    Ok(UserResponse::from_parts(
        &user,
        employee.as_ref(),
        person.as_ref(),
    ))
}

pub async fn reset_password(ctx: &AppContext, user_id: Uuid) -> Result<ResetUserPasswordResponse> {
    let user = Model::find_by_id(&ctx.db, &user_id.to_string())
        .await
        .map_err(|err| match err {
            ModelError::EntityNotFound => errors::not_found_error("User not found"),
            other => other.into(),
        })?;

    let temporary_password = users::temporary_password();
    let updated = user
        .into_active_model()
        .reset_password_flags(&ctx.db, &temporary_password, true)
        .await?;
    Ok(ResetUserPasswordResponse {
        user: UserResponse::new(&updated),
        temporary_password,
    })
}

pub fn map_user_insert_violation(err: ModelError) -> Error {
    match err {
        ModelError::DbErr(db_err) => {
            let constraint = unique_violation_constraint(&db_err).map(str::to_string);
            match constraint.as_deref() {
                Some("ux_users_username_lower") => errors::username_taken(),
                Some("ux_users_email_lower") => errors::email_taken(),
                Some("users_employee_id_key") => errors::business_conflict(
                    "employee_already_has_user",
                    "This employee already has a user account",
                ),
                _ => db_err.into(),
            }
        }
        other => other.into(),
    }
}
