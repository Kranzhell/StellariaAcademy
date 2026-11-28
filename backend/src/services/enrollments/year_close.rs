//! Proyección set-based del cierre de año (ADR-0025).
//!
//! Calcula una sola vez qué matrículas `active` se resolverán como
//! `promoted`/`repeating`/`graduated`, qué estudiantes de Primaria no tienen
//! literal integral completo y qué advertencias debe mostrar el checklist.
//! El mismo resultado alimenta `GET /school-years/{id}/close-impact` y la
//! transacción que cierra el año, para que lo anunciado y lo aplicado no
//! puedan divergir.
//!
//! Todas las consultas son agregadas: cursos, niveles, matrículas, resultados
//! de lapso, notas y personas se precargan en `HashMap`s. Cero consultas por
//! estudiante.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    models::{
        _entities::sea_orm_active_enums::{EnrollmentStatus, EvaluationStatus, GradingRegimeType},
        academic_levels, academic_terms, course_subjects, courses, enrollments, evaluations,
        people, student_evaluation_grades, students, term_subject_results,
    },
    services::{
        audit::{self, AuditActor, action},
        enrollments::progression::resolve_on_year_close,
        grading::{calc::ebra_rank, report_card::integral_letter_from_ebra_scores},
    },
};

/// Motivo por el que un estudiante no tiene literal integral completo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnresolvedReason {
    /// Falta el resultado de algún lapso de alguna materia.
    MissingTermResults,
    /// Los tres lapsos están completos pero no hay notas EBRA válidas.
    NoValidGrades,
}

impl UnresolvedReason {
    #[must_use]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::MissingTermResults => "missing_term_results",
            Self::NoValidGrades => "no_valid_grades",
        }
    }
}

/// Entrada acotada del checklist para un estudiante sin evaluar.
#[derive(Debug)]
pub(crate) struct UnresolvedEnrollment {
    pub enrollment_id: Uuid,
    pub student_name: String,
    pub reason: UnresolvedReason,
}

/// Resultado de la proyección de cierre. `resolutions` se aplica dentro de la
/// transacción que cierra el año (bloque 6).
#[derive(Debug, Default)]
pub(crate) struct YearCloseProjection {
    pub open_terms: u64,
    pub draft_evaluations: u64,
    pub primary_without_integral: u64,
    pub total_unresolved: u64,
    pub unresolved_enrollments: Vec<UnresolvedEnrollment>,
    pub promoted: u64,
    pub repeating: u64,
    pub graduated: u64,
    pub resolutions: Vec<(Uuid, EnrollmentStatus)>,
}

