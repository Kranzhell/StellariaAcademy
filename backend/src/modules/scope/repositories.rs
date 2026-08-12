//! Cómputo del alcance de un docente sobre los recursos de `Grade*` y
//! `schedule_slots`. Sigue la regla definida en
//! [ADR-0009](https://docs/decisions/0009-teacher-scope-model.md) §D5
//! (base) y [ADR-0010](https://docs/decisions/0010-teacher-scope-revision.md) §D5-bis
//! (homeroom-view).

use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};
use std::collections::HashSet;
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::core::scope::TeacherScope;
use crate::entities::sea_orm_active_enums::TeacherAssignmentStatus;
use crate::entities::{course_subjects, courses, school_years, teacher_assignments};

/// Resuelve el alcance de un docente en el año escolar activo.
///
/// Si no hay año escolar activo, devuelve un `TeacherScope` con
/// `employee_id` presente pero los dos conjuntos vacíos (el docente
/// no ve filas en `Grade*` ni `schedule_slots`). Esta rama es defensiva
/// para estados donde la institución aún no ha creado su primer año
/// escolar; en operación normal siempre habrá uno.
pub async fn compute_teacher_scope<C: ConnectionTrait>(
    db: &C,
    employee_id: Uuid,
) -> Result<TeacherScope, AppError> {
    let active_school_year = school_years::Entity::find()
        .filter(school_years::Column::IsArchived.eq(false))
        .select_only()
        .column(school_years::Column::Id)
        .order_by_desc(school_years::Column::StartDate)
        .limit(1)
        .into_tuple::<Uuid>()
        .one(db)
        .await?;

    let Some(active_school_year) = active_school_year else {
        return Ok(TeacherScope {
            employee_id: Some(employee_id),
            base_course_subject_ids: HashSet::new(),
            homeroom_only_course_subject_ids: HashSet::new(),
        });
    };

    // D5 base: course_subject_id con teacher_assignments activa del docente.
    // Paso 1: filtramos por empleado + status + deleted_at.
    let ta_cs_ids: Vec<Uuid> = teacher_assignments::Entity::find()
        .select_only()
        .column(teacher_assignments::Column::CourseSubjectId)
        .filter(teacher_assignments::Column::EmployeeId.eq(employee_id))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .filter(teacher_assignments::Column::Status.eq(TeacherAssignmentStatus::Active))
        .distinct()
        .into_tuple::<Uuid>()
        .all(db)
        .await?;

    // Paso 2: cruzamos con course_subjects + courses para quedarnos solo
    // con los del año escolar activo. Sin join anidado: dos consultas
    // (una sola tabla y `IN (...)`).
    let base_cs: Vec<Uuid> = if ta_cs_ids.is_empty() {
        Vec::new()
    } else {
        course_subjects::Entity::find()
            .select_only()
            .column(course_subjects::Column::Id)
            .inner_join(courses::Entity)
            .filter(course_subjects::Column::Id.is_in(ta_cs_ids))
            .filter(courses::Column::SchoolYearId.eq(active_school_year))
            .filter(courses::Column::DeletedAt.is_null())
            .filter(course_subjects::Column::DeletedAt.is_null())
            .distinct()
            .into_tuple::<Uuid>()
            .all(db)
            .await?
    };

    // D5-bis homeroom-view: course_subjects de cursos donde el docente
    // figura como homeroom_teacher_id en el año escolar activo.
    let homeroom_cs: Vec<Uuid> = course_subjects::Entity::find()
        .select_only()
        .column(course_subjects::Column::Id)
        .inner_join(courses::Entity)
        .filter(courses::Column::HomeroomTeacherId.is_not_null())
        .filter(courses::Column::HomeroomTeacherId.eq(employee_id))
        .filter(courses::Column::SchoolYearId.eq(active_school_year))
        .filter(courses::Column::DeletedAt.is_null())
        .filter(course_subjects::Column::DeletedAt.is_null())
        .distinct()
        .into_tuple::<Uuid>()
        .all(db)
        .await?;

    let base_set: HashSet<Uuid> = base_cs.into_iter().collect();
    let homeroom_set: HashSet<Uuid> = homeroom_cs.into_iter().collect();
    let homeroom_only: HashSet<Uuid> = homeroom_set.difference(&base_set).copied().collect();

    Ok(TeacherScope {
        employee_id: Some(employee_id),
        base_course_subject_ids: base_set,
        homeroom_only_course_subject_ids: homeroom_only,
    })
}
