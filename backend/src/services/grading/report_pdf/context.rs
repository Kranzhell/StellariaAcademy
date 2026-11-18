//! Contratos de datos del boletín PDF.
//!
//! Un único contexto alimenta la plantilla Typst tanto para el boletín
//! individual como para el lote de una sección. Los textos institucionales y
//! la escala viven en la plantilla; aquí solo se resuelven datos del dominio.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AnnualResultStatus, DescriptiveProgressType, GradingRegimeType, QualitativeEbra,
        },
        academic_terms, annual_subject_results, course_subjects, courses, employees, enrollments,
        people, school_years, student_evaluation_grades, students, term_subject_results,
    },
    services::{
        grading::report_card::{collect_primary_ebra_scores, integral_letter_from_ebra_scores},
        school_profile::CachedSchoolProfile,
    },
};

/// Membrete configurable que la plantilla pinta en cada boletín.
#[derive(Debug, Clone, Serialize)]
pub struct InstitutionContext {
    pub country_header: String,
    pub school_name: Option<String>,
    pub ministry_header: String,
    pub tax_id: Option<String>,
    pub dea_code: Option<String>,
    pub location: Option<String>,
    pub has_logo: bool,
    /// Ruta virtual del logo en el `World` Typst, vacía si no hay logo.
    pub logo_path: String,
}

impl From<&CachedSchoolProfile> for InstitutionContext {
    fn from(profile: &CachedSchoolProfile) -> Self {
        Self {
            country_header: profile.country_header.clone(),
            school_name: profile.school_name.clone(),
            ministry_header: profile.ministry_header.clone(),
            tax_id: profile.tax_id.clone(),
            dea_code: profile.dea_code.clone(),
            location: profile.location.clone(),
            has_logo: profile.has_logo(),
            logo_path: profile
                .logo
                .as_ref()
                .map_or_else(String::new, |logo| logo.path.to_owned()),
        }
    }
}

/// Documento completo que consume `boletin.typ`.
#[derive(Debug, Serialize)]
pub struct PdfData {
    /// Fecha del reporte en `dd/mm/yyyy`.
    pub date: String,
    pub institution: InstitutionContext,
    /// Un elemento por estudiante; la plantilla los separa con `pagebreak`.
    pub reports: Vec<ReportContext>,
}

/// Boletín de un estudiante.
#[derive(Debug, Serialize)]
pub struct ReportContext {
    /// `"parcial"` (Momento 1/2) o `"final"` (Momento 3).
    pub kind: &'static str,
    pub student_name: String,
    pub student_document: String,
    pub school_year: String,
    pub grade: String,
    pub section: String,
    pub moment: String,
    pub month_start: String,
    pub month_end: String,
    pub teacher_name: String,
    pub teacher_document: String,
    pub director_name: String,
    pub director_document: String,
    /// Literal final en Primaria, "Promovido(a)" en Preescolar; `"—"` si falta.
    pub final_value: String,
    /// Código escolar, usado para el nombre de archivo del boletín individual.
    pub student_code: String,
    /// Número de lapso (1, 2 o 3), usado para el nombre de archivo.
    pub term_number: i16,
    /// `""`, `"compact"` o `"strong"` según el número de materias.
    pub compact: &'static str,
    pub subjects: Vec<SubjectContext>,
}

/// Bloque de una materia, ordenado por `report_card_order` y nombre.
#[derive(Debug, Serialize)]
pub struct SubjectContext {
    pub name: String,
    pub indicators: Vec<IndicatorContext>,
    /// Solo Preescolar: observación del lapso.
    pub observation: Option<String>,
}

/// Fila de la tabla "Competencias / Proceso".
#[derive(Debug, Serialize)]
pub struct IndicatorContext {
    pub label: String,
    pub value: String,
}

/// Datos compartidos por todos los boletines de un mismo curso y lapso.
struct ReportBase {
    course: courses::Model,
    level: crate::models::_entities::academic_levels::Model,
    school_year: school_years::Model,
    term: academic_terms::Model,
    teacher_name: String,
    teacher_document: String,
    director_name: String,
    director_document: String,
    course_subjects: Vec<course_subjects::Model>,
    subjects: Vec<crate::models::_entities::subjects::Model>,
}

