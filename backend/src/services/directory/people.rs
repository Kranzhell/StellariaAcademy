//! Casos de uso del directorio: personas.

use loco_rs::model::query::PaginationQuery;
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{DocumentType, GenderType},
        employees, enrollments, guardians,
        people::{self, ActiveModel, Model},
        student_guardians, students,
    },
    services::directory::{
        enrollment_status_condition_for_courses, map_unique_violation, trimmed_opt, trimmed_text,
    },
    views::{
        common::Page,
        directory::{
            EmployeeProfileRef, GuardianProfileRef, PeopleSearchQuery, PersonInput,
            PersonProfilesResponse, PersonResponse, PersonSearchHit, StudentProfileRef,
            UpdatePersonRequest, employee_type_to_str, parse_document_type, parse_gender,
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
    create_in_txn_with_code(txn, req, now, "person_document_taken").await
}

/// Igual que [`create_in_txn`] pero con el código de conflicto parametrizable.
/// Las altas compuestas lo usan para devolver `guardian_document_taken` cuando
/// la cédula duplicada pertenece a un representante nuevo.
///
/// # Errors
///
/// `400` si el documento no es válido; `409 <conflict_code>` si el documento
/// activo ya existe.
pub(crate) async fn create_in_txn_with_code(
    txn: &sea_orm::DatabaseTransaction,
    req: &PersonInput,
    now: DateTimeWithTimeZone,
    conflict_code: &'static str,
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
            conflict_code,
            "A person with this document already exists",
        )
    })
}

/// Lista personas activas paginadas (`page`/`page_size`).
pub async fn list(ctx: &AppContext, query: &PaginationQuery) -> Result<Page<PersonResponse>> {
    let page = Model::paginate_active(&ctx.db, query).await?;
    Ok(Page::from_query(page))
}

/// Devuelve una persona activa por id. Con `visible_course_ids` (docente) solo
/// se permite si la persona es estudiante matriculado —o representante vinculado
/// a ese estudiante— en alguno de sus cursos.
///
/// # Errors
///
/// `404` si no existe, está borrada o queda fuera del alcance docente.
pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<PersonResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    ensure_visible_to_teacher(ctx, id, visible_course_ids).await?;
    Ok(PersonResponse::from(&model))
}

