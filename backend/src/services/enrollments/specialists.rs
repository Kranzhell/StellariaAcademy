//! Modelo SAGAC: especialista del año y exclusividad docente.
//!
//! El "especialista del año" no tiene tabla propia: es la vista de las
//! asignaciones `primary` activas de un empleado sobre las materias de
//! especialidad de todos los cursos del año escolar. Sobre esa vista se aplican
//! las reglas de exclusividad:
//!
//! - **Regla A** — un docente no puede ser Docente Guía de más de un curso
//!   activo del año, ni serlo si ya imparte una especialidad en ese año.
//! - **Regla B** — un especialista imparte una sola materia de especialidad en
//!   el año y no puede ser Docente Guía de ningún curso del año.
//! - **Regla C** — una materia de especialidad tiene un único especialista
//!   titular (`primary` activo) por año.
//!
//! La validación es transaccional: el llamador bloquea el año con
//! `lock_school_year` antes de leer o escribir, de modo que dos escrituras
//! concurrentes no puedan saltarse las reglas (no hay índice único posible sin
//! migración).

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use loco_rs::model::query::PaginationQuery;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AcademicStage, EmployeeType, TeacherAssignmentRole, TeacherAssignmentStatus,
        },
        academic_levels, course_subjects, courses, employees, people, subjects,
        teacher_assignments,
    },
    services::{
        audit::{self, AuditActor, AuditEvent, action},
        enrollments::{
            NewAssignment, PersonLookup, begin_txn, ensure_course_subject,
            ensure_teaching_employee, ensure_year_open, insert_assignment,
            insert_primary_assignment, lock_school_year,
        },
    },
    views::{
        common::Page,
        enrollments::{
            AvailableTeachersQuery, CreateSpecialistAssignmentRequest,
            DeleteSpecialistAssignmentQuery, EmployeeSummary, ListSpecialistAssignmentsQuery,
            SpecialistAssignmentResponse, SubjectSummary,
        },
    },
};

/// Materia de curso de un año con su materia, su curso y la etapa del nivel.
pub(crate) struct YearCourseSubject {
    pub course_subject: course_subjects::Model,
    pub subject: subjects::Model,
    pub course: courses::Model,
    pub stage: AcademicStage,
}

/// Carga los cursos activos de un año con la etapa de su nivel.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_courses_with_stage(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<Vec<(courses::Model, AcademicStage)>> {
    let courses = courses::Model::list_active_for_year(db, school_year_id).await?;
    let stages = level_stages(db, courses.iter().map(|course| course.academic_level_id)).await?;
    Ok(courses
        .into_iter()
        .filter_map(|course| {
            let stage = stages.get(&course.academic_level_id)?;
            Some((course, *stage))
        })
        .collect())
}

/// Carga las materias activas de todos los cursos activos de un año.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_course_subjects(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<Vec<YearCourseSubject>> {
    let rows = course_subjects::Model::list_active_for_school_year(db, school_year_id).await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let subject_ids: Vec<Uuid> = rows
        .iter()
        .map(|(course_subject, _)| course_subject.subject_id)
        .collect();
    let subjects = subjects::Entity::find()
        .filter(subjects::Column::Id.is_in(subject_ids))
        .all(db)
        .await?;
    let subject_map: HashMap<Uuid, subjects::Model> = subjects
        .into_iter()
        .map(|subject| (subject.id, subject))
        .collect();
    let stages = level_stages(
        db,
        rows.iter()
            .filter_map(|(_, course)| course.as_ref().map(|course| course.academic_level_id)),
    )
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(course_subject, course)| {
            let subject = subject_map.get(&course_subject.subject_id)?.clone();
            let course = course?;
            let stage = stages.get(&course.academic_level_id)?;
            Some(YearCourseSubject {
                course_subject,
                subject,
                course,
                stage: *stage,
            })
        })
        .collect())
}