/// Construye el boletín de una matrícula.
///
/// # Errors
///
/// `409 high_school_stage_disabled` para Bachillerato; `404` si no existen la
/// matrícula, el curso o el lapso; error de BD en cualquier consulta.
pub async fn for_enrollment(
    ctx: &AppContext,
    enrollment_id: Uuid,
    term_id: Uuid,
    today: NaiveDate,
    institution: &InstitutionContext,
) -> Result<PdfData> {
    let enrollment = enrollments::Model::find_live_by_id(&ctx.db, enrollment_id).await?;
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

    let base = build_base(&ctx.db, enrollment.course_id, term_id).await?;
    let report = build_report(&ctx.db, &base, &enrollment, &person).await?;
    Ok(PdfData {
        date: date_string(today),
        institution: institution.clone(),
        reports: vec![report],
    })
}

/// Construye el lote completo de una sección, ordenado por apellidos y nombres.
///
/// # Errors
///
/// `409 course_no_active_enrollments` si la sección no tiene matrículas activas;
/// el resto de errores igual que [`for_enrollment`]. Falla en cuanto un registro
/// no se puede construir: nunca se entregan boletines incompletos.
pub async fn for_course(
    ctx: &AppContext,
    course_id: Uuid,
    term_id: Uuid,
    today: NaiveDate,
    institution: &InstitutionContext,
) -> Result<PdfData> {
    let base = build_base(&ctx.db, course_id, term_id).await?;
    let members =
        enrollments::Model::list_active_for_course_with_student(&ctx.db, course_id).await?;
    if members.is_empty() {
        return Err(errors::course_no_active_enrollments());
    }
    let mut reports = Vec::with_capacity(members.len());
    for (enrollment, _student, person) in &members {
        reports.push(build_report(&ctx.db, &base, enrollment, person).await?);
    }
    Ok(PdfData {
        date: date_string(today),
        institution: institution.clone(),
        reports,
    })
}

async fn build_base(
    db: &sea_orm::DatabaseConnection,
    course_id: Uuid,
    term_id: Uuid,
) -> Result<ReportBase> {
    let (course, level) = courses::Model::find_active_with_level(db, course_id).await?;
    // Etapa 6: el boleta de Bachillerato tiene un formato distinto y la etapa
    // sigue apagada. No se genera ni siquiera de forma best-effort.
    if level.grading_regime == GradingRegimeType::Quantitative120 {
        return Err(errors::high_school_stage_disabled());
    }
    let school_year = school_years::Model::find_by_uuid(db, course.school_year_id).await?;
    let term = academic_terms::Model::find_in_year(db, course.school_year_id, term_id).await?;

    let (teacher_name, teacher_document) = match course.homeroom_teacher_id {
        Some(employee_id) => match employees::Model::find_active_with_person(db, employee_id).await
        {
            Ok((_, person)) => (
                full_name(&person),
                document(&person).unwrap_or_else(|| "N/A".to_owned()),
            ),
            Err(_) => ("No asignado".to_owned(), "N/A".to_owned()),
        },
        None => ("No asignado".to_owned(), "N/A".to_owned()),
    };

    let (director_name, director_document) = match employees::Model::find_active_director(db)
        .await?
    {
        Some(director) => match employees::Model::find_active_with_person(db, director.id).await {
            Ok((_, person)) => (
                full_name(&person),
                document(&person).unwrap_or_else(|| "N/A".to_owned()),
            ),
            Err(_) => ("N/A".to_owned(), "N/A".to_owned()),
        },
        None => ("N/A".to_owned(), "N/A".to_owned()),
    };

    let pairs = course_subjects::Model::list_active_for_course(db, course_id).await?;
    let mut subjects: Vec<crate::models::_entities::subjects::Model> =
        pairs.iter().map(|(_, subject)| subject.clone()).collect();
    subjects.sort_by(|left, right| left.name.cmp(&right.name));
    let order_by_name: HashMap<Uuid, usize> = subjects
        .iter()
        .enumerate()
        .map(|(index, subject)| (subject.id, index))
        .collect();
    let mut course_subjects: Vec<course_subjects::Model> = pairs
        .into_iter()
        .map(|(course_subject, _)| course_subject)
        .collect();
    course_subjects.sort_by_key(|course_subject| {
        let by_order = course_subject.report_card_order.unwrap_or(i32::MAX);
        let by_name = order_by_name
            .get(&course_subject.subject_id)
            .copied()
            .unwrap_or(0);
        (by_order, by_name as i32)
    });
    let subjects: Vec<crate::models::_entities::subjects::Model> = course_subjects
        .iter()
        .filter_map(|course_subject| {
            subjects
                .iter()
                .find(|subject| subject.id == course_subject.subject_id)
                .cloned()
        })
        .collect();

    Ok(ReportBase {
        course,
        level,
        school_year,
        term,
        teacher_name,
        teacher_document,
        director_name,
        director_document,
        course_subjects,
        subjects,
    })
}

