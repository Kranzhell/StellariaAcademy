
use std::collections::HashMap;

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DatabaseTransaction, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::{sea_orm_active_enums::UserStatus, users as users_entity},
        employees::{self, ActiveModel},
        people, users,
    },
    services::directory::{
        map_unique_violation, resolve_or_create_person, trimmed_opt, trimmed_text,
    },
    views::{
        common::Page,
        directory::{
            CreateEmployeeRequest, EmployeeResponse, ListEmployeesQuery, UpdateEmployeeRequest,
            parse_employee_type, validate_employee_birth_date,
        },
    },
};

pub async fn create(ctx: &AppContext, req: &CreateEmployeeRequest) -> Result<EmployeeResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;
    let model = create_in_txn(&txn, person_id, req, now).await?;
    txn.commit().await?;

    let person = people::Model::find_active_by_id(&ctx.db, person_id).await?;
    Ok(EmployeeResponse::from_parts(&model, &person))
}

pub(crate) async fn create_in_txn(
    txn: &DatabaseTransaction,
    person_id: Uuid,
    req: &CreateEmployeeRequest,
    now: DateTimeWithTimeZone,
) -> Result<employees::Model> {
    let employee_type =
        parse_employee_type(&req.employee_type).map_err(errors::validation_error)?;
    let person = people::Model::find_active_by_id(txn, person_id).await?;
    validate_employee_birth_date(person.birth_date, req.hired_on)
        .map_err(errors::validation_error)?;

    if employees::Model::exists_for_person(txn, person_id).await? {
        return Err(errors::business_conflict(
            "person_already_employee",
            "This person is already registered as an employee",
        ));
    }

    let employee_code = trimmed_opt(&req.employee_code);
    ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        person_id: ActiveValue::Set(person_id),
        employee_code: ActiveValue::Set(employee_code.clone()),
        employee_type: ActiveValue::Set(employee_type),
        position: ActiveValue::Set(trimmed_opt(&req.position)),
        specialty: ActiveValue::Set(trimmed_opt(&req.specialty)),
        hired_on: ActiveValue::Set(req.hired_on),
        ended_on: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .map_err(|err| {
        map_unique_violation(
            err,
            "ux_employees_code_active",
            "employee_code_taken",
            format!(
                "Employee code '{}' is already in use",
                employee_code.as_deref().unwrap_or("")
            ),
        )
    })
}

pub async fn list(ctx: &AppContext, query: &ListEmployeesQuery) -> Result<Page<EmployeeResponse>> {
    let employee_type = query
        .employee_type
        .as_deref()
        .map(parse_employee_type)
        .transpose()
        .map_err(errors::validation_error)?;
    let page = employees::Model::paginate_directory(
        &ctx.db,
        &query.pagination,
        employee_type,
        query.q.as_deref(),
    )
    .await?;
    let employee_ids: Vec<Uuid> = page.page.iter().map(|(employee, _)| employee.id).collect();
    let accounts = users::Entity::find()
        .filter(users_entity::Column::EmployeeId.is_in(employee_ids))
        .all(&ctx.db)
        .await?;
    let account_map: HashMap<Uuid, users::Model> = accounts
        .into_iter()
        .filter_map(|user| user.employee_id.map(|employee_id| (employee_id, user)))
        .collect();
    Ok(Page::map(page, |(employee, person)| {
        let person = person.expect("employee.person_id is NOT NULL and FK-enforced");
        let mut response = EmployeeResponse::from_parts(&employee, &person);
        if let Some(account) = account_map.get(&employee.id) {
            response.has_user = true;
            response.user_active = account.status == UserStatus::Active;
        }
        response
    }))
}

pub async fn get(ctx: &AppContext, id: Uuid) -> Result<EmployeeResponse> {
    let (employee, person) = employees::Model::find_active_with_person(&ctx.db, id).await?;
    Ok(EmployeeResponse::from_parts(&employee, &person))
}

pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateEmployeeRequest,
) -> Result<EmployeeResponse> {
    let (model, person) = employees::Model::find_active_with_person(&ctx.db, id).await?;
    let hired_on = req.hired_on.or(model.hired_on);
    let ended_on = match req.ended_on {
        Some(value) => value,
        None => model.ended_on,
    };
    if let (Some(hired_on), Some(ended_on)) = (hired_on, ended_on)
        && ended_on < hired_on
    {
        return Err(errors::validation_error(
            "ended_on must be greater than or equal to hired_on",
        ));
    }

    let employee_code = req
        .employee_code
        .as_deref()
        .map(trimmed_text)
        .unwrap_or(model.employee_code.clone());
    let mut active: ActiveModel = model.into();
    if req.employee_code.is_some() {
        active.employee_code = ActiveValue::Set(employee_code.clone());
    }
    if let Some(employee_type) = req.employee_type.as_deref() {
        active.employee_type =
            ActiveValue::Set(parse_employee_type(employee_type).map_err(errors::validation_error)?);
    }
    if let Some(position) = req.position.as_deref() {
        active.position = ActiveValue::Set(trimmed_text(position));
    }
    if let Some(specialty) = req.specialty.as_deref() {
        active.specialty = ActiveValue::Set(trimmed_text(specialty));
    }
    if let Some(hired_on) = req.hired_on {
        active.hired_on = ActiveValue::Set(Some(hired_on));
    }
    if let Some(ended_on) = req.ended_on {
        active.ended_on = ActiveValue::Set(ended_on);
    }

    let updated = active.update(&ctx.db).await.map_err(|err| {
        map_unique_violation(
            err,
            "ux_employees_code_active",
            "employee_code_taken",
            format!(
                "Employee code '{}' is already in use",
                employee_code.as_deref().unwrap_or("")
            ),
        )
    })?;
    Ok(EmployeeResponse::from_parts(&updated, &person))
}

pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let (model, _person) = employees::Model::find_active_with_person(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}
