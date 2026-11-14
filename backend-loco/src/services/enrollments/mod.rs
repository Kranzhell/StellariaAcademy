//! Servicios de matrículas.
//!
//! Cada submódulo cubre un caso de uso (`subjects`, `courses`,
//! `course_subjects`, `teacher_assignments`, `enrollments`) y recibe
//! `AppContext`; no conocen extractores HTTP ni `StatusCode`. Aquí viven los
//! helpers compartidos: año abierto, empleado docente válido, auto-asignación
//! del Docente de Aula y traducción de violaciones de índices únicos.

pub mod course_subjects;
pub mod courses;
#[allow(clippy::module_inception)]
pub mod enrollments;
pub mod subjects;
pub mod teacher_assignments;

use std::collections::HashSet;

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, DbErr, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AcademicStage, EmployeeType, SchoolYearStatus, TeacherAssignmentRole,
            TeacherAssignmentStatus,
        },
        academic_levels, course_subjects as course_subjects_model, courses as courses_model,
        employees, school_years, teacher_assignments as teacher_assignments_model,
    },
    services::directory::unique_violation_constraint,
    views::academic_calendar::regime_to_str,
};

/// Rol y carga con los que se crea una asignación automática de Docente de Aula.
const DEFAULT_HOMEROOM_WORKLOAD_CENTS: i64 = 10_000;

/// Abre una transacción de escritura del dominio.
///
/// # Errors
///
/// Cuando el pool no puede entregar una conexión.
pub(crate) async fn begin_txn(ctx: &AppContext) -> Result<sea_orm::DatabaseTransaction> {
    Ok(ctx.db.begin().await?)
}

/// Carga un año escolar y exige que no esté cerrado.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed` si está cerrado.
pub(crate) async fn ensure_year_open(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<school_years::Model> {
    let year = school_years::Entity::find_by_id(school_year_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("School year was not found"))?;
    if year.status == SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "school_year_closed",
            "The school year is closed; writes are not allowed",
        ));
    }
    Ok(year)
}