async fn build_report(
    db: &impl ConnectionTrait,
    base: &ReportBase,
    enrollment: &enrollments::Model,
    person: &people::Model,
) -> Result<ReportContext> {
    let is_final = base.term.term_number == 3;
    let primary = base.level.grading_regime == GradingRegimeType::QualitativePrimary;

    let term_results = term_subject_results::Model::list_for_enrollment(db, enrollment.id).await?;
    let observations: HashMap<Uuid, String> = term_results
        .into_iter()
        .filter(|result| result.term_id == base.term.id)
        .filter_map(|result| {
            result
                .descriptive_summary
                .map(|summary| (result.course_subject_id, summary))
        })
        .collect();

    let mut subject_contexts = Vec::with_capacity(base.course_subjects.len());
    for (course_subject, subject) in base.course_subjects.iter().zip(base.subjects.iter()) {
        let grades = student_evaluation_grades::Model::list_valid_for_term(
            db,
            course_subject.id,
            base.term.id,
        )
        .await?;
        let mut indicators: Vec<(i32, IndicatorContext)> = grades
            .into_iter()
            .filter(|(grade, _)| grade.enrollment_id == enrollment.id)
            .map(|(grade, evaluation)| {
                let label = evaluation
                    .description
                    .clone()
                    .unwrap_or_else(|| evaluation.title.clone());
                let value = if primary {
                    grade
                        .qualitative_ebra
                        .map(ebra_word)
                        .unwrap_or_else(|| "—".to_owned())
                } else {
                    grade
                        .descriptive_progress
                        .map(progress_word)
                        .unwrap_or_else(|| "—".to_owned())
                };
                (
                    evaluation.evaluation_number,
                    IndicatorContext { label, value },
                )
            })
            .collect();
        indicators.sort_by_key(|(number, _)| *number);
        subject_contexts.push(SubjectContext {
            name: subject.name.clone(),
            indicators: indicators
                .into_iter()
                .map(|(_, indicator)| indicator)
                .collect(),
            observation: if primary {
                None
            } else {
                Some(
                    observations
                        .get(&course_subject.id)
                        .cloned()
                        .unwrap_or_else(|| "—".to_owned()),
                )
            },
        });
    }

    let final_value = if is_final {
        if primary {
            let course_subject_models = base.course_subjects.clone();
            let scores =
                collect_primary_ebra_scores(db, enrollment.id, &course_subject_models).await?;
            integral_letter_from_ebra_scores(&scores).unwrap_or_else(|| "—".to_owned())
        } else {
            preschool_promotion(db, enrollment.id, &base.course_subjects).await?
        }
    } else {
        String::new()
    };

    let student_code = enrollment_student_code(db, enrollment)
        .await
        .unwrap_or_else(|| "N/A".to_owned());
    let student_document = document(person).unwrap_or_else(|| student_code.clone());

    let count = subject_contexts.len();
    let compact = if count >= 10 {
        "strong"
    } else if count >= 7 {
        "compact"
    } else {
        ""
    };

    Ok(ReportContext {
        kind: if is_final { "final" } else { "parcial" },
        student_name: full_name(person),
        student_document,
        school_year: base.school_year.name.clone(),
        grade: base.level.name.clone(),
        section: base.course.section.clone(),
        moment: moment_label(base.term.term_number),
        month_start: month_es(base.term.start_date.month()),
        month_end: month_es(base.term.end_date.month()),
        teacher_name: base.teacher_name.clone(),
        teacher_document: base.teacher_document.clone(),
        director_name: base.director_name.clone(),
        director_document: base.director_document.clone(),
        final_value,
        student_code,
        term_number: base.term.term_number,
        compact,
        subjects: subject_contexts,
    })
}

