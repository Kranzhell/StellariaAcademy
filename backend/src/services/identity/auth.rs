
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
    core::enums::{document_type_to_str, employee_type_to_str, parse_document_type},
    services::school_profile::cached,
};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct LoginParams {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BootstrapParams {
    pub username: String,
    pub email: String,
    pub password: String,
    pub first_names: String,
    pub last_names: String,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
}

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
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
    pub must_change_password: bool,
}

impl LoginResponse {
    #[must_use]
    pub fn new(user: &users::Model, token: &str, role: &str, expiration_seconds: u64) -> Self {
        Self {
            token: token.to_owned(),
            expires_at: Utc::now() + Duration::seconds(expiration_seconds as i64),
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
            must_change_password: user.must_change_password,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PublicContextResponse {
    pub initialized: bool,
    pub smtp_configured: bool,
    pub school_name: Option<String>,
    pub logo_etag: Option<String>,
    pub logo_url: Option<String>,
    pub setup_available: bool,
}

impl PublicContextResponse {
    #[must_use]
    pub fn new(
        initialized: bool,
        smtp_configured: bool,
        school_name: Option<String>,
        logo: Option<(String, String)>,
        setup_available: bool,
    ) -> Self {
        let (logo_etag, logo_url) = logo.unzip();
        Self {
            initialized,
            smtp_configured,
            school_name,
            logo_etag,
            logo_url,
            setup_available,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CurrentResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub position: Option<String>,
    pub specialty: Option<String>,
    pub employee_type: Option<String>,
    pub must_change_password: bool,
}

impl CurrentResponse {
    #[must_use]
    pub fn new(user: &users::Model, role: &str) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
            first_names: None,
            last_names: None,
            document_type: None,
            document_number: None,
            position: None,
            specialty: None,
            employee_type: None,
            must_change_password: user.must_change_password,
        }
    }

    #[must_use]
    pub fn with_profile(
        mut self,
        person: Option<&people::Model>,
        employee: Option<&employees::Model>,
    ) -> Self {
        if let Some(employee) = employee {
            self.position = employee.position.clone();
            self.specialty = employee.specialty.clone();
            self.employee_type = Some(employee_type_to_str(employee.employee_type).to_string());
        }
        if let Some(person) = person {
            self.first_names = Some(person.first_names.clone());
            self.last_names = Some(person.last_names.clone());
            self.document_type = person
                .document_type
                .map(document_type_to_str)
                .map(str::to_string);
            self.document_number = person.document_number.clone();
        }
        self
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BootstrapResponse {
    pub user_id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub employee_id: Option<Uuid>,
}

impl BootstrapResponse {
    #[must_use]
    pub fn new(user: &users::Model, role: &str) -> Self {
        Self {
            user_id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
            role: role.to_owned(),
            employee_id: user.employee_id,
        }
    }
}

pub async fn bootstrap(
    ctx: &AppContext,
    params: &BootstrapParams,
) -> Result<(Model, &'static str)> {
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

pub async fn public_context(ctx: &AppContext) -> Result<PublicContextResponse> {
    let initialized = Model::any_exists(&ctx.db).await?;
    let smtp_configured = smtp_configured(ctx.config.mailer.as_ref());

    let profile = cached(ctx).await?;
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

pub async fn forgot(ctx: &AppContext, params: &ForgotParams) -> Result<()> {
    let Ok(user) = Model::find_by_email(&ctx.db, &params.email).await else {
        return Ok(());
    };

    let user = user
        .into_active_model()
        .set_forgot_password_sent(&ctx.db)
        .await?;

    AuthMailer::forgot_password(ctx, &user.email, &user.username, user.reset_token.as_deref())
        .await?;

    Ok(())
}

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

pub async fn change_password(
    ctx: &AppContext,
    user_id: Uuid,
    req: &ChangePasswordRequest,
) -> Result<()> {
    let model = Model::find_by_id(&ctx.db, &user_id.to_string()).await?;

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

#[derive(Debug, Clone, Copy)]
pub struct LiveIdentity {
    pub must_change_password: bool,
    pub role: &'static str,
    pub employee_id: Option<Uuid>,
}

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