/// Devuelve los perfiles activos (empleado, estudiante, representante) que
/// cuelgan de una persona activa. Mismo recorte que [`get`].
///
/// # Errors
///
/// `404` si la persona no existe, está borrada o queda fuera del alcance.
pub async fn profiles(
    ctx: &AppContext,
    id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<PersonProfilesResponse> {
    Model::find_active_by_id(&ctx.db, id).await?;
    ensure_visible_to_teacher(ctx, id, visible_course_ids).await?;
    profiles_on(&ctx.db, id).await
}

/// Comprueba el alcance docente sobre una persona. `None` significa rol global.
///
/// # Errors
///
/// `404` si la persona no está relacionada con los cursos visibles.
pub async fn ensure_visible_to_teacher(
    ctx: &AppContext,
    person_id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<()> {
    let Some(course_ids) = visible_course_ids else {
        return Ok(());
    };
    let in_scope_students: Vec<Uuid> = if course_ids.is_empty() {
        Vec::new()
    } else {
        enrollments::Entity::find()
            .select_only()
            .column(enrollments::Column::StudentId)
            .filter(enrollments::Column::DeletedAt.is_null())
            .filter(enrollment_status_condition_for_courses(&ctx.db, course_ids).await?)
            .filter(enrollments::Column::CourseId.is_in(course_ids.to_vec()))
            .into_tuple()
            .all(&ctx.db)
            .await?
    };

    let person_students: Vec<Uuid> = students::Entity::find()
        .select_only()
        .column(students::Column::Id)
        .filter(students::Column::PersonId.eq(person_id))
        .filter(students::Column::DeletedAt.is_null())
        .into_tuple()
        .all(&ctx.db)
        .await?;
    if person_students
        .iter()
        .any(|student_id| in_scope_students.contains(student_id))
    {
        return Ok(());
    }

    let person_guardians: Vec<Uuid> = guardians::Entity::find()
        .select_only()
        .column(guardians::Column::Id)
        .filter(guardians::Column::PersonId.eq(person_id))
        .filter(guardians::Column::DeletedAt.is_null())
        .into_tuple()
        .all(&ctx.db)
        .await?;
    if !person_guardians.is_empty() && !in_scope_students.is_empty() {
        let linked = student_guardians::Entity::find()
            .filter(student_guardians::Column::GuardianId.is_in(person_guardians))
            .filter(student_guardians::Column::StudentId.is_in(in_scope_students))
            .one(&ctx.db)
            .await?;
        if linked.is_some() {
            return Ok(());
        }
    }

    Err(errors::not_found_error("Person not found"))
}

/// Perfiles activos de una persona sobre cualquier conexión (pool o txn).
///
/// # Errors
///
/// Cuando falla alguna de las tres consultas de perfiles.
pub(crate) async fn profiles_on(
    db: &sea_orm::DatabaseConnection,
    id: Uuid,
) -> Result<PersonProfilesResponse> {
    let employee = employees::Model::find_active_by_person_id(db, id)
        .await?
        .map(|employee| EmployeeProfileRef {
            id: employee.id,
            employee_code: employee.employee_code.clone(),
            employee_type: employee_type_to_str(employee.employee_type).to_string(),
            position: employee.position.clone(),
        });
    let student = students::Model::find_active_by_person_id(db, id)
        .await?
        .map(|student| StudentProfileRef {
            id: student.id,
            student_code: student.student_code.clone(),
        });
    let guardian = guardians::Model::find_active_by_person_id(db, id)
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

/// Edita los datos de una persona activa.
///
/// El documento es opcional: las personas sin cédula pueden editar nombre o
/// teléfono sin enviarlo. Cuando se envía el par se normaliza y el índice
/// único parcial traduce la colisión a `409 person_document_taken`.
/// `email: Some("")` borra el email de contacto.
///
/// # Errors
///
/// `404` si no existe; `400` si el documento, el género u otro campo no son
/// válidos; `409 person_document_taken` si la cédula ya pertenece a otra
/// persona activa.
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
    if req.document_type.is_some() || req.document_number.is_some() {
        let (Some(raw_type), Some(raw_number)) =
            (req.document_type.as_deref(), req.document_number.as_deref())
        else {
            return Err(errors::validation_error(
                "document_type and document_number must be provided together",
            ));
        };
        let document_type = parse_document_type(raw_type).map_err(errors::validation_error)?;
        let document_number = people::normalize_document(document_type, raw_number);
        active.document_type = ActiveValue::Set(Some(document_type));
        active.document_number = ActiveValue::Set(Some(document_number));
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

    let updated = active.update(&ctx.db).await.map_err(|err| {
        map_unique_violation(
            err,
            "ux_people_document_active",
            "person_document_taken",
            "A person with this document already exists",
        )
    })?;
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

/// Busca personas con perfiles y cantidad de vínculos, máximo 10 resultados.
///
/// El ordenprioriza coincidencia exacta de documento, después prefijo de
/// apellido y finalmente apellido/nombre ascendente.
///
/// # Errors
///
/// `400` si el tipo de documento no es oficial; error de base en otro caso.
pub async fn search(ctx: &AppContext, query: &PeopleSearchQuery) -> Result<Vec<PersonSearchHit>> {
    let (document_type, normalized_document) = match (
        query.document_type.as_deref(),
        query.document_number.as_deref(),
    ) {
        (Some(raw_type), Some(raw_number)) => {
            let parsed = parse_document_type(raw_type).map_err(errors::validation_error)?;
            (
                Some(parsed),
                Some(people::normalize_document(parsed, raw_number)),
            )
        }
        _ => (None, None),
    };
    let term = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());

    let mut rows =
        Model::search(&ctx.db, document_type, normalized_document.as_deref(), term).await?;

    if let Some(term) = term {
        let lower = term.to_lowercase();
        let normalized_term = people::normalize_document(DocumentType::V, term);
        rows.sort_by(|left, right| {
            let exact = |person: &Model| {
                normalized_term.len() >= 5
                    && person.document_number.as_deref() == Some(normalized_term.as_str())
            };
            let prefix = |person: &Model| person.last_names.to_lowercase().starts_with(&lower);
            exact(left)
                .cmp(&exact(right))
                .reverse()
                .then_with(|| prefix(left).cmp(&prefix(right)).reverse())
                .then_with(|| left.last_names.cmp(&right.last_names))
                .then_with(|| left.first_names.cmp(&right.first_names))
        });
    }
    rows.truncate(10);

    let mut hits = Vec::with_capacity(rows.len());
    for person in rows {
        let profiles = profiles_on(&ctx.db, person.id).await?;
        let linked_students_count = match profiles.guardian.as_ref() {
            Some(guardian) => {
                student_guardians::Model::count_links_for_guardian(&ctx.db, guardian.id).await?
            }
            None => 0,
        };
        hits.push(PersonSearchHit {
            person: PersonResponse::from(&person),
            profiles,
            linked_students_count,
        });
    }
    Ok(hits)
}
