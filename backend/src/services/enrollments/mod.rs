//! Servicios de matrículas.
//!
//! Cada submódulo cubre un caso de uso (`subjects`, `courses`,
//! `course_subjects`, `teacher_assignments`, `enrollments`) y recibe
//! `AppContext`; no conocen extractores HTTP ni `StatusCode`. Aquí viven los
//! helpers compartidos: año abierto, empleado docente válido, auto-asignación
//! del Docente de Aula y traducción de violaciones de índices únicos.

pub mod clone;
pub mod course_subjects;
pub mod courses;
#[allow(clippy::module_inception)]
pub mod enrollments;
pub mod pensum;
pub mod progression;
pub mod promotion;
pub mod section_change;
pub mod sections;
pub mod specialists;
pub mod status;
pub mod subjects;
pub mod teacher_assignments;
pub mod year_close;
pub mod year_promotion;

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DbErr, EntityTrait, QueryFilter, QuerySelect,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AcademicStage, EmployeeType, SchoolYearStatus, TeacherAssignmentRole,
            TeacherAssignmentStatus,
        },
        academic_levels, course_subjects as course_subjects_model, courses as courses_model,
        employees, people, school_years, students,
        teacher_assignments as teacher_assignments_model,
    },
    services::directory::unique_violation_constraint,
    views::{
        academic_calendar::regime_to_str,
        enrollments::{EnrollmentCourseSummary, EnrollmentStudentSummary},
    },
};

/// Exige que el curso esté dentro del alcance del docente autenticado.
/// `None` significa rol global (sin recorte). Fuera de alcance se responde
/// `404` para no revelar existencia.
pub(crate) fn ensure_course_visible(course_id: Uuid, visible: Option<&[Uuid]>) -> Result<()> {
    if visible.is_some_and(|ids| !ids.contains(&course_id)) {
        return Err(errors::not_found_error("Course was not found"));
    }
    Ok(())
}

/// Rol y carga con los que se crea una asignación automática de Docente de Aula.
const DEFAULT_HOMEROOM_WORKLOAD_CENTS: i64 = 10_000;

/// Horas semanales con las que una materia se enlaza automáticamente al pensum
/// de un curso (auto-población y propagación). La UI puede editarlas después.
pub(crate) const AUTO_WEEKLY_HOURS: i16 = 4;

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

