//! Resumen agregado de auditoría de notas (`GET /grading/audit-summary`).
//!
//! Una sola pasada acumula cursos, materias, matrículas activas, evaluaciones,
//! notas vigentes y resultados de lapso en estructuras en memoria. El número
//! de consultas es constante (no hay N+1 por curso ni por materia) y la regla
//! de `expected_grades` respeta el régimen real de cada nivel:
//!
//! - Primaria: evaluaciones publicadas/closed × matrículas activas;
//!   se descuentan las notas vigentes de esas evaluaciones.
//! - Preescolar: una observación de lapso por estudiante y materia, persistida
//!   en `term_subject_results.descriptive_summary` (ver `preschool.rs`).

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{EvaluationStatus, GradingRegimeType},
        academic_levels, academic_terms, course_subjects, courses, employees, enrollments,
        evaluations, people, school_years, student_evaluation_grades, subjects,
        teacher_assignments, term_subject_results,
    },
    services::enrollments::PersonLookup,
    views::{
        academic_calendar::{regime_to_str, stage_to_str},
        grading::{
            AuditCourseRow, AuditKpis, AuditSubjectRow, AuditSummaryQuery, AuditSummaryResponse,
            AuditTermSummary,
        },
    },
};

fn display_name(person: Option<&people::Model>) -> Option<String> {
    let person = person?;
    let full = [person.first_names.as_str(), person.last_names.as_str()]
        .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if full.is_empty() { None } else { Some(full) }
}

