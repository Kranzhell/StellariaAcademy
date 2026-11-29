//! Alcance del home de calificaciones (`GET /my-scope`).
//!
//! - **Docente:** materias de sus asignaciones activas y de las secciones donde
//!   es guía, con `can_write` solo para las asignaciones directas.
//! - **Director / coordinador / administrativo:** todas las materias activas del
//!   año escolar activo, en solo lectura salvo que tengan una asignación activa
//!   en la materia consultada (`can_write`).

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::{
    models::{academic_levels, academic_terms, course_subjects, courses, school_years, subjects},
    services::{grading::access::GradingAccess, teaching::teacher_scope::TeacherScope},
    views::{
        academic_calendar::{regime_to_str, stage_to_str, status_to_str},
        grading::{MyScopeCourseSubject, MyScopeResponse, TermEvaluationSummary},
    },
};

/// Devuelve el alcance de calificaciones del solicitante.
///
/// # Errors
///
/// Cuando falla alguna consulta.
pub async fn my_scope(
    ctx: &AppContext,
    access: &GradingAccess,
    actor_scope: &TeacherScope,
    employee_id: Option<Uuid>,
) -> Result<MyScopeResponse> {
    // El guía se deriva de `courses`, no de `pairs`: un curso recién creado
    // puede no tener materias todavía. Se acota al año activo para no confundir
    // a un guía de años pasados con el guía del año en curso; si no hay año
    // activo se conserva cualquier año (así no se pierden los boletines al
    // cerrar el año). Solo aplica a docentes: los roles globales son `false`.
    let is_homeroom = if access.is_teacher() {
        if let Some(employee_id) = employee_id {
            let mut query = courses::Entity::find()
                .filter(courses::Column::HomeroomTeacherId.eq(employee_id))
                .filter(courses::Column::DeletedAt.is_null());
            if let Some(year) = school_years::Model::find_active_excluding(&ctx.db, None).await? {
                query = query.filter(courses::Column::SchoolYearId.eq(year.id));
            }
            query.one(&ctx.db).await?.is_some()
        } else {
            false
        }
    } else {
        false
    };

    let pairs = if access.is_teacher() {
        let mut pairs = course_subjects::Model::list_active_by_ids(
            &ctx.db,
            actor_scope.direct_course_subject_ids(),
        )
        .await?;
        pairs.extend(
            course_subjects::Model::list_active_for_courses(
                &ctx.db,
                actor_scope.homeroom_course_ids(),
            )
            .await?,
        );
        let mut seen = HashSet::new();
        pairs.retain(|(course_subject, _)| seen.insert(course_subject.id));
        pairs
    } else {
        match school_years::Model::find_active_excluding(&ctx.db, None).await? {
            Some(year) => {
                course_subjects::Model::list_active_for_school_year(&ctx.db, year.id).await?
            }
            None => Vec::new(),
        }
    };

    let subject_ids = unique_ids(
        pairs
            .iter()
            .map(|(course_subject, _)| course_subject.subject_id),
    );
    let level_ids = unique_ids(
        pairs
            .iter()
            .filter_map(|(_, course)| course.as_ref().map(|course| course.academic_level_id)),
    );
    let year_ids = unique_ids(
        pairs
            .iter()
            .filter_map(|(_, course)| course.as_ref().map(|course| course.school_year_id)),
    );
    let years: HashMap<Uuid, school_years::Model> = if year_ids.is_empty() {
        HashMap::new()
    } else {
        school_years::Entity::find()
            .filter(school_years::Column::Id.is_in(year_ids.clone()))
            .all(&ctx.db)
            .await?
            .into_iter()
            .map(|year| (year.id, year))
            .collect()
    };

    let subject_models = if subject_ids.is_empty() {
        Vec::new()
    } else {
        // El alcance docente sigue mostrando materias de años cerrados aunque
        // ya no estén en el catálogo activo.
        subjects::Entity::find()
            .filter(subjects::Column::Id.is_in(subject_ids))
            .all(&ctx.db)
            .await?
    };
    let subjects_by_id: HashMap<Uuid, subjects::Model> = subject_models
        .into_iter()
        .map(|subject| (subject.id, subject))
        .collect();

    let level_models = if level_ids.is_empty() {
        Vec::new()
    } else {
        academic_levels::Entity::find()
            .filter(academic_levels::Column::Id.is_in(level_ids))
            .all(&ctx.db)
            .await?
    };
    let levels_by_id: HashMap<Uuid, academic_levels::Model> = level_models
        .into_iter()
        .map(|level| (level.id, level))
        .collect();

    let mut terms_by_year: HashMap<Uuid, Vec<TermEvaluationSummary>> = HashMap::new();
    for year_id in year_ids {
        let terms = academic_terms::Entity::find()
            .filter(academic_terms::Column::SchoolYearId.eq(year_id))
            .order_by_asc(academic_terms::Column::TermNumber)
            .all(&ctx.db)
            .await?;
        terms_by_year.insert(
            year_id,
            terms.iter().map(TermEvaluationSummary::from).collect(),
        );
    }

    let mut stages = Vec::new();
    let mut course_subjects = Vec::with_capacity(pairs.len());
    for (course_subject, course) in pairs {
        let Some(course) = course else {
            continue;
        };
        let Some(subject) = subjects_by_id.get(&course_subject.subject_id) else {
            continue;
        };
        let Some(level) = levels_by_id.get(&course.academic_level_id) else {
            continue;
        };
        let stage = stage_to_str(level.stage);
        if !stages.iter().any(|current: &String| current == stage) {
            stages.push(stage.to_string());
        }
        course_subjects.push(MyScopeCourseSubject {
            id: course_subject.id,
            course_id: course.id,
            course_section: course.section.clone(),
            level_name: levels_by_id
                .get(&course.academic_level_id)
                .map(|level| level.name.clone()),
            subject_id: course_subject.subject_id,
            subject_name: course_subject.display_name(subject),
            course_stage: stage.to_string(),
            grading_regime: regime_to_str(level.grading_regime).to_string(),
            can_write: !access.is_read_only()
                && actor_scope.can_write_course_subject(course_subject.id),
            school_year_status: years
                .get(&course.school_year_id)
                .map(|year| status_to_str(year.status).to_string())
                .unwrap_or_default(),
            available_terms: terms_by_year
                .get(&course.school_year_id)
                .cloned()
                .unwrap_or_default(),
        });
    }

    Ok(MyScopeResponse {
        stages,
        course_subjects,
        is_homeroom,
    })
}

fn unique_ids(iter: impl Iterator<Item = Uuid>) -> Vec<Uuid> {
    iter.collect::<HashSet<_>>().into_iter().collect()
}