/// Devuelve el especialista activo del año para una materia, si existe.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_specialist_for_subject(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    subject_id: Uuid,
) -> Result<Option<Uuid>> {
    let course_subject_ids: Vec<Uuid> = year_course_subjects(db, school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.id == subject_id)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments =
        teacher_assignments::Model::list_active_primary_in_courses(db, &course_subject_ids, None)
            .await?;
    Ok(assignments.first().map(|assignment| assignment.employee_id))
}

/// Todos los docentes con asignación `primary` activa de una materia en el año.
///
/// A diferencia de [`year_specialist_for_subject`], no colapsa a un solo
/// titular: tras una clonación parcial pueden convivir varias asignaciones y la
/// decisión de idempotencia debe comprobar si el candidato ya está entre ellas.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub(crate) async fn year_specialist_ids_for_subject(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    subject_id: Uuid,
) -> Result<HashSet<Uuid>> {
    let course_subject_ids: Vec<Uuid> = year_course_subjects(db, school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.id == subject_id)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments =
        teacher_assignments::Model::list_active_primary_in_courses(db, &course_subject_ids, None)
            .await?;
    Ok(assignments
        .into_iter()
        .map(|assignment| assignment.employee_id)
        .collect())
}

/// Rol del equipo de aula que ocupa un docente en un curso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CourseRole {
    Homeroom,
    Assistant,
    Substitute,
}

/// Exclusividad del equipo de aula: un docente activo no puede ocupar dos
/// cargos (guía, auxiliar, suplente o especialista) en el mismo año escolar.
///
/// `ignore` permite reenviar el mismo slot de un curso sin conflicto consigo
/// mismo (p. ej. guardar de nuevo el auxiliar actual).
///
/// # Errors
///
/// `409 teacher_already_assigned_in_year` si ya tiene una dedicación exclusiva.
pub(crate) async fn ensure_course_role_available(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    ignore: Option<(Uuid, CourseRole)>,
) -> Result<()> {
    if course_role_conflict(db, school_year_id, employee_id, ignore).await? {
        return Err(errors::teacher_already_assigned_in_year());
    }
    if employee_has_active_specialty(db, school_year_id, employee_id, None).await? {
        return Err(errors::teacher_already_assigned_in_year());
    }
    Ok(())
}

/// Regla B: el especialista no puede ocupar un cargo del equipo de aula ni ser
/// especialista de otra materia de especialidad en el año.
///
/// # Errors
///
/// `409 teacher_already_assigned_in_year` si ya tiene una dedicación exclusiva.
pub(crate) async fn ensure_specialist_available(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    subject_id: Uuid,
) -> Result<()> {
    if course_role_conflict(db, school_year_id, employee_id, None).await? {
        return Err(errors::teacher_already_assigned_in_year());
    }
    if employee_has_active_specialty(db, school_year_id, employee_id, Some(subject_id)).await? {
        return Err(errors::teacher_already_assigned_in_year());
    }
    Ok(())
}

