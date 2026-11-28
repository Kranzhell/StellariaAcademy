//! Casos de uso del directorio: representantes.

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DatabaseConnection, QuerySelect,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        enrollments,
        guardians::{self, ActiveModel},
        people, student_guardians,
    },
    services::directory::{
        enrollment_status_condition_for_courses, resolve_or_create_person, trimmed_opt,
        trimmed_text,
    },
    views::{
        common::Page,
        directory::{
            CreateGuardianRequest, GuardianResponse, ListGuardiansQuery, UpdateGuardianRequest,
        },
    },
};

/// Crea un representante reutilizando una persona o creando una nueva en la
/// misma transacción.
///
/// # Errors
///
/// `400` si los datos no son válidos; `404` si `person_id` no existe;
/// `409 person_already_guardian`.
pub async fn create(ctx: &AppContext, req: &CreateGuardianRequest) -> Result<GuardianResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();

    let txn = ctx.db.begin().await?;
    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;

    if guardians::Model::exists_for_person(&txn, person_id).await? {
        return Err(errors::business_conflict(
            "person_already_guardian",
            "This person is already registered as a guardian",
        ));
    }

    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        person_id: ActiveValue::Set(person_id),
        occupation: ActiveValue::Set(trimmed_opt(&req.occupation)),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await?;
    txn.commit().await?;

    let person = people::Model::find_active_by_id(&ctx.db, person_id).await?;
    Ok(GuardianResponse::from_parts(&model, &person))
}

/// Ids de representantes vinculados a estudiantes con matrícula activa en los
/// cursos indicados. Es el recorte del docente, equivalente al que `/students`
/// aplica por matrícula directa.
///
/// # Errors
///
/// Cuando falla alguna de las dos consultas.
async fn visible_guardian_ids(db: &DatabaseConnection, course_ids: &[Uuid]) -> Result<Vec<Uuid>> {
    if course_ids.is_empty() {
        return Ok(Vec::new());
    }
    let student_ids: Vec<Uuid> = enrollments::Entity::find()
        .select_only()
        .column(enrollments::Column::StudentId)
        .filter(enrollments::Column::DeletedAt.is_null())
        .filter(enrollment_status_condition_for_courses(db, course_ids).await?)
        .filter(enrollments::Column::CourseId.is_in(course_ids.to_vec()))
        .into_tuple()
        .all(db)
        .await?;
    if student_ids.is_empty() {
        return Ok(Vec::new());
    }
    let guardian_ids: Vec<Uuid> = student_guardians::Entity::find()
        .select_only()
        .column(student_guardians::Column::GuardianId)
        .filter(student_guardians::Column::StudentId.is_in(student_ids))
        .into_tuple()
        .all(db)
        .await?;
    Ok(guardian_ids)
}

/// Lista representantes activos paginados.
///
/// `visible_course_ids`, cuando se aporta, recorta a los representantes de los
/// estudiantes matriculados en esos cursos (`Some(&[])` → página vacía).
pub async fn list(
    ctx: &AppContext,
    query: &ListGuardiansQuery,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<Page<GuardianResponse>> {
    let allowed_ids = match visible_course_ids {
        Some(course_ids) => Some(visible_guardian_ids(&ctx.db, course_ids).await?),
        None => None,
    };
    let page = guardians::Model::paginate_directory(
        &ctx.db,
        &query.pagination,
        query.q.as_deref(),
        allowed_ids.as_deref(),
    )
    .await?;
    Ok(Page::map(page, |(guardian, person)| {
        let person = person.expect("guardian.person_id is NOT NULL and FK-enforced");
        GuardianResponse::from_parts(&guardian, &person)
    }))
}

/// Devuelve un representante activo por id.
///
/// Con `visible_course_ids` (docente) el representante fuera del alcance se
/// devuelve como `404 not_found`.
///
/// # Errors
///
/// `404` si no existe, está borrado o queda fuera del alcance del docente.
pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<GuardianResponse> {
    let (guardian, person) = guardians::Model::find_active_with_person(&ctx.db, id).await?;
    if let Some(course_ids) = visible_course_ids
        && !visible_guardian_ids(&ctx.db, course_ids)
            .await?
            .contains(&id)
    {
        return Err(errors::not_found_error("Guardian not found"));
    }
    Ok(GuardianResponse::from_parts(&guardian, &person))
}

/// Edita la ocupación de un representante activo. Cadena vacía la limpia.
///
/// # Errors
///
/// `404` si no existe.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateGuardianRequest,
) -> Result<GuardianResponse> {
    let (model, person) = guardians::Model::find_active_with_person(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    if let Some(occupation) = req.occupation.as_deref() {
        active.occupation = ActiveValue::Set(trimmed_text(occupation));
    }
    let updated = active.update(&ctx.db).await?;
    Ok(GuardianResponse::from_parts(&updated, &person))
}

/// Aplica soft-delete a un representante activo.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrado.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let (model, _person) = guardians::Model::find_active_with_person(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}
