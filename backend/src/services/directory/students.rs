//! Casos de uso del directorio: estudiantes.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, DatabaseTransaction, DbErr, QuerySelect,
    TransactionTrait, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::DocumentType,
        academic_levels, courses, enrollments, guardians, people, school_years, student_guardians,
        students::{self, ActiveModel},
    },
    services::directory::{
        enrollment_status_condition_for_courses, enrollment_status_condition_for_year,
        map_unique_violation, resolve_or_create_person, trimmed_opt, trimmed_text,
        unique_violation_constraint,
    },
    views::{
        common::Page,
        directory::{
            CourseRef, CreateStudentRequest, GuardianRef, ListStudentsQuery, StudentResponse,
            UpdateStudentRequest, relationship_to_str, validate_student_birth_date,
        },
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
    let (model, person_id) = create_in_txn(&txn, req, now).await?;
    txn.commit().await?;

    let person = people::Model::find_active_by_id(&ctx.db, person_id).await?;
    Ok(StudentResponse::from_parts(&model, &person))
}

/// Resuelve la persona, valida la unicidad e inserta el estudiante dentro de
/// una transacción abierta. Compartido por el alta suelta y `POST /students/full`.
///
/// # Errors
///
/// `400` si los datos no son válidos; `404` si `person_id` no existe;
/// `409 person_already_student` / `409 student_code_taken`.
pub(crate) async fn create_in_txn(
    txn: &DatabaseTransaction,
    req: &CreateStudentRequest,
    now: DateTimeWithTimeZone,
) -> Result<(students::Model, Uuid)> {
    let person_id = resolve_or_create_person(txn, req.person_id, req.person.as_ref(), now).await?;
    let person = people::Model::find_active_by_id(txn, person_id).await?;
    validate_student_birth_date(person.birth_date).map_err(errors::validation_error)?;

    if students::Model::exists_for_person(txn, person_id).await? {
        return Err(errors::business_conflict(
            "person_already_student",
            "This person is already registered as a student",
        ));
    }

    let model = match trimmed_opt(&req.student_code) {
        Some(code) => insert_student(txn, person_id, Some(code.clone()), req.admission_date, now)
            .await
            .map_err(|err| map_code_collision(err, &code))?,
        None => insert_with_generated_code(txn, person_id, req.admission_date, now).await?,
    };
    Ok((model, person_id))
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
pub(crate) async fn insert_with_generated_code(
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

/// Lista estudiantes activos con búsqueda en servidor, filtros de matrícula y
/// lookups batch del curso vigente y del representante primario (sin N+1).
///
/// `visible_course_ids`, cuando se aporta, recorta el listado a los estudiantes
/// con matrícula activa en esos cursos (alcance del docente). `Some(&[])`
/// produce una página vacía.
///
/// # Errors
///
/// `400` si `enrollment_status` no es `enrolled` ni `unenrolled`.
pub async fn list(
    ctx: &AppContext,
    query: &ListStudentsQuery,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<Page<StudentResponse>> {
    let enrolled = match query.enrollment_status.as_deref() {
        None => None,
        Some("enrolled") => Some(true),
        Some("unenrolled") => Some(false),
        Some(other) => {
            return Err(errors::validation_error(format!(
                "invalid enrollment_status '{other}' (expected enrolled or unenrolled)"
            )));
        }
    };

    let resolved_year_id = if query.school_year_id.is_some() {
        query.school_year_id
    } else {
        school_years::Model::find_active_excluding(&ctx.db, None)
            .await?
            .map(|year| year.id)
    };

    let mut allowed: Option<HashSet<Uuid>> = None;
    if query.school_year_id.is_some() || query.course_id.is_some() {
        let status_condition = match query.school_year_id {
            Some(year_id) => enrollment_status_condition_for_year(&ctx.db, Some(year_id)).await?,
            None => match query.course_id {
                Some(course_id) => {
                    enrollment_status_condition_for_courses(&ctx.db, &[course_id]).await?
                }
                None => enrollment_status_condition_for_year(&ctx.db, None).await?,
            },
        };
        let mut select = enrollments::Entity::find()
            .select_only()
            .column(enrollments::Column::StudentId)
            .filter(enrollments::Column::DeletedAt.is_null())
            .filter(status_condition);
        if let Some(year_id) = query.school_year_id {
            select = select.filter(enrollments::Column::SchoolYearId.eq(year_id));
        }
        if let Some(course_id) = query.course_id {
            select = select.filter(enrollments::Column::CourseId.eq(course_id));
        }
        let ids: Vec<Uuid> = select.into_tuple().all(&ctx.db).await?;
        allowed = Some(ids.into_iter().collect());
    }

    if let Some(want_enrolled) = enrolled {
        let enrolled_ids: HashSet<Uuid> = match resolved_year_id {
            Some(year_id) => enrollments::Entity::find()
                .select_only()
                .column(enrollments::Column::StudentId)
                .filter(enrollments::Column::DeletedAt.is_null())
                .filter(enrollment_status_condition_for_year(&ctx.db, Some(year_id)).await?)
                .filter(enrollments::Column::SchoolYearId.eq(year_id))
                .into_tuple()
                .all(&ctx.db)
                .await?
                .into_iter()
                .collect(),
            None => HashSet::new(),
        };
        let matching = if want_enrolled {
            enrolled_ids
        } else {
            let all: Vec<Uuid> = students::Entity::find()
                .select_only()
                .column(students::Column::Id)
                .filter(students::Column::DeletedAt.is_null())
                .into_tuple()
                .all(&ctx.db)
                .await?;
            all.into_iter()
                .filter(|id| !enrolled_ids.contains(id))
                .collect()
        };
        allowed = Some(match allowed {
            Some(previous) => previous.intersection(&matching).copied().collect(),
            None => matching,
        });
    }

    // Recorte del docente: mismos cursos que usa `/enrollments` para "Mi Curso".
    if let Some(visible_course_ids) = visible_course_ids {
        let scoped: HashSet<Uuid> = if visible_course_ids.is_empty() {
            HashSet::new()
        } else {
            enrollments::Entity::find()
                .select_only()
                .column(enrollments::Column::StudentId)
                .filter(enrollments::Column::DeletedAt.is_null())
                .filter(enrollment_status_condition_for_courses(&ctx.db, visible_course_ids).await?)
                .filter(enrollments::Column::CourseId.is_in(visible_course_ids.to_vec()))
                .into_tuple()
                .all(&ctx.db)
                .await?
                .into_iter()
                .collect()
        };
        allowed = Some(match allowed {
            Some(previous) => previous.intersection(&scoped).copied().collect(),
            None => scoped,
        });
    }

    let allowed_ids: Option<Vec<Uuid>> = allowed.map(|set| set.into_iter().collect());
    let normalized_document = query.q.as_deref().and_then(|term| {
        let normalized = people::normalize_document(DocumentType::V, term.trim());
        (normalized.len() >= 5).then_some(normalized)
    });
    let page = students::Model::paginate_directory(
        &ctx.db,
        &query.pagination,
        query.q.as_deref(),
        normalized_document.as_deref(),
        allowed_ids.as_deref(),
    )
    .await?;

    let student_ids: Vec<Uuid> = page.page.iter().map(|(student, _)| student.id).collect();
    let course_refs = current_courses(&ctx.db, &student_ids, resolved_year_id).await?;
    let guardian_refs = primary_guardians(&ctx.db, &student_ids).await?;

    Ok(Page::map(page, |(student, person)| {
        let person = person.expect("student.person_id is NOT NULL and FK-enforced");
        let mut response = StudentResponse::from_parts(&student, &person);
        response.current_course = course_refs.get(&student.id).cloned();
        response.primary_guardian = guardian_refs.get(&student.id).cloned();
        response
    }))
}

/// Cursos vigentes de los estudiantes en el año resuelto, en lote.
async fn current_courses(
    db: &sea_orm::DatabaseConnection,
    student_ids: &[Uuid],
    school_year_id: Option<Uuid>,
) -> Result<HashMap<Uuid, CourseRef>> {
    let Some(school_year_id) = school_year_id else {
        return Ok(HashMap::new());
    };
    if student_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(Uuid, Uuid)> = enrollments::Entity::find()
        .select_only()
        .column(enrollments::Column::StudentId)
        .column(enrollments::Column::CourseId)
        .filter(enrollments::Column::StudentId.is_in(student_ids.to_vec()))
        .filter(enrollments::Column::SchoolYearId.eq(school_year_id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .filter(enrollment_status_condition_for_year(db, Some(school_year_id)).await?)
        .into_tuple()
        .all(db)
        .await?;
    let course_ids: Vec<Uuid> = rows.iter().map(|(_, course_id)| *course_id).collect();
    if course_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let courses = courses::Entity::find()
        .filter(courses::Column::Id.is_in(course_ids))
        .all(db)
        .await?;
    let level_ids: Vec<Uuid> = courses
        .iter()
        .map(|course| course.academic_level_id)
        .collect();
    let levels = academic_levels::Entity::find()
        .filter(academic_levels::Column::Id.is_in(level_ids))
        .all(db)
        .await?;
    let level_names: HashMap<Uuid, String> = levels
        .into_iter()
        .map(|level| (level.id, level.name))
        .collect();
    let course_map: HashMap<Uuid, courses::Model> = courses
        .into_iter()
        .map(|course| (course.id, course))
        .collect();
    Ok(rows
        .into_iter()
        .filter_map(|(student_id, course_id)| {
            let course = course_map.get(&course_id)?;
            Some((
                student_id,
                CourseRef {
                    id: course_id,
                    level_name: level_names.get(&course.academic_level_id)?.clone(),
                    section: course.section.clone(),
                },
            ))
        })
        .collect())
}

/// Representantes primarios de los estudiantes, en lote.
async fn primary_guardians(
    db: &sea_orm::DatabaseConnection,
    student_ids: &[Uuid],
) -> Result<HashMap<Uuid, GuardianRef>> {
    let links = student_guardians::Model::list_primary_for_students(db, student_ids).await?;
    if links.is_empty() {
        return Ok(HashMap::new());
    }
    let guardian_ids: Vec<Uuid> = links.iter().map(|link| link.guardian_id).collect();
    let guardians = guardians::Entity::find()
        .filter(guardians::Column::Id.is_in(guardian_ids))
        .all(db)
        .await?;
    let guardian_map: HashMap<Uuid, guardians::Model> = guardians
        .into_iter()
        .map(|guardian| (guardian.id, guardian))
        .collect();
    let person_ids: Vec<Uuid> = guardian_map
        .values()
        .map(|guardian| guardian.person_id)
        .collect();
    let people = people::Entity::find()
        .filter(people::Column::Id.is_in(person_ids))
        .all(db)
        .await?;
    let person_map: HashMap<Uuid, people::Model> = people
        .into_iter()
        .map(|person| (person.id, person))
        .collect();
    Ok(links
        .into_iter()
        .filter_map(|link| {
            let guardian = guardian_map.get(&link.guardian_id)?;
            let person = person_map.get(&guardian.person_id)?;
            Some((
                link.student_id,
                GuardianRef {
                    id: guardian.id,
                    first_names: person.first_names.clone(),
                    last_names: person.last_names.clone(),
                    relationship: relationship_to_str(link.relationship).to_string(),
                    document_number: person.document_number.clone(),
                },
            ))
        })
        .collect())
}

/// Devuelve un estudiante activo por id.
///
/// Con `visible_course_ids` (docente) el estudiante fuera del alcance se
/// devuelve como `404 not_found` para no revelar su existencia.
///
/// # Errors
///
/// `404` si no existe, está borrado o queda fuera del alcance del docente.
pub async fn get(
    ctx: &AppContext,
    id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<StudentResponse> {
    let (student, person) = students::Model::find_active_with_person(&ctx.db, id).await?;
    ensure_visible(ctx, id, visible_course_ids).await?;
    Ok(StudentResponse::from_parts(&student, &person))
}

/// Comprueba que el estudiante tenga matrícula activa en uno de los cursos
/// visibles. `None` significa rol global (sin recorte).
///
/// # Errors
///
/// `404` cuando no hay coincidencia, para no revelar existencia.
pub(crate) async fn ensure_visible(
    ctx: &AppContext,
    student_id: Uuid,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<()> {
    let Some(course_ids) = visible_course_ids else {
        return Ok(());
    };
    let in_scope = if course_ids.is_empty() {
        false
    } else {
        enrollments::Entity::find()
            .filter(enrollments::Column::StudentId.eq(student_id))
            .filter(enrollments::Column::DeletedAt.is_null())
            .filter(enrollment_status_condition_for_courses(&ctx.db, course_ids).await?)
            .filter(enrollments::Column::CourseId.is_in(course_ids.to_vec()))
            .one(&ctx.db)
            .await?
            .is_some()
    };
    if in_scope {
        Ok(())
    } else {
        Err(errors::not_found_error("Student not found"))
    }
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