/// Indica si el docente ocupa alguno de los tres cargos del equipo de aula en
/// un curso activo del año, ignorando opcionalmente el slot que se reenvía.
async fn course_role_conflict(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    ignore: Option<(Uuid, CourseRole)>,
) -> Result<bool> {
    for course in courses::Model::list_active_for_year(db, school_year_id).await? {
        let holds = |teacher_id: Option<Uuid>, role: CourseRole| {
            teacher_id == Some(employee_id) && ignore != Some((course.id, role))
        };
        if holds(course.homeroom_teacher_id, CourseRole::Homeroom)
            || holds(course.assistant_teacher_id, CourseRole::Assistant)
            || holds(course.substitute_teacher_id, CourseRole::Substitute)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Regla C: una materia de especialidad admite un único especialista por año.
///
/// `employee_id` permite reasignar la misma materia al mismo docente de forma
/// idempotente.
///
/// # Errors
///
/// `409 specialty_already_assigned_in_year` si otro docente ya la imparte.
pub(crate) async fn ensure_specialty_subject_free(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    subject_id: Uuid,
    employee_id: Uuid,
) -> Result<()> {
    if let Some(existing) = year_specialist_for_subject(db, school_year_id, subject_id).await?
        && existing != employee_id
    {
        return Err(errors::specialty_already_assigned_in_year());
    }
    Ok(())
}

/// Auto-asigna el especialista vigente del año a una materia de curso.
///
/// No hace nada para materias regulares ni cuando la materia ya tiene titular.
///
/// # Errors
///
/// Cuando falla alguna consulta o la inserción.
pub(crate) async fn ensure_year_specialist_assignment(
    db: &impl ConnectionTrait,
    course_subject_id: Uuid,
    subject: &subjects::Model,
    school_year_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    if !subject.is_specialty {
        return Ok(());
    }
    if teacher_assignments::Model::has_active_primary(db, course_subject_id).await? {
        return Ok(());
    }
    if let Some(employee_id) = year_specialist_for_subject(db, school_year_id, subject.id).await? {
        insert_primary_assignment(db, course_subject_id, employee_id, today, now).await?;
    }
    Ok(())
}

/// Auto-asigna los especialistas vigentes del año a las materias de
/// especialidad de un curso (usado al crear un curso nuevo).
///
/// # Errors
///
/// Cuando falla alguna consulta o la inserción.
pub(crate) async fn ensure_year_specialists_for_course(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    school_year_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    for (course_subject, subject) in
        course_subjects::Model::list_active_for_course(db, course_id).await?
    {
        ensure_year_specialist_assignment(
            db,
            course_subject.id,
            &subject,
            school_year_id,
            today,
            now,
        )
        .await?;
    }
    Ok(())
}

/// Indica si el empleado imparte alguna materia de especialidad en el año.
///
/// `excluded_subject_id` permite ignorar la materia que se está reasignando.
async fn employee_has_active_specialty(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    employee_id: Uuid,
    excluded_subject_id: Option<Uuid>,
) -> Result<bool> {
    let course_subject_ids: Vec<Uuid> = year_course_subjects(db, school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.is_specialty && Some(row.subject.id) != excluded_subject_id)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments =
        teacher_assignments::Model::list_active_primary_for_employee_in_course_subjects(
            db,
            employee_id,
            &course_subject_ids,
        )
        .await?;
    Ok(!assignments.is_empty())
}

/// Precarga la etapa de un conjunto de niveles académicos.
async fn level_stages(
    db: &impl ConnectionTrait,
    level_ids: impl Iterator<Item = Uuid>,
) -> Result<HashMap<Uuid, AcademicStage>> {
    let level_ids: Vec<Uuid> = level_ids
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    if level_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let levels = academic_levels::Entity::find()
        .filter(academic_levels::Column::Id.is_in(level_ids))
        .all(db)
        .await?;
    Ok(levels
        .into_iter()
        .map(|level| (level.id, level.stage))
        .collect())
}

// =============================================================================
// Asignación de especialistas por año escolar
// =============================================================================

/// Asigna un especialista a una materia de especialidad en todo el año.
///
/// Valida las reglas B y C, garantiza la materia en el pensum de todos los
/// cursos del año que matcheen su etapa y crea las asignaciones `primary`
/// activas en una sola transacción. Si el docente ya era el especialista, la
/// operación es idempotente (solo completa secciones faltantes).
///
/// # Errors
///
/// `404` si el año, la materia o el empleado no existen; `409 school_year_closed`;
/// `409 subject_not_specialty`; `409 employee_not_active` /
/// `409 employee_not_eligible_for_teaching`;
/// `409 teacher_already_assigned_in_year` / `409 specialty_already_assigned_in_year`.
pub async fn create_specialist_assignment(
    ctx: &AppContext,
    req: &CreateSpecialistAssignmentRequest,
    actor: &AuditActor,
) -> Result<SpecialistAssignmentResponse> {
    let subject = subjects::Model::find_active_by_id(&ctx.db, req.subject_id).await?;
    if !subject.is_specialty {
        return Err(errors::subject_not_specialty());
    }
    let employee = ensure_teaching_employee(&ctx.db, req.employee_id).await?;
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();

    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, req.school_year_id).await?;
    lock_school_year(&txn, req.school_year_id).await?;
    ensure_specialist_available(&txn, req.school_year_id, employee.id, subject.id).await?;
    ensure_specialty_subject_free(&txn, req.school_year_id, subject.id, employee.id).await?;

    let applied = apply_year_specialist(
        &txn,
        req.school_year_id,
        &subject,
        employee.id,
        today,
        now,
        Some(actor),
    )
    .await?;
    txn.commit().await?;

    let person = people::Entity::find_by_id(employee.person_id)
        .one(&ctx.db)
        .await?;
    Ok(SpecialistAssignmentResponse {
        subject: SubjectSummary::from(&subject),
        employee: EmployeeSummary::from_parts(&employee, person.as_ref()),
        course_subjects: applied.course_subjects,
    })
}

/// Resultado de propagar un especialista a los cursos de un año.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SpecialistApplySummary {
    /// Materias de curso vinculadas al especialista (pueden ya existir).
    pub course_subjects: usize,
    /// Asignaciones `primary` creadas en esta operación.
    pub assignments: usize,
}

