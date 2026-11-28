//! Herencia automática del pensum entre secciones.
//!
//! Al abrir una sección nueva, el curso nace con las materias de su sección
//! hermana del mismo año (`subject_id`, `weekly_hours` y `report_card_order`).
//! Si el año actual aún no tiene materias para ese nivel, se hereda el pensum
//! del curso del mismo nivel en el año escolar inmediatamente anterior.
//!
//! La copia ocurre dentro de la misma transacción del alta; no se copian
//! asignaciones docentes (son por sección) y la auto-asignación del Docente de
//! Aula en Preescolar/Primaria se resuelve después con
//! `ensure_homeroom_assignments`.

use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::models::{
    course_subjects,
    courses::{Column, Entity, Model},
    school_years,
};

/// Resultado de la herencia de pensum.
#[derive(Debug, Default)]
pub(crate) struct InheritedPensum {
    /// Curso del que se copiaron las materias, si hubo fuente.
    pub source_course_id: Option<Uuid>,
    /// Cantidad de materias copiadas.
    pub copied: usize,
}

/// Copia el pensum de la sección hermana más completa o, en su defecto, del
/// curso del mismo nivel en el año escolar anterior.
///
/// # Errors
///
/// Cuando falla alguna consulta o inserción.
pub(crate) async fn inherit(
    db: &impl ConnectionTrait,
    new_course_id: Uuid,
    academic_level_id: Uuid,
    siblings: &[Model],
    current_year_start: chrono::NaiveDate,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<InheritedPensum> {
    let mut source = best_source(db, siblings).await?;

    if source.is_none()
        && let Some(previous) =
            school_years::Model::find_immediately_previous(db, current_year_start).await?
    {
        let previous_courses = active_courses_for_level(db, previous.id, academic_level_id).await?;
        source = best_source(db, &previous_courses).await?;
    }

    let Some((source_course_id, subjects)) = source else {
        return Ok(InheritedPensum::default());
    };

    let copied = copy_from(db, new_course_id, &subjects, now).await?;

    Ok(InheritedPensum {
        source_course_id: Some(source_course_id),
        copied,
    })
}

/// Copia literalmente las materias de un curso de origen a uno nuevo.
///
/// Conserva `subject_id`, `weekly_hours` y `report_card_order` tal como estaban,
/// de modo que los ajustes manuales del pensum sobreviven a la clonación. Es la
/// misma primitiva que usa la herencia entre secciones.
///
/// # Errors
///
/// Cuando falla alguna inserción o se viola el índice único de materias.
pub(crate) async fn copy_from(
    db: &impl ConnectionTrait,
    new_course_id: Uuid,
    subjects: &[course_subjects::Model],
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<usize> {
    let mut copied = 0;
    for subject in subjects {
        course_subjects::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            course_id: ActiveValue::Set(new_course_id),
            subject_id: ActiveValue::Set(subject.subject_id),
            weekly_hours: ActiveValue::Set(subject.weekly_hours),
            report_card_order: ActiveValue::Set(subject.report_card_order),
            // El snapshot es histórico del año cerrado: el curso nuevo toma el
            // catálogo vigente hasta que su año se cierre.
            subject_name_snapshot: ActiveValue::Set(None),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
            deleted_at: ActiveValue::Set(None),
        }
        .insert(db)
        .await?;
        copied += 1;
    }
    Ok(copied)
}

/// Cursos activos de un `(año, nivel)`, ordenados por id para que la elección
/// de la fuente sea determinista.
async fn active_courses_for_level(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    academic_level_id: Uuid,
) -> Result<Vec<Model>> {
    Ok(Entity::find()
        .filter(Column::DeletedAt.is_null())
        .filter(Column::SchoolYearId.eq(school_year_id))
        .filter(Column::AcademicLevelId.eq(academic_level_id))
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

/// Elige el curso con más materias activas; los empates se resuelven por el
/// orden de entrada (id ascendente).
async fn best_source(
    db: &impl ConnectionTrait,
    courses: &[Model],
) -> Result<Option<(Uuid, Vec<course_subjects::Model>)>> {
    let mut best: Option<(Uuid, Vec<course_subjects::Model>)> = None;
    for course in courses {
        let subjects: Vec<course_subjects::Model> =
            course_subjects::Model::list_active_for_course(db, course.id)
                .await?
                .into_iter()
                .map(|(course_subject, _subject)| course_subject)
                .collect();
        if subjects.is_empty() {
            continue;
        }
        let better = best
            .as_ref()
            .is_none_or(|(_, current)| subjects.len() > current.len());
        if better {
            best = Some((course.id, subjects));
        }
    }
    Ok(best)
}
