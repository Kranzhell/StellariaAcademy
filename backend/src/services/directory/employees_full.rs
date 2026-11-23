//! Alta completa de empleado: persona, empleado y cuenta de acceso opcional
//! en una sola transacción. Si la cuenta falla (alias/email tomados), se
//! revierten también persona y empleado.

use loco_rs::prelude::*;
use sea_orm::entity::prelude::DateTimeWithTimeZone;

use crate::{
    errors,
    models::{users, users as user_model},
    services::directory::{employees, resolve_or_create_person},
    services::identity::users as user_service,
    views::directory::{CreateEmployeeFullRequest, CreateEmployeeFullResponse},
};

/// Crea el empleado y, si se pide, su cuenta de acceso de forma atómica.
///
/// # Errors
///
/// `400 validation_error` (validado en el controlador); `404 not_found` si el
/// `person_id` no existe; `409 person_document_taken`,
/// `person_already_employee`, `employee_code_taken`, `username_taken`,
/// `email_taken`, `employee_already_has_user`.
pub async fn create(
    ctx: &AppContext,
    req: &CreateEmployeeFullRequest,
) -> Result<CreateEmployeeFullResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;

    let person_id = resolve_or_create_person(
        &txn,
        req.employee.person_id,
        req.employee.person.as_ref(),
        now,
    )
    .await?;
    let employee = employees::create_in_txn(&txn, person_id, &req.employee, now).await?;

    let mut temporary_password = None;
    let user_id = match req.account.as_ref() {
        Some(account) => {
            if users::Model::find_by_employee_id(&txn, employee.id)
                .await?
                .is_some()
            {
                return Err(errors::business_conflict(
                    "employee_already_has_user",
                    "This employee already has a user account",
                ));
            }
            let username = user_model::normalize_username(&account.username);
            let email = user_model::normalize_email(&account.email);
            if users::Model::username_exists(&txn, &username).await? {
                return Err(errors::username_taken());
            }
            if users::Model::email_exists(&txn, &email).await? {
                return Err(errors::email_taken());
            }
            let generated = users::temporary_password();
            let user = users::Model::insert_with_password_flags(
                &txn,
                &username,
                &email,
                &generated,
                Some(employee.id),
                true,
            )
            .await
            .map_err(user_service::map_user_insert_violation)?;
            temporary_password = Some(generated);
            Some(user.id)
        }
        None => None,
    };

    txn.commit().await?;

    let employee_response = employees::get(ctx, employee.id).await?;
    let user_response = match user_id {
        Some(id) => Some(user_service::get(ctx, id).await?),
        None => None,
    };
    Ok(CreateEmployeeFullResponse {
        employee: employee_response,
        user: user_response,
        temporary_password,
    })
}
