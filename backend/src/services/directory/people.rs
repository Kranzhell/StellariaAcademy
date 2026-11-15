//! Casos de uso del directorio: personas.

use loco_rs::model::query::PaginationQuery;
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::GenderType,
        employees, guardians,
        people::{self, ActiveModel, Model},
        students,
    },
    services::directory::{map_unique_violation, trimmed_opt, trimmed_text},
    views::{
        common::Page,
        directory::{
            EmployeeProfileRef, GuardianProfileRef, PersonInput, PersonProfilesResponse,
            PersonResponse, StudentProfileRef, UpdatePersonRequest, employee_type_to_str,
            parse_document_type, parse_gender,
        },
    },
};

/// Crea una persona suelta. El documento se normaliza según su tipo.
///
/// # Errors
///
/// `400` si el documento no es válido; `409 person_document_taken` si el
/// documento activo ya existe.
pub async fn create(ctx: &AppContext, req: &PersonInput) -> Result<PersonResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    let model = create_in_txn(&txn, req, now).await?;
    txn.commit().await?;
    Ok(PersonResponse::from(&model))
}

/// Crea una persona dentro de una transacción abierta.
///
/// Compartida por el alta suelta y por las altas de empleado/estudiante/
/// representante que aceptan `person` anidada.
///
/// # Errors
///
/// `400` si el documento no es válido; `409 person_document_taken` si el
/// documento activo ya existe.
pub(crate) async fn create_in_txn(
    txn: &sea_orm::DatabaseTransaction,
    req: &PersonInput,
    now: DateTimeWithTimeZone,
) -> Result<Model> {
    let document_type = req
        .document_type
        .as_deref()
        .map(parse_document_type)
        .transpose()
        .map_err(errors::validation_error)?;
    let document_number = match (document_type, req.document_number.as_deref()) {
        (Some(document_type), Some(raw)) => Some(people::normalize_document(document_type, raw)),
        _ => None,
    };
    let gender = req
        .gender
        .as_deref()
        .map(parse_gender)
        .transpose()
        .map_err(errors::validation_error)?
        .unwrap_or(GenderType::Unspecified);

    ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        first_names: ActiveValue::Set(req.first_names.trim().to_string()),
        last_names: ActiveValue::Set(req.last_names.trim().to_string()),
        document_type: ActiveValue::Set(document_type),
        document_number: ActiveValue::Set(document_number),
        birth_date: ActiveValue::Set(req.birth_date),
        gender: ActiveValue::Set(gender),
        address: ActiveValue::Set(trimmed_opt(&req.address)),
        phone: ActiveValue::Set(trimmed_opt(&req.phone)),
        email: ActiveValue::Set(trimmed_opt(&req.email).map(|email| email.to_lowercase())),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .map_err(|err| {
        map_unique_violation(
            err,
            "ux_people_document_active",
            "person_document_taken",
            "A person with this document already exists",
        )
    })
}

/// Lista personas activas paginadas (`page`/`page_size`).
pub async fn list(ctx: &AppContext, query: &PaginationQuery) -> Result<Page<PersonResponse>> {
    let page = Model::paginate_active(&ctx.db, query).await?;
    Ok(Page::from_query(page))
}

/// Devuelve una persona activa por id.
///
/// # Errors
///
/// `404` si no existe o está borrada.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<PersonResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    Ok(PersonResponse::from(&model))
}

/// Devuelve los perfiles activos (empleado, estudiante, representante) que
/// cuelgan de una persona activa.
///
/// # Errors
///
/// `404` si la persona no existe o está borrada; error de base en otro caso.
pub async fn profiles(ctx: &AppContext, id: Uuid) -> Result<PersonProfilesResponse> {
    Model::find_active_by_id(&ctx.db, id).await?;

    let employee = employees::Model::find_active_by_person_id(&ctx.db, id)
        .await?
        .map(|employee| EmployeeProfileRef {
            id: employee.id,
            employee_code: employee.employee_code.clone(),
            employee_type: employee_type_to_str(employee.employee_type).to_string(),
            position: employee.position.clone(),
        });
    let student = students::Model::find_active_by_person_id(&ctx.db, id)
        .await?
        .map(|student| StudentProfileRef {
            id: student.id,
            student_code: student.student_code.clone(),
        });
    let guardian = guardians::Model::find_active_by_person_id(&ctx.db, id)
        .await?
        .map(|guardian| GuardianProfileRef {
            id: guardian.id,
            occupation: guardian.occupation.clone(),
        });

    Ok(PersonProfilesResponse {
        employee,
        student,
        guardian,
    })
}

/// Edita los datos de contacto de una persona activa.
///
/// El documento no se edita por API (índice único parcial + UX de conflicto).
/// `email: Some("")` borra el email de contacto.
///
/// # Errors
///
/// `404` si no existe; `400` si el género u otro campo no son válidos.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdatePersonRequest,
) -> Result<PersonResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();

    if let Some(first_names) = req.first_names.as_deref() {
        active.first_names = ActiveValue::Set(first_names.trim().to_string());
    }
    if let Some(last_names) = req.last_names.as_deref() {
        active.last_names = ActiveValue::Set(last_names.trim().to_string());
    }
    if let Some(birth_date) = req.birth_date {
        active.birth_date = ActiveValue::Set(birth_date);
    }
    if let Some(gender) = req.gender.as_deref() {
        active.gender = ActiveValue::Set(parse_gender(gender).map_err(errors::validation_error)?);
    }
    if let Some(address) = req.address.as_deref() {
        active.address = ActiveValue::Set(trimmed_text(address));
    }
    if let Some(phone) = req.phone.as_deref() {
        active.phone = ActiveValue::Set(trimmed_text(phone));
    }
    if let Some(email) = req.email.as_deref() {
        active.email = ActiveValue::Set(trimmed_text(email).map(|e| e.to_lowercase()));
    }

    let updated = active.update(&ctx.db).await?;
    Ok(PersonResponse::from(&updated))
}

/// Aplica soft-delete a una persona activa.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrada.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}
