//! Boletín final integral por matrícula.
//!
//! - **Bachillerato:** una fila por materia con sus 3 lapsos y su definitiva
//!   anual (`CEIL` o reparación), más el promedio general de las definitivas.
//! - **Primaria:** además de las filas, el literal integral del grado (`A`–`E`)
//!   consolidando las notas válidas de todas las materias activas del curso a lo
//!   largo de los 3 lapsos. Exige que todas las materias tengan sus 3 lapsos
//!   cerrados (`409 report_card_incomplete`).
//! - **Preescolar:** las filas con los resúmenes descriptivos de cada lapso y la
//!   promoción anual.
//!
//! El boletín solo lo lee `director`/`coordinator`/`administrative` o el
//! Docente Guía / Profesor Guía del curso. Un docente con asignación en una
//! materia ajena no ve el boletín completo (`403`).

use std::collections::HashMap;

use loco_rs::prelude::*;
use rust_decimal::Decimal;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::GradingRegimeType, academic_terms, annual_subject_results,
        course_subjects, courses, enrollments, people, student_evaluation_grades, students,
        term_subject_results,
    },
    services::grading::{
        access::GradingAccess,
        calc::{ebra_rank, final_letter_from_score, simple_average},
    },
    views::grading::{
        AnnualResultSummary, ReportCardCourseSummary, ReportCardResponse, ReportCardStudentSummary,
        ReportCardSubject, TermEvaluationSummary, final_letter_to_str, term_result_summary,
    },
};

/// Consolida las notas EBRA válidas de un alumno en un curso a lo largo de los
/// 3 lapsos. Es la base del literal integral, compartida por el boletín JSON y
/// el PDF del 3.er Momento: ninguno exige resultados anuales precalculados.
///
/// # Errors
///
/// Cuando falla alguna consulta de notas.
pub async fn collect_primary_ebra_scores(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_subjects: &[course_subjects::Model],
) -> Result<Vec<Decimal>> {
    let mut scores = Vec::new();
    for course_subject in course_subjects {
        let grades =
            student_evaluation_grades::Model::list_valid_for_course_subject(db, course_subject.id)
                .await?;
        scores.extend(
            grades
                .into_iter()
                .filter(|(grade, _)| grade.enrollment_id == enrollment_id)
                .filter_map(|(grade, _)| grade.qualitative_ebra)
                .map(|letter| Decimal::from(ebra_rank(letter))),
        );
    }
    Ok(scores)
}

/// Traduce las notas EBRA al literal integral `A`–`E` con la escala de
/// `calc.rs` (E=4, B=3, R=2, A=1; umbrales 3.50/2.75/2.00/1.25).
#[must_use]
pub fn integral_letter_from_ebra_scores(scores: &[Decimal]) -> Option<String> {
    simple_average(scores)
        .map(final_letter_from_score)
        .map(|letter| final_letter_to_str(letter).to_string())
}

/// Devuelve el boletín final integral de una matrícula.
///
/// # Errors
///
/// `403` si el docente no es guía del curso; `404` si la matrícula, el curso, el
/// estudiante o la persona no existen; `409 report_card_incomplete` si Primaria
/// no tiene los 3 lapsos de todas las materias o no hay indicadores válidos.
pub async fn get(
    ctx: &AppContext,
    enrollment_id: Uuid,
    access: &GradingAccess,
) -> Result<ReportCardResponse> {
    let enrollment = enrollments::Model::find_live_by_id(&ctx.db, enrollment_id).await?;
    let (course, level) =
        courses::Model::find_active_with_level(&ctx.db, enrollment.course_id).await?;
    if access.is_teacher() && !access.is_homeroom_of(course.id) {
        return Err(errors::forbidden());
    }
    let via_homeroom_view = access.is_teacher();

    let student = students::Entity::find_by_id(enrollment.student_id)
        .filter(students::Column::DeletedAt.is_null())
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Student was not found"))?;
    let person = people::Entity::find_by_id(student.person_id)
        .filter(people::Column::DeletedAt.is_null())
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Person was not found"))?;

    let terms = academic_terms::Entity::find()
        .filter(academic_terms::Column::SchoolYearId.eq(course.school_year_id))
        .order_by_asc(academic_terms::Column::TermNumber)
        .all(&ctx.db)
        .await?;
    let course_subjects_list =
        course_subjects::Model::list_active_for_course(&ctx.db, course.id).await?;
    let term_results =
        term_subject_results::Model::list_for_enrollment(&ctx.db, enrollment_id).await?;
    let annuals =
        annual_subject_results::Model::list_for_enrollment(&ctx.db, enrollment_id).await?;

    let mut results_by_subject: HashMap<Uuid, Vec<&term_subject_results::Model>> = HashMap::new();
    for result in &term_results {
        results_by_subject
            .entry(result.course_subject_id)
            .or_default()
            .push(result);
    }
    let annual_by_subject: HashMap<Uuid, &annual_subject_results::Model> = annuals
        .iter()
        .map(|annual| (annual.course_subject_id, annual))
        .collect();

    let mut subjects = Vec::with_capacity(course_subjects_list.len());
    let mut all_terms_complete = terms.len() == 3;

    for (course_subject, subject) in &course_subjects_list {
        let mut rows = Vec::with_capacity(terms.len());
        for term in &terms {
            let result = results_by_subject
                .get(&course_subject.id)
                .and_then(|results| results.iter().find(|result| result.term_id == term.id));
            match result {
                Some(result) => rows.push(term_result_summary(term, result)),
                None => all_terms_complete = false,
            }
        }

        subjects.push(ReportCardSubject {
            course_subject_id: course_subject.id,
            subject_id: course_subject.subject_id,
            subject_name: subject.name.clone(),
            report_card_order: course_subject.report_card_order,
            term_results: rows,
            annual_result: annual_by_subject
                .get(&course_subject.id)
                .map(|annual| AnnualResultSummary::from(*annual)),
        });
    }

    let mut integral_letter = None;
    let mut general_average = None;
    match level.grading_regime {
        GradingRegimeType::QualitativePrimary => {
            let course_subject_models: Vec<course_subjects::Model> = course_subjects_list
                .iter()
                .map(|(course_subject, _)| course_subject.clone())
                .collect();
            let primary_scores =
                collect_primary_ebra_scores(&ctx.db, enrollment_id, &course_subject_models).await?;
            if !all_terms_complete || subjects.is_empty() || primary_scores.is_empty() {
                return Err(errors::business_conflict(
                    "report_card_incomplete",
                    "Every subject must have its three terms closed before issuing the integral report card",
                ));
            }
            integral_letter = integral_letter_from_ebra_scores(&primary_scores);
        }
        GradingRegimeType::Quantitative120 => {
            let finals: Vec<Decimal> = annuals
                .iter()
                .filter_map(|annual| annual.final_grade.map(Decimal::from))
                .collect();
            general_average = simple_average(&finals).map(crate::views::grading::decimal_string);
        }
        GradingRegimeType::Descriptive => {}
    }

    Ok(ReportCardResponse {
        enrollment_id,
        student: ReportCardStudentSummary::from_parts(&student, &person),
        course: ReportCardCourseSummary::from_parts(&course, &level),
        terms: terms.iter().map(TermEvaluationSummary::from).collect(),
        subjects,
        integral_letter,
        general_average,
        via_homeroom_view,
    })
}