/// Bloquea la fila del año escolar para serializar la numeración de secciones.
///
/// El `FOR UPDATE` sobre el año es la guarda de la carrera entre dos altas
/// simultáneas de la primera sección de un grado (`A`..`Z` se reparten bajo un
/// único escritor); después se bloquean las filas de los cursos hermanos.
///
/// # Errors
///
/// `404` si el año no existe.
pub(crate) async fn lock_school_year(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<school_years::Model> {
    school_years::Entity::find_by_id(school_year_id)
        .lock_exclusive()
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("School year was not found"))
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
    if employee.deleted_at.is_some()
        || employee
            .ended_on
            .is_some_and(|ended| ended <= chrono::Local::now().date_naive())
    {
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

/// Summary legible de un curso: nivel y año por nombre, nunca UUIDs.
///
/// # Errors
///
/// Cuando falla alguna de las consultas de nivel o año.
pub(crate) async fn load_course_summary(
    db: &impl ConnectionTrait,
    course: &courses_model::Model,
) -> Result<EnrollmentCourseSummary> {
    let level = academic_levels::Entity::find_by_id(course.academic_level_id)
        .one(db)
        .await?;
    let year = school_years::Entity::find_by_id(course.school_year_id)
        .one(db)
        .await?;
    Ok(EnrollmentCourseSummary::from_parts(
        course,
        level.as_ref().map(|level| level.name.as_str()),
        year.as_ref().map(|year| year.name.as_str()),
    ))
}

/// Summary legible de un estudiante con el nombre de su persona vinculada.
///
/// # Errors
///
/// Cuando falla la consulta de la persona.
pub(crate) async fn load_student_summary(
    db: &impl ConnectionTrait,
    student: &students::Model,
) -> Result<EnrollmentStudentSummary> {
    let person = people::Entity::find_by_id(student.person_id)
        .one(db)
        .await?;
    Ok(EnrollmentStudentSummary::from_parts(
        student,
        person.as_ref(),
    ))
}

/// Cursos, niveles y años precargados en lote para armar summaries legibles.
#[derive(Default)]
pub(crate) struct CourseLookup {
    courses: HashMap<Uuid, courses_model::Model>,
    levels: HashMap<Uuid, academic_levels::Model>,
    years: HashMap<Uuid, school_years::Model>,
}

impl CourseLookup {
    /// Precarga los cursos, niveles y años de los ids dados.
    ///
    /// # Errors
    ///
    /// Cuando falla alguna consulta.
    pub(crate) async fn load(
        db: &impl ConnectionTrait,
        course_ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<Self> {
        let course_ids: Vec<Uuid> = course_ids
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if course_ids.is_empty() {
            return Ok(Self::default());
        }
        let courses = courses_model::Entity::find()
            .filter(courses_model::Column::Id.is_in(course_ids))
            .all(db)
            .await?;
        let level_ids: Vec<Uuid> = courses
            .iter()
            .map(|course| course.academic_level_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let year_ids: Vec<Uuid> = courses
            .iter()
            .map(|course| course.school_year_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let levels = academic_levels::Entity::find()
            .filter(academic_levels::Column::Id.is_in(level_ids))
            .all(db)
            .await?;
        let years = school_years::Entity::find()
            .filter(school_years::Column::Id.is_in(year_ids))
            .all(db)
            .await?;
        Ok(Self {
            courses: courses
                .into_iter()
                .map(|course| (course.id, course))
                .collect(),
            levels: levels.into_iter().map(|level| (level.id, level)).collect(),
            years: years.into_iter().map(|year| (year.id, year)).collect(),
        })
    }

    /// Summary legible del curso, si fue precargado.
    #[must_use]
    pub(crate) fn summary(&self, course_id: Uuid) -> Option<EnrollmentCourseSummary> {
        let course = self.courses.get(&course_id)?;
        Some(EnrollmentCourseSummary::from_parts(
            course,
            self.levels
                .get(&course.academic_level_id)
                .map(|level| level.name.as_str()),
            self.years
                .get(&course.school_year_id)
                .map(|year| year.name.as_str()),
        ))
    }
}

/// Personas precargadas en lote para armar nombres legibles.
#[derive(Default)]
pub(crate) struct PersonLookup {
    people: HashMap<Uuid, people::Model>,
}

impl PersonLookup {
    /// Precarga las personas de los ids dados.
    ///
    /// # Errors
    ///
    /// Cuando falla la consulta.
    pub(crate) async fn load(
        db: &impl ConnectionTrait,
        person_ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<Self> {
        let person_ids: Vec<Uuid> = person_ids
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if person_ids.is_empty() {
            return Ok(Self::default());
        }
        let rows = people::Entity::find()
            .filter(people::Column::Id.is_in(person_ids))
            .all(db)
            .await?;
        Ok(Self {
            people: rows.into_iter().map(|person| (person.id, person)).collect(),
        })
    }

    /// Persona vinculada, si fue precargada.
    #[must_use]
    pub(crate) fn get(&self, person_id: Uuid) -> Option<&people::Model> {
        self.people.get(&person_id)
    }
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

/// Enlaza una materia del catálogo a un curso si aún no tiene una fila activa.
///
/// La usan la auto-población del pensum (alta de curso), la propagación de
/// materias (alta/edición de materia) y el servicio de especialistas. Si la
/// materia ya estaba activa en el curso, conserva horas y orden existentes.
///
/// # Errors
///
/// `409 course_subject_already_in_course` si una carrera intenta duplicarla.
pub(crate) async fn ensure_course_subject(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    subject_id: Uuid,
    report_card_order: Option<i32>,
    now: DateTimeWithTimeZone,
) -> Result<course_subjects_model::Model> {
    if let Some(existing) =
        course_subjects_model::Model::find_active_in_course_by_subject(db, course_id, subject_id)
            .await?
    {
        return Ok(existing);
    }
    course_subjects_model::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_id: ActiveValue::Set(course_id),
        subject_id: ActiveValue::Set(subject_id),
        weekly_hours: ActiveValue::Set(AUTO_WEEKLY_HOURS),
        report_card_order: ActiveValue::Set(report_card_order),
        subject_name_snapshot: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(db)
    .await
    .map_err(map_course_subject_unique)
}

/// Traduce las violaciones del índice único de materias de curso.
#[must_use]
pub(crate) fn map_course_subject_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_course_subjects_course_subject_active") => errors::business_conflict(
            "course_subject_already_in_course",
            "This subject is already assigned to the course",
        ),
        _ => err.into(),
    }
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