/// Proyecta el cierre de un año sin mutar nada.
///
/// # Errors
///
/// Cuando falla alguna consulta. Un año sin matrículas `active` produce una
/// proyección vacía, no un error.
pub(crate) async fn project(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<YearCloseProjection> {
    let terms = academic_terms::Entity::find()
        .filter(academic_terms::Column::SchoolYearId.eq(school_year_id))
        .all(db)
        .await?;
    let term_ids: Vec<Uuid> = terms.iter().map(|term| term.id).collect();
    let open_terms = terms.iter().filter(|term| term.is_open).count() as u64;

    let pairs = course_subjects::Model::list_active_for_school_year(db, school_year_id).await?;
    let course_subject_ids: Vec<Uuid> = pairs
        .iter()
        .map(|(course_subject, _)| course_subject.id)
        .collect();
    let draft_evaluations = if course_subject_ids.is_empty() {
        0
    } else {
        evaluations::Entity::find()
            .filter(evaluations::Column::CourseSubjectId.is_in(course_subject_ids.clone()))
            .filter(evaluations::Column::Status.eq(EvaluationStatus::Draft))
            .filter(evaluations::Column::DeletedAt.is_null())
            .count(db)
            .await?
    };

    let active = enrollments::Entity::find()
        .filter(enrollments::Column::SchoolYearId.eq(school_year_id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .filter(enrollments::Column::Status.eq(EnrollmentStatus::Active))
        .all(db)
        .await?;
    let enrollment_ids: Vec<Uuid> = active.iter().map(|enrollment| enrollment.id).collect();

    let level_ids: Vec<Uuid> = pairs
        .iter()
        .filter_map(|(_, course)| course.as_ref().map(|course| course.academic_level_id))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let levels: HashMap<Uuid, academic_levels::Model> = if level_ids.is_empty() {
        HashMap::new()
    } else {
        academic_levels::Entity::find()
            .filter(academic_levels::Column::Id.is_in(level_ids))
            .all(db)
            .await?
            .into_iter()
            .map(|level| (level.id, level))
            .collect()
    };
    let courses: HashMap<Uuid, courses::Model> = pairs
        .iter()
        .filter_map(|(_, course)| course.clone().map(|course| (course.id, course)))
        .collect();
    let mut subjects_by_course: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (course_subject, course) in &pairs {
        if let Some(course) = course {
            subjects_by_course
                .entry(course.id)
                .or_default()
                .push(course_subject.id);
        }
    }

    let term_results =
        term_subject_results::Model::list_for_enrollments(db, &enrollment_ids).await?;
    let mut results_by_pair: HashMap<(Uuid, Uuid), HashSet<Uuid>> = HashMap::new();
    for result in term_results {
        results_by_pair
            .entry((result.enrollment_id, result.course_subject_id))
            .or_default()
            .insert(result.term_id);
    }

    let grades =
        student_evaluation_grades::Model::list_valid_for_course_subjects(db, &course_subject_ids)
            .await?;
    let mut scores_by_pair: HashMap<(Uuid, Uuid), Vec<Decimal>> = HashMap::new();
    for grade in grades {
        if let Some(letter) = grade.qualitative_ebra {
            scores_by_pair
                .entry((grade.enrollment_id, grade.course_subject_id))
                .or_default()
                .push(Decimal::from(ebra_rank(letter)));
        }
    }

    let student_ids: Vec<Uuid> = active
        .iter()
        .map(|enrollment| enrollment.student_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let students: HashMap<Uuid, students::Model> = if student_ids.is_empty() {
        HashMap::new()
    } else {
        students::Entity::find()
            .filter(students::Column::Id.is_in(student_ids))
            .all(db)
            .await?
            .into_iter()
            .map(|student| (student.id, student))
            .collect()
    };
    let person_ids: Vec<Uuid> = students
        .values()
        .map(|student| student.person_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let people: HashMap<Uuid, people::Model> = if person_ids.is_empty() {
        HashMap::new()
    } else {
        people::Entity::find()
            .filter(people::Column::Id.is_in(person_ids))
            .all(db)
            .await?
            .into_iter()
            .map(|person| (person.id, person))
            .collect()
    };

    let mut projection = YearCloseProjection {
        open_terms,
        draft_evaluations,
        ..YearCloseProjection::default()
    };

    for enrollment in active {
        let Some(course) = courses.get(&enrollment.course_id) else {
            continue;
        };
        let Some(level) = levels.get(&course.academic_level_id) else {
            continue;
        };
        let subject_ids = subjects_by_course
            .get(&course.id)
            .map(Vec::as_slice)
            .unwrap_or_default();

        let complete = terms.len() == 3
            && subject_ids.iter().all(|course_subject_id| {
                results_by_pair
                    .get(&(enrollment.id, *course_subject_id))
                    .is_some_and(|terms_with_result| {
                        term_ids
                            .iter()
                            .all(|term_id| terms_with_result.contains(term_id))
                    })
            });
        let mut scores = Vec::new();
        for course_subject_id in subject_ids {
            if let Some(values) = scores_by_pair.get(&(enrollment.id, *course_subject_id)) {
                scores.extend(values.iter().copied());
            }
        }
        let letter = if complete && !scores.is_empty() {
            integral_letter_from_ebra_scores(&scores)
        } else {
            None
        };
        // El literal de Primaria debe ser `A`–`E`; si la escala produce otra
        // cosa, se trata como ausente y se reporta en el checklist.
        let letter = letter.filter(|raw| matches!(raw.as_str(), "A" | "B" | "C" | "D" | "E"));
        let reason = if !complete {
            Some(UnresolvedReason::MissingTermResults)
        } else if letter.is_none() {
            Some(UnresolvedReason::NoValidGrades)
        } else {
            None
        };

        let Some(status) =
            resolve_on_year_close(level.stage, level.level_number, letter.as_deref())
        else {
            continue;
        };
        match status {
            EnrollmentStatus::Promoted => projection.promoted += 1,
            EnrollmentStatus::Repeating => projection.repeating += 1,
            EnrollmentStatus::Graduated => projection.graduated += 1,
            _ => {}
        }
        projection.resolutions.push((enrollment.id, status));

        if let Some(reason) = reason {
            projection.total_unresolved += 1;
            if level.grading_regime == GradingRegimeType::QualitativePrimary {
                projection.primary_without_integral += 1;
            }
            if projection.unresolved_enrollments.len() < 10 {
                let name = students
                    .get(&enrollment.student_id)
                    .and_then(|student| people.get(&student.person_id))
                    .map(|person| {
                        [person.first_names.as_str(), person.last_names.as_str()]
                            .into_iter()
                            .filter(|part| !part.trim().is_empty())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| "Estudiante sin nombre".to_string());
                projection
                    .unresolved_enrollments
                    .push(UnresolvedEnrollment {
                        enrollment_id: enrollment.id,
                        student_name: name,
                        reason,
                    });
            }
        }
    }

    Ok(projection)
}

/// Aplica la proyección dentro de la transacción que cierra el año.
///
/// Es un `UPDATE` por matrícula resuelta, sin `SELECT` previo: la fila ya fue
/// leída por [`project`] y toda la operación comparte transacción con el
/// cambio de estado del año.
///
/// # Errors
///
/// Cuando falla alguna escritura o la traza de auditoría.
pub(crate) async fn apply(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    projection: &YearCloseProjection,
    actor: &AuditActor,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    for (enrollment_id, status) in &projection.resolutions {
        enrollments::ActiveModel {
            id: ActiveValue::Unchanged(*enrollment_id),
            status: ActiveValue::Set(*status),
            updated_at: ActiveValue::Set(now),
            ..Default::default()
        }
        .update(db)
        .await?;
    }
    audit::record(
        db,
        actor,
        &audit::AuditEvent::new(
            "school_years",
            school_year_id,
            action::ENROLLMENT_STATUS_RESOLVED,
        )
        .after(serde_json::json!({
            "promoted": projection.promoted,
            "repeating": projection.repeating,
            "graduated": projection.graduated,
            "unresolved": projection.total_unresolved,
        })),
    )
    .await?;
    Ok(())
}