/// CE/CI del estudiante: documento de identidad y, si no lo hay, código escolar.
async fn enrollment_student_code(
    db: &impl ConnectionTrait,
    enrollment: &enrollments::Model,
) -> Option<String> {
    students::Entity::find_by_id(enrollment.student_id)
        .one(db)
        .await
        .ok()
        .flatten()
        .and_then(|student| student.student_code)
}

async fn preschool_promotion(
    db: &impl ConnectionTrait,
    enrollment_id: Uuid,
    course_subjects: &[course_subjects::Model],
) -> Result<String> {
    let annuals = annual_subject_results::Model::list_for_enrollment(db, enrollment_id).await?;
    let promoted = course_subjects.iter().all(|course_subject| {
        annuals.iter().any(|annual| {
            annual.course_subject_id == course_subject.id
                && annual.status == AnnualResultStatus::Promoted
        })
    });
    Ok(if promoted && !course_subjects.is_empty() {
        "Promovido(a)".to_owned()
    } else {
        "—".to_owned()
    })
}

fn full_name(person: &people::Model) -> String {
    format!("{} {}", person.first_names, person.last_names)
}

fn document(person: &people::Model) -> Option<String> {
    person.document_number.clone()
}

fn date_string(date: NaiveDate) -> String {
    format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
}

fn moment_label(number: i16) -> String {
    match number {
        1 => "Primer Momento".to_owned(),
        2 => "Segundo Momento".to_owned(),
        _ => "Tercer Momento - Reporte Final".to_owned(),
    }
}

fn month_es(month: u32) -> String {
    const MONTHS: [&str; 12] = [
        "Enero",
        "Febrero",
        "Marzo",
        "Abril",
        "Mayo",
        "Junio",
        "Julio",
        "Agosto",
        "Septiembre",
        "Octubre",
        "Noviembre",
        "Diciembre",
    ];
    MONTHS
        .get(usize::try_from(month).unwrap_or(0).saturating_sub(1))
        .copied()
        .unwrap_or("N/A")
        .to_owned()
}

fn ebra_word(letter: QualitativeEbra) -> String {
    match letter {
        QualitativeEbra::E => "Excelente",
        QualitativeEbra::B => "Bien",
        QualitativeEbra::R => "Regular",
        QualitativeEbra::A => "Aceptable",
    }
    .to_owned()
}

fn progress_word(progress: DescriptiveProgressType) -> String {
    match progress {
        DescriptiveProgressType::Initiated => "Iniciado",
        DescriptiveProgressType::InProgress => "En proceso",
        DescriptiveProgressType::Consolidated => "Consolidado",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;

    use super::*;
    use crate::services::school_profile::LogoAsset;

    #[test]
    fn institution_context_reflects_the_cached_profile() {
        let profile = CachedSchoolProfile {
            country_header: "País".to_owned(),
            school_name: Some("Escuela Demo".to_owned()),
            ministry_header: "Ministerio".to_owned(),
            tax_id: Some("J-1".to_owned()),
            dea_code: None,
            location: None,
            logo: Some(LogoAsset {
                path: "/logo.png",
                bytes: Arc::from(&[1_u8, 2, 3][..]),
            }),
            updated_at: Utc::now().into(),
        };
        let institution = InstitutionContext::from(&profile);
        assert_eq!(institution.school_name.as_deref(), Some("Escuela Demo"));
        assert!(institution.has_logo);
        assert_eq!(institution.logo_path, "/logo.png");
        assert!(institution.dea_code.is_none());
    }
}