/// Carga un empleado y exige que esté activo y sea apto para docencia.
///
/// Son aptos `teacher`, `coordinator` y `director`; `administrative` no puede
/// figurar como Docente de Aula ni en `teacher_assignments`.
///
/// # Errors
///
/// `404` si no existe; `409 employee_not_active` si está borrado;
/// `409 employee_not_eligible_for_teaching` si su tipo no es docente.
pub(crate) async fn ensure_teaching_employee(
    db: &impl ConnectionTrait,
    employee_id: Uuid,
) -> Result<employees::Model> {
    let employee = employees::Entity::find_by_id(employee_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Employee was not found"))?;
    if employee.deleted_at.is_some() {
        return Err(errors::business_conflict(
            "employee_not_active",
            "Employee is not active",
        ));
    }
    if !matches!(
        employee.employee_type,
        EmployeeType::Teacher | EmployeeType::Coordinator | EmployeeType::Director
    ) {
        return Err(errors::business_conflict(
            "employee_not_eligible_for_teaching",
            "Only teachers, coordinators and directors can be assigned to teaching",
        ));
    }
    Ok(employee)
}

/// Carga un curso activo junto con su nivel académico.
///
/// # Errors
///
/// `404` si el curso no existe, está borrado o su nivel no está disponible.
pub(crate) async fn load_course_with_level(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<(courses_model::Model, academic_levels::Model)> {
    courses_model::Model::find_active_with_level(db, course_id)
        .await
        .map_err(Into::into)
}

/// Carga un curso aunque esté borrado lógicamente (para validar el año de una
/// matrícula histórica sin reabrir el curso).
///
/// # Errors
///
/// `404` si no existe.
pub(crate) async fn load_course_any(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<courses_model::Model> {
    courses_model::Entity::find_by_id(course_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Course was not found"))
}

/// Indica si la etapa usa el modelo de Docente de Aula + Especialistas
/// (Preescolar y Primaria).
#[must_use]
pub(crate) fn stage_uses_homeroom(stage: AcademicStage) -> bool {
    matches!(stage, AcademicStage::Preschool | AcademicStage::Primary)
}

/// Régimen de calificación derivado del nivel del curso.
#[must_use]
pub(crate) fn level_regime(level: &academic_levels::Model) -> &'static str {
    regime_to_str(level.grading_regime)
}

/// Inserta una asignación `primary` activa con vigencia desde hoy.
///
/// # Errors
///
/// `409 teacher_assignment_multiple_primary` si la materia ya tiene titular.
pub(crate) async fn insert_primary_assignment(
    db: &impl ConnectionTrait,
    course_subject_id: Uuid,
    employee_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    insert_assignment(
        db,
        NewAssignment {
            course_subject_id,
            employee_id,
            role: TeacherAssignmentRole::Primary,
            status: TeacherAssignmentStatus::Active,
            valid_from: Some(today),
            valid_until: None,
            workload_percentage: sea_orm::prelude::Decimal::new(DEFAULT_HOMEROOM_WORKLOAD_CENTS, 2),
            now,
        },
    )
    .await?;
    Ok(())
}

/// Datos de una asignación docente nueva.
pub(crate) struct NewAssignment {
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: TeacherAssignmentRole,
    pub status: TeacherAssignmentStatus,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: sea_orm::prelude::Decimal,
    pub now: DateTimeWithTimeZone,
}

/// Inserta una asignación docente con los valores dados.
///
/// # Errors
///
/// `409 teacher_assignment_multiple_primary` /
/// `409 teacher_assignment_duplicate` ante violación de los índices únicos.
pub(crate) async fn insert_assignment(
    db: &impl ConnectionTrait,
    new: NewAssignment,
) -> Result<teacher_assignments_model::Model> {
    teacher_assignments_model::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_subject_id: ActiveValue::Set(new.course_subject_id),
        employee_id: ActiveValue::Set(new.employee_id),
        role: ActiveValue::Set(new.role),
        status: ActiveValue::Set(new.status),
        valid_from: ActiveValue::Set(new.valid_from),
        valid_until: ActiveValue::Set(new.valid_until),
        workload_percentage: ActiveValue::Set(new.workload_percentage),
        created_at: ActiveValue::Set(new.now),
        updated_at: ActiveValue::Set(new.now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(db)
    .await
    .map_err(map_teacher_assignment_unique)
}

/// Asigna al Docente de Aula como `primary` activo en cada materia regular
/// activa del curso que aún no tenga un titular primario activo.
///
/// Las materias de especialidad (`subjects.is_specialty = true`) nunca se
/// auto-asignan.
///
/// # Errors
///
/// Cuando falla alguna consulta o inserción.
pub(crate) async fn ensure_homeroom_assignments(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    employee_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let assigned: HashSet<Uuid> =
        teacher_assignments_model::Model::list_active_primary_ids_in_course(db, course_id)
            .await?
            .into_iter()
            .collect();
    let course_subjects =
        course_subjects_model::Model::list_active_regular_for_course(db, course_id).await?;
    for course_subject in course_subjects {
        if assigned.contains(&course_subject.id) {
            continue;
        }
        insert_primary_assignment(db, course_subject.id, employee_id, today, now).await?;
    }
    Ok(())
}

/// Traduce las violaciones de los índices únicos de `teacher_assignments`.
#[must_use]
pub(crate) fn map_teacher_assignment_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_teacher_assignments_one_primary_active") => errors::business_conflict(
            "teacher_assignment_multiple_primary",
            "This course subject already has an active primary teacher",
        ),
        Some("ux_teacher_assignments_no_duplicate_active") => errors::business_conflict(
            "teacher_assignment_duplicate",
            "This employee already has an active assignment with this role",
        ),
        _ => err.into(),
    }
}