/// Propaga un especialista a todos los cursos del año cuya etapa acepte la
/// materia, dentro de la transacción del llamador.
///
/// No valida las reglas B/C: el llamador ya las resolvió (bloqueando el año) y
/// decide si omite conflictos o los reporta. Es la primitiva compartida por
/// `create_specialist_assignment` y por la clonación de estructura (ADR-0026).
///
/// # Errors
///
/// Cuando falla alguna consulta o inserción.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply_year_specialist(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    subject: &subjects::Model,
    employee_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
    actor: Option<&AuditActor>,
) -> Result<SpecialistApplySummary> {
    let stage_flags = subject.stage_flags();
    let mut summary = SpecialistApplySummary::default();
    for (course, stage) in year_courses_with_stage(db, school_year_id).await? {
        if !stage_flags.applies_to(stage) {
            continue;
        }
        let course_subject =
            ensure_course_subject(db, course.id, subject.id, subject.report_card_order, now)
                .await?;
        summary.course_subjects += 1;
        if teacher_assignments::Model::has_active_primary(db, course_subject.id).await? {
            continue;
        }
        let assignment = insert_assignment(
            db,
            NewAssignment {
                course_subject_id: course_subject.id,
                employee_id,
                role: TeacherAssignmentRole::Primary,
                status: TeacherAssignmentStatus::Active,
                valid_from: Some(today),
                valid_until: None,
                workload_percentage: sea_orm::prelude::Decimal::new(10_000, 2),
                now,
            },
        )
        .await?;
        summary.assignments += 1;
        if let Some(actor) = actor {
            audit::record(
                db,
                actor,
                &AuditEvent::new(
                    "teacher_assignments",
                    assignment.id,
                    action::TEACHER_ASSIGNMENT_CREATED,
                )
                .after(assignment_snapshot(&assignment)),
            )
            .await?;
        }
    }
    Ok(summary)
}

