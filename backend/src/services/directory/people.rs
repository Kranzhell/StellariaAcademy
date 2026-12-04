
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

pub async fn create(ctx: &AppContext, req: &PersonInput) -> Result<PersonResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    let model = create_in_txn(&txn, req, now).await?;
    txn.commit().await?;
    Ok(PersonResponse::from(&model))
}

pub(crate) async fn create_in_txn(
    txn: &sea_orm::DatabaseTransaction,
    req: &PersonInput,
    now: DateTimeWithTimeZone,
) -> Result<Model> {
    create_in_txn_with_code(txn, req, now, "person_document_taken").await
}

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

pub async fn list(ctx: &AppContext, query: &PaginationQuery) -> Result<Page<PersonResponse>> {
    let page = Model::paginate_active(&ctx.db, query).await?;
    Ok(Page::from_query(page))
}

pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<PersonResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    ensure_visible_to_teacher(ctx, id, visible_course_ids).await?;
    Ok(PersonResponse::from(&model))
}

pub async fn profiles(
    ctx: &AppContext,
    id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<PersonProfilesResponse> {
    Model::find_active_by_id(&ctx.db, id).await?;
    ensure_visible_to_teacher(ctx, id, visible_course_ids).await?;
    profiles_on(&ctx.db, id).await
}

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

pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}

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
