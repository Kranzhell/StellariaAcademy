//! Casos de uso del directorio: estudiantes.

use loco_rs::model::query::PaginationQuery;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, DatabaseTransaction, DbErr, TransactionTrait,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        people,
        students::{self, ActiveModel},
    },
    services::directory::{
        map_unique_violation, resolve_or_create_person, trimmed_opt, trimmed_text,
        unique_violation_constraint,
    },
    views::{
        common::Page,
        directory::{CreateStudentRequest, StudentResponse, UpdateStudentRequest},
    },
};

/// Número de intentos ante una colisión concurrente del código autogenerado.
const AUTO_CODE_ATTEMPTS: usize = 3;

/// Crea un estudiante reutilizando una persona o creando una nueva en la misma
/// transacción. Si no se envía `student_code`, se autogenera `EST-####`.
///
/// # Errors
///
/// `400` si los datos no son válidos; `404` si `person_id` no existe;
/// `409 person_already_student` / `409 student_code_taken`.
pub async fn create(ctx: &AppContext, req: &CreateStudentRequest) -> Result<StudentResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();

    let txn = ctx.db.begin().await?;
    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;

    if students::Model::exists_for_person(&txn, person_id).await? {
        return Err(errors::business_conflict(
            "person_already_student",
            "This person is already registered as a student",
        ));
    }

    let model = match trimmed_opt(&req.student_code) {
        Some(code) => insert_student(&txn, person_id, Some(code.clone()), req.admission_date, now)
            .await
            .map_err(|err| map_code_collision(err, &code))?,
        None => insert_with_generated_code(&txn, person_id, req.admission_date, now).await?,
    };
    txn.commit().await?;

    let person = people::Model::find_active_by_id(&ctx.db, person_id).await?;
    Ok(StudentResponse::from_parts(&model, &person))
}

/// Inserta la fila de estudiante con el código indicado.
async fn insert_student(
    db: &impl ConnectionTrait,
    person_id: Uuid,
    student_code: Option<String>,
    admission_date: Option<chrono::NaiveDate>,
    now: DateTimeWithTimeZone,
) -> Result<students::Model, DbErr> {
    ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        person_id: ActiveValue::Set(person_id),
        student_code: ActiveValue::Set(student_code),
        admission_date: ActiveValue::Set(admission_date),
        exit_date: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(db)
    .await
}

fn map_code_collision(err: DbErr, code: &str) -> Error {
    map_unique_violation(
        err,
        "ux_students_code_active",
        "student_code_taken",
        format!("Student code '{code}' is already in use"),
    )
}

/// Inserta con un código secuencial libre. Cada intento usa un SAVEPOINT: en
/// PostgreSQL una violación de índice único deja la transacción abortada
/// (`25P02`) y solo `ROLLBACK TO SAVEPOINT` permite seguir dentro de ella.
async fn insert_with_generated_code(
    txn: &DatabaseTransaction,
    person_id: Uuid,
    admission_date: Option<chrono::NaiveDate>,
    now: DateTimeWithTimeZone,
) -> Result<students::Model> {
    for _ in 0..AUTO_CODE_ATTEMPTS {
        let code = students::Model::next_available_student_code(txn).await?;
        let savepoint = txn.begin().await?;
        match insert_student(
            &savepoint,
            person_id,
            Some(code.clone()),
            admission_date,
            now,
        )
        .await
        {
            Ok(model) => {
                savepoint.commit().await?;
                return Ok(model);
            }
            Err(err) => {
                let collision =
                    unique_violation_constraint(&err) == Some("ux_students_code_active");
                savepoint.rollback().await?;
                if collision {
                    continue;
                }
                return Err(map_code_collision(err, &code));
            }
        }
    }
    Err(errors::business_conflict(
        "student_code_taken",
        "Could not assign a unique student code",
    ))
}

/// Lista estudiantes activos paginados.
pub async fn list(ctx: &AppContext, query: &PaginationQuery) -> Result<Page<StudentResponse>> {
    let page = students::Model::paginate_active_with_person(&ctx.db, query).await?;
    Ok(Page::map(page, |(student, person)| {
        let person = person.expect("student.person_id is NOT NULL and FK-enforced");
        StudentResponse::from_parts(&student, &person)
    }))
}

/// Devuelve un estudiante activo por id.
///
/// # Errors
///
/// `404` si no existe o está borrado.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<StudentResponse> {
    let (student, person) = students::Model::find_active_with_person(&ctx.db, id).await?;
    Ok(StudentResponse::from_parts(&student, &person))
}

/// Edita un estudiante activo. `student_code` acepta cadena vacía para
/// limpiarse; `null` en `admission_date`/`exit_date` limpia la fecha; cuando
/// ambas quedan presentes, `exit_date` debe ser ≥ `admission_date`.
///
/// # Errors
///
/// `404` si no existe; `400` si los datos no son válidos;
/// `409 student_code_taken`.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateStudentRequest,
) -> Result<StudentResponse> {
    let (model, person) = students::Model::find_active_with_person(&ctx.db, id).await?;
    let admission_date = match req.admission_date {
        Some(value) => value,
        None => model.admission_date,
    };
    let exit_date = match req.exit_date {
        Some(value) => value,
        None => model.exit_date,
    };
    if let (Some(admission_date), Some(exit_date)) = (admission_date, exit_date)
        && exit_date < admission_date
    {
        return Err(errors::validation_error(
            "exit_date must be greater than or equal to admission_date",
        ));
    }

    let student_code = req
        .student_code
        .as_deref()
        .map(trimmed_text)
        .unwrap_or(model.student_code.clone());
    let mut active: ActiveModel = model.into();
    if req.student_code.is_some() {
        active.student_code = ActiveValue::Set(student_code.clone());
    }
    if let Some(admission_date) = req.admission_date {
        active.admission_date = ActiveValue::Set(admission_date);
    }
    if let Some(exit_date) = req.exit_date {
        active.exit_date = ActiveValue::Set(exit_date);
    }

    let updated = active.update(&ctx.db).await.map_err(|err| {
        map_unique_violation(
            err,
            "ux_students_code_active",
            "student_code_taken",
            format!(
                "Student code '{}' is already in use",
                student_code.as_deref().unwrap_or("")
            ),
        )
    })?;
    Ok(StudentResponse::from_parts(&updated, &person))
}

/// Aplica soft-delete a un estudiante activo.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrado.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let (model, _person) = students::Model::find_active_with_person(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}