/// Lista los especialistas del año agrupados por `(materia, docente)`.
///
/// # Errors
///
/// `400 validation_error` si falta `school_year_id`.
pub async fn list_specialist_assignments(
    ctx: &AppContext,
    query: &ListSpecialistAssignmentsQuery,
) -> Result<Page<SpecialistAssignmentResponse>> {
    let school_year_id = query
        .school_year_id
        .ok_or_else(|| errors::validation_error("school_year_id is required"))?;
    let rows = year_course_subjects(&ctx.db, school_year_id).await?;
    let specialty_ids: Vec<Uuid> = rows
        .iter()
        .filter(|row| row.subject.is_specialty)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments = teacher_assignments::Model::list_active_primary_in_courses(
        &ctx.db,
        &specialty_ids,
        query.q.as_deref(),
    )
    .await?;
    let course_subject_map: HashMap<Uuid, &YearCourseSubject> = rows
        .iter()
        .map(|row| (row.course_subject.id, row))
        .collect();
    let subject_map: HashMap<Uuid, subjects::Model> = rows
        .iter()
        .map(|row| (row.subject.id, row.subject.clone()))
        .collect();

    // Agrupa por (materia, docente) contando cursos distintos.
    let mut groups: HashMap<(Uuid, Uuid), HashSet<Uuid>> = HashMap::new();
    for assignment in &assignments {
        let Some(row) = course_subject_map.get(&assignment.course_subject_id) else {
            continue;
        };
        groups
            .entry((row.subject.id, assignment.employee_id))
            .or_default()
            .insert(row.course.id);
    }

    let employee_ids: Vec<Uuid> = groups.keys().map(|(_, employee_id)| *employee_id).collect();
    let employees = employees::Entity::find()
        .filter(employees::Column::Id.is_in(employee_ids))
        .all(&ctx.db)
        .await?;
    let person_lookup =
        PersonLookup::load(&ctx.db, employees.iter().map(|employee| employee.person_id)).await?;
    let employee_map: HashMap<Uuid, employees::Model> = employees
        .into_iter()
        .map(|employee| (employee.id, employee))
        .collect();

    let mut items: Vec<SpecialistAssignmentResponse> = groups
        .into_iter()
        .filter_map(|((subject_id, employee_id), course_ids)| {
            let subject = subject_map.get(&subject_id)?;
            let employee = employee_map.get(&employee_id)?;
            Some(SpecialistAssignmentResponse {
                subject: SubjectSummary::from(subject),
                employee: EmployeeSummary::from_parts(
                    employee,
                    person_lookup.get(employee.person_id),
                ),
                course_subjects: course_ids.len(),
            })
        })
        .collect();
    items.sort_by(|left, right| {
        left.subject
            .name
            .cmp(&right.subject.name)
            .then(left.employee.last_names.cmp(&right.employee.last_names))
    });
    Ok(paginate_items(items, &query.pagination))
}

/// Quita la asignación de un especialista en todo el año.
///
/// Inactiva (`valid_until = hoy`) sus asignaciones `primary` activas sobre la
/// materia; las materias de curso permanecen en el pensum.
///
/// # Errors
///
/// `404` si el año no existe; `409 school_year_closed`.
pub async fn delete_specialist_assignment(
    ctx: &AppContext,
    query: &DeleteSpecialistAssignmentQuery,
    actor: &AuditActor,
) -> Result<()> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, query.school_year_id).await?;
    lock_school_year(&txn, query.school_year_id).await?;
    let course_subject_ids: Vec<Uuid> = year_course_subjects(&txn, query.school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.id == query.subject_id)
        .map(|row| row.course_subject.id)
        .collect();
    let assignments =
        teacher_assignments::Model::list_active_primary_for_employee_in_course_subjects(
            &txn,
            query.employee_id,
            &course_subject_ids,
        )
        .await?;
    for assignment in assignments {
        let before = assignment_snapshot(&assignment);
        let mut active: teacher_assignments::ActiveModel = assignment.into();
        active.status = ActiveValue::Set(TeacherAssignmentStatus::Inactive);
        active.valid_until = ActiveValue::Set(Some(today));
        active.updated_at = ActiveValue::Set(now);
        let updated = active.update(&txn).await?;
        audit::record(
            &txn,
            actor,
            &AuditEvent::new(
                "teacher_assignments",
                updated.id,
                action::TEACHER_ASSIGNMENT_DELETED,
            )
            .before(before)
            .after(assignment_snapshot(&updated)),
        )
        .await?;
    }
    txn.commit().await?;
    Ok(())
}