/// Compone el resumen de auditoría del año/lapso solicitados.
///
/// # Errors
///
/// `404` si el año o el lapso no existen; `400` si el lapso no pertenece al
/// año; cualquier fallo de consulta de la base de datos.
pub async fn get(ctx: &AppContext, query: &AuditSummaryQuery) -> Result<AuditSummaryResponse> {
    let year = school_years::Entity::find_by_id(query.school_year_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("School year was not found"))?;
    let term = academic_terms::Entity::find_by_id(query.term_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Academic term was not found"))?;
    if term.school_year_id != query.school_year_id {
        return Err(errors::validation_error(
            "term_id does not belong to the school year",
        ));
    }

    let course_rows = courses::Model::list_active_for_year(&ctx.db, query.school_year_id).await?;
    let course_ids: Vec<Uuid> = course_rows.iter().map(|course| course.id).collect();
    let pairs = course_subjects::Model::list_active_for_courses(&ctx.db, &course_ids).await?;

    let subject_ids: Vec<Uuid> = pairs
        .iter()
        .map(|(course_subject, _)| course_subject.subject_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let level_ids: Vec<Uuid> = course_rows
        .iter()
        .map(|course| course.academic_level_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let subjects: HashMap<Uuid, subjects::Model> = if subject_ids.is_empty() {
        HashMap::new()
    } else {
        // Incluir materias retiradas: los course_subjects históricos siguen
        // vigentes y su nombre congelado debe seguir siendo legible.
        subjects::Entity::find()
            .filter(subjects::Column::Id.is_in(subject_ids))
            .all(&ctx.db)
            .await?
            .into_iter()
            .map(|subject| (subject.id, subject))
            .collect()
    };
    let levels: HashMap<Uuid, academic_levels::Model> = if level_ids.is_empty() {
        HashMap::new()
    } else {
        academic_levels::Entity::find()
            .filter(academic_levels::Column::Id.is_in(level_ids))
            .all(&ctx.db)
            .await?
            .into_iter()
            .map(|level| (level.id, level))
            .collect()
    };

    let active_by_course: HashMap<Uuid, usize> = if course_ids.is_empty() {
        HashMap::new()
    } else {
        let rows = enrollments::Entity::find()
            .filter(enrollments::Column::CourseId.is_in(course_ids.clone()))
            .filter(enrollments::reportable_status_condition())
            .filter(enrollments::Column::DeletedAt.is_null())
            .all(&ctx.db)
            .await?;
        let mut counts: HashMap<Uuid, usize> = HashMap::new();
        for row in rows {
            *counts.entry(row.course_id).or_default() += 1;
        }
        counts
    };

    let course_subject_ids: Vec<Uuid> = pairs
        .iter()
        .map(|(course_subject, _)| course_subject.id)
        .collect();
    let evaluations: Vec<evaluations::Model> = if course_subject_ids.is_empty() {
        Vec::new()
    } else {
        evaluations::Entity::find()
            .filter(evaluations::Column::CourseSubjectId.is_in(course_subject_ids.clone()))
            .filter(evaluations::Column::TermId.eq(query.term_id))
            .filter(evaluations::Column::DeletedAt.is_null())
            .all(&ctx.db)
            .await?
            .into_iter()
            .filter(|evaluation| evaluation.status != EvaluationStatus::Cancelled)
            .collect()
    };
    let gradable_ids: Vec<Uuid> = evaluations
        .iter()
        .filter(|evaluation| {
            matches!(
                evaluation.status,
                EvaluationStatus::Published | EvaluationStatus::Closed
            )
        })
        .map(|evaluation| evaluation.id)
        .collect();

    // Un único lote de notas: las vigentes son las que no están anuladas ni
    // han sido sustituidas por otra nota posterior.
    let all_grades: Vec<student_evaluation_grades::Model> = if gradable_ids.is_empty() {
        Vec::new()
    } else {
        student_evaluation_grades::Entity::find()
            .filter(student_evaluation_grades::Column::EvaluationId.is_in(gradable_ids.clone()))
            .all(&ctx.db)
            .await?
    };
    let superseded: HashSet<Uuid> = all_grades
        .iter()
        .filter_map(|grade| grade.supersedes_grade_id)
        .collect();
    let current_grades_by_evaluation: HashMap<Uuid, usize> = {
        let mut counts: HashMap<Uuid, usize> = HashMap::new();
        for grade in &all_grades {
            if grade.voided_at.is_none() && !superseded.contains(&grade.id) {
                *counts.entry(grade.evaluation_id).or_default() += 1;
            }
        }
        counts
    };

    let results: Vec<term_subject_results::Model> = if course_subject_ids.is_empty() {
        Vec::new()
    } else {
        term_subject_results::Entity::find()
            .filter(term_subject_results::Column::CourseSubjectId.is_in(course_subject_ids.clone()))
            .filter(term_subject_results::Column::TermId.eq(query.term_id))
            .all(&ctx.db)
            .await?
    };

    let assignments = teacher_assignments::Model::list_active_primary_in_courses(
        &ctx.db,
        &course_subject_ids,
        None,
    )
    .await?;
    let employee_ids: Vec<Uuid> = assignments
        .iter()
        .map(|assignment| assignment.employee_id)
        .chain(
            course_rows
                .iter()
                .filter_map(|course| course.homeroom_teacher_id),
        )
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let employees: HashMap<Uuid, employees::Model> = if employee_ids.is_empty() {
        HashMap::new()
    } else {
        employees::Entity::find()
            .filter(employees::Column::Id.is_in(employee_ids))
            .filter(employees::Column::DeletedAt.is_null())
            .all(&ctx.db)
            .await?
            .into_iter()
            .map(|employee| (employee.id, employee))
            .collect()
    };
    let people = PersonLookup::load(
        &ctx.db,
        employees.values().map(|employee| employee.person_id),
    )
    .await?;

    let teacher_by_course_subject: HashMap<Uuid, String> = assignments
        .iter()
        .filter_map(|assignment| {
            let employee = employees.get(&assignment.employee_id)?;
            let name = display_name(people.get(employee.person_id))?;
            Some((assignment.course_subject_id, name))
        })
        .collect();

    let mut total_drafts = 0_usize;
    let mut courses_out: Vec<AuditCourseRow> = Vec::with_capacity(course_rows.len());
    for course in &course_rows {
        let level = levels.get(&course.academic_level_id);
        let level_name = level
            .map(|level| level.name.clone())
            .unwrap_or_else(|| "Nivel desconocido".to_string());
        let stage = level
            .map(|level| stage_to_str(level.stage).to_string())
            .unwrap_or_default();
        let regime = level
            .map(|level| regime_to_str(level.grading_regime).to_string())
            .unwrap_or_default();
        let descriptive = level
            .map(|level| level.grading_regime == GradingRegimeType::Descriptive)
            .unwrap_or(false);
        let homeroom_teacher_name = course
            .homeroom_teacher_id
            .and_then(|id| employees.get(&id))
            .and_then(|employee| people.get(employee.person_id))
            .and_then(|person| display_name(Some(person)));

        let active = active_by_course.get(&course.id).copied().unwrap_or(0);
        let mut subjects_out: Vec<AuditSubjectRow> = Vec::new();
        for (course_subject, _) in pairs.iter().filter(|(_, sibling)| {
            sibling
                .as_ref()
                .is_some_and(|sibling| sibling.id == course.id)
        }) {
            let subject_name = subjects
                .get(&course_subject.subject_id)
                .map(|subject| course_subject.display_name(subject))
                .unwrap_or_else(|| "Materia desconocida".to_string());
            let drafts = evaluations
                .iter()
                .filter(|evaluation| {
                    evaluation.course_subject_id == course_subject.id
                        && evaluation.status == EvaluationStatus::Draft
                })
                .count();
            let published = evaluations
                .iter()
                .filter(|evaluation| {
                    evaluation.course_subject_id == course_subject.id
                        && matches!(
                            evaluation.status,
                            EvaluationStatus::Published | EvaluationStatus::Closed
                        )
                })
                .count();
            let loaded = if descriptive {
                results
                    .iter()
                    .filter(|result| {
                        result.course_subject_id == course_subject.id
                            && result
                                .descriptive_summary
                                .as_ref()
                                .is_some_and(|s| !s.trim().is_empty())
                    })
                    .count()
            } else {
                evaluations
                    .iter()
                    .filter(|evaluation| {
                        evaluation.course_subject_id == course_subject.id
                            && gradable_ids.contains(&evaluation.id)
                    })
                    .map(|evaluation| {
                        current_grades_by_evaluation
                            .get(&evaluation.id)
                            .copied()
                            .unwrap_or(0)
                    })
                    .sum()
            };
            let consolidated = results
                .iter()
                .filter(|result| result.course_subject_id == course_subject.id)
                .count();
            let expected = if descriptive {
                active
            } else {
                published.saturating_mul(active)
            };
            let missing = expected.saturating_sub(loaded);
            let status = if drafts == 0 && loaded == 0 && published == 0 && consolidated == 0 {
                "empty"
            } else if missing > 0 || drafts > 0 {
                "pending"
            } else {
                "ready"
            };
            total_drafts += drafts;
            subjects_out.push(AuditSubjectRow {
                course_subject_id: course_subject.id,
                subject_name,
                teacher_name: teacher_by_course_subject.get(&course_subject.id).cloned(),
                is_specialty: subjects
                    .get(&course_subject.subject_id)
                    .is_some_and(|subject| subject.is_specialty),
                draft_evaluations: drafts,
                published_evaluations: published,
                loaded_grades: loaded,
                expected_grades: expected,
                missing_grades: missing,
                results_consolidated_count: consolidated,
                status: status.to_string(),
            });
        }
        subjects_out.sort_by(|left, right| left.subject_name.cmp(&right.subject_name));

        let subjects_ready = subjects_out
            .iter()
            .filter(|subject| subject.status == "ready")
            .count();
        let subjects_with_pending = subjects_out
            .iter()
            .filter(|subject| subject.status == "pending")
            .count();
        let course_status = if subjects_out.is_empty()
            || subjects_out.iter().all(|subject| subject.status == "empty")
        {
            "empty"
        } else if subjects_ready == subjects_out.len() {
            "ready"
        } else {
            "pending"
        };
        let mut course_drafts = 0_usize;
        let mut course_missing = 0_usize;
        for subject in &subjects_out {
            course_drafts += subject.draft_evaluations;
            course_missing += subject.missing_grades;
        }
        courses_out.push(AuditCourseRow {
            course_id: course.id,
            level_name,
            section: course.section.clone(),
            stage,
            grading_regime: regime,
            homeroom_teacher_name,
            active_enrollments_count: active,
            subjects_total: subjects_out.len(),
            subjects_ready,
            subjects_with_pending,
            draft_evaluations: course_drafts,
            missing_grades: course_missing,
            status: course_status.to_string(),
            subjects: subjects_out,
        });
    }
    courses_out.sort_by(|left, right| {
        left.level_name
            .cmp(&right.level_name)
            .then_with(|| left.section.cmp(&right.section))
    });

    let courses_total = courses_out.len();
    let courses_ready = courses_out
        .iter()
        .filter(|course| course.status == "ready")
        .count();
    let courses_with_pending = courses_out
        .iter()
        .filter(|course| course.status == "pending")
        .count();
    Ok(AuditSummaryResponse {
        school_year_id: year.id,
        school_year_name: year.name,
        term: AuditTermSummary {
            id: term.id,
            term_number: i32::from(term.term_number),
            name: term.name,
            is_open: term.is_open,
            force_open: term.force_open,
        },
        generated_at: chrono::Utc::now(),
        kpis: AuditKpis {
            courses_total,
            courses_ready,
            courses_with_pending,
            draft_evaluations: total_drafts,
        },
        courses: courses_out,
    })
}