/// Docentes activos que pueden recibir una dedicación exclusiva en el año.
///
/// Excluye a quienes ya ocupan cualquier cargo del equipo de aula (guía,
/// auxiliar o suplente) o imparten una especialidad. `exclude_course_id` solo
/// exime el **mismo slot** del curso en edición: al editar el guía sigue
/// apareciendo su guía actual, al editar el auxiliar su auxiliar actual, etc.
///
/// # Errors
///
/// `400 validation_error` si `for` no es un valor oficial.
pub async fn available_teachers(
    ctx: &AppContext,
    query: &AvailableTeachersQuery,
) -> Result<Vec<EmployeeSummary>> {
    let target = match query.for_role.as_deref() {
        None => None,
        Some(role) => Some(match role.trim() {
            "homeroom" => AvailabilityTarget::Homeroom,
            "assistant" => AvailabilityTarget::Assistant,
            "substitute" => AvailabilityTarget::Substitute,
            "specialist" => AvailabilityTarget::Specialist,
            other => {
                return Err(errors::validation_error(format!(
                    "invalid availability target '{other}'"
                )));
            }
        }),
    };

    let mut busy: HashSet<Uuid> = HashSet::new();
    for course in courses::Model::list_active_for_year(&ctx.db, query.school_year_id).await? {
        let editing = Some(course.id) == query.exclude_course_id;
        if !(editing && target == Some(AvailabilityTarget::Homeroom))
            && let Some(teacher_id) = course.homeroom_teacher_id
        {
            busy.insert(teacher_id);
        }
        if !(editing && target == Some(AvailabilityTarget::Assistant))
            && let Some(teacher_id) = course.assistant_teacher_id
        {
            busy.insert(teacher_id);
        }
        if !(editing && target == Some(AvailabilityTarget::Substitute))
            && let Some(teacher_id) = course.substitute_teacher_id
        {
            busy.insert(teacher_id);
        }
    }

    let specialty_ids: Vec<Uuid> = year_course_subjects(&ctx.db, query.school_year_id)
        .await?
        .into_iter()
        .filter(|row| row.subject.is_specialty)
        .map(|row| row.course_subject.id)
        .collect();
    busy.extend(
        teacher_assignments::Model::list_active_primary_in_courses(&ctx.db, &specialty_ids, None)
            .await?
            .into_iter()
            .map(|assignment| assignment.employee_id),
    );

    let available = employees::Entity::find()
        .filter(employees::Column::DeletedAt.is_null())
        .filter(employees::Column::EmployeeType.is_in(vec![
            EmployeeType::Teacher,
            EmployeeType::Coordinator,
            EmployeeType::Director,
        ]))
        .order_by_asc(employees::Column::EmployeeCode)
        .order_by_asc(employees::Column::Id)
        .all(&ctx.db)
        .await?
        .into_iter()
        .filter(|employee| !busy.contains(&employee.id))
        .collect::<Vec<_>>();
    let person_lookup =
        PersonLookup::load(&ctx.db, available.iter().map(|employee| employee.person_id)).await?;
    Ok(available
        .iter()
        .map(|employee| {
            EmployeeSummary::from_parts(employee, person_lookup.get(employee.person_id))
        })
        .collect())
}

/// Destino de disponibilidad solicitado por la UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AvailabilityTarget {
    Homeroom,
    Assistant,
    Substitute,
    Specialist,
}

/// Snapshot estable de una asignación para los `before_data`/`after_data`.
fn assignment_snapshot(model: &teacher_assignments::Model) -> serde_json::Value {
    serde_json::json!({
        "course_subject_id": model.course_subject_id,
        "employee_id": model.employee_id,
        "role": crate::views::enrollments::teacher_role_to_str(model.role),
        "status": crate::views::enrollments::teacher_status_to_str(model.status),
        "valid_from": model.valid_from,
        "valid_until": model.valid_until,
        "workload_percentage": model.workload_percentage,
    })
}

/// Pagina en memoria respetando la metadata de Loco.
fn paginate_items<T>(items: Vec<T>, query: &PaginationQuery) -> Page<T> {
    let page = query.page.max(1);
    let page_size = query.page_size.max(1);
    let total_items = items.len() as u64;
    let total_pages = total_items.div_ceil(page_size);
    let start = (page - 1).saturating_mul(page_size).min(total_items) as usize;
    let items = items
        .into_iter()
        .skip(start)
        .take(page_size as usize)
        .collect();
    Page {
        items,
        page,
        page_size,
        total_pages,
        total_items,
    }
}
