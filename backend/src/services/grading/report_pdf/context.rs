//! Contratos de datos del boletín PDF.
//!
//! Un único contexto alimenta la plantilla Typst tanto para el boletín
//! individual como para el lote de una sección. Los textos institucionales y
//! la escala viven en la plantilla; aquí solo se resuelven datos del dominio.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use loco_rs::prelude::*;
use rust_decimal::Decimal;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AnnualResultStatus, DescriptiveProgressType, EvaluationStatus, GradingRegimeType,
            QualitativeEbra,
        },
        academic_terms, annual_subject_results, course_subjects, courses, employees, enrollments,
        evaluations, people, school_years, student_evaluation_grades, students,
        term_subject_results,
    },
    services::{
        grading::{calc::ebra_rank, report_card::integral_letter_from_ebra_scores},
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
#[derive(Debug, Clone, Serialize)]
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

/// Matrícula con el estudiante y la persona ya resueltos por el join.
type Member<'a> = (
    &'a enrollments::Model,
    &'a students::Model,
    &'a people::Model,
);

/// Datos del bloque precargados en un número fijo de consultas. El armado de
/// cada boletín es solo búsqueda en memoria: no hay consultas dentro del bucle.
/// El boletín individual usa exactamente el mismo camino con un solo miembro.
struct BatchData {
    indicators: HashMap<(Uuid, Uuid), Vec<(i32, IndicatorContext)>>,
    observations: HashMap<(Uuid, Uuid), String>,
    /// Notas EBRA válidas de los 3 lapsos, solo para el literal integral.
    scores: HashMap<(Uuid, Uuid), Vec<Decimal>>,
    final_values: HashMap<Uuid, String>,
}

impl BatchData {
    /// Precarga notas, observaciones y definitivas **solo** de las matrículas
    /// del bloque (≤ `MAX_BATCH_REPORT_CARDS`), nunca del curso completo.
    ///
    /// # Errors
    ///
    /// Cuando falla alguna de las consultas de precarga.
    async fn load(
        db: &impl ConnectionTrait,
        base: &ReportBase,
        members: &[Member<'_>],
    ) -> Result<Self> {
        let mut data = Self {
            indicators: HashMap::new(),
            observations: HashMap::new(),
            scores: HashMap::new(),
            final_values: HashMap::new(),
        };
        if members.is_empty() {
            return Ok(data);
        }
        let enrollment_ids: Vec<Uuid> = members
            .iter()
            .map(|(enrollment, _, _)| enrollment.id)
            .collect();
        let course_subject_ids: Vec<Uuid> =
            base.course_subjects.iter().map(|item| item.id).collect();
        let primary = base.level.grading_regime == GradingRegimeType::QualitativePrimary;
        let is_final = base.term.term_number == 3;

        let rows = student_evaluation_grades::Entity::find()
            .filter(student_evaluation_grades::Column::EnrollmentId.is_in(enrollment_ids.clone()))
            .filter(
                student_evaluation_grades::Column::CourseSubjectId
                    .is_in(course_subject_ids.clone()),
            )
            .filter(student_evaluation_grades::Column::VoidedAt.is_null())
            .find_also_related(evaluations::Entity)
            .filter(evaluations::Column::DeletedAt.is_null())
            .filter(
                evaluations::Column::Status
                    .is_in([EvaluationStatus::Published, EvaluationStatus::Closed]),
            )
            .all(db)
            .await?;
        for (grade, related) in rows {
            let Some(evaluation) = related else { continue };
            if is_final
                && primary
                && let Some(letter) = grade.qualitative_ebra
            {
                data.scores
                    .entry((grade.enrollment_id, grade.course_subject_id))
                    .or_default()
                    .push(Decimal::from(ebra_rank(letter)));
            }
            if evaluation.term_id != base.term.id {
                continue;
            }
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
            data.indicators
                .entry((grade.enrollment_id, grade.course_subject_id))
                .or_default()
                .push((
                    evaluation.evaluation_number,
                    IndicatorContext { label, value },
                ));
        }
        for indicators in data.indicators.values_mut() {
            indicators.sort_by_key(|(number, _)| *number);
        }

        let results = term_subject_results::Entity::find()
            .filter(term_subject_results::Column::EnrollmentId.is_in(enrollment_ids.clone()))
            .filter(term_subject_results::Column::CourseSubjectId.is_in(course_subject_ids.clone()))
            .filter(term_subject_results::Column::TermId.eq(base.term.id))
            .all(db)
            .await?;
        for result in results {
            if let Some(summary) = result.descriptive_summary {
                data.observations
                    .insert((result.enrollment_id, result.course_subject_id), summary);
            }
        }

        if is_final {
            if primary {
                for (enrollment, _, _) in members {
                    let scores: Vec<Decimal> = base
                        .course_subjects
                        .iter()
                        .flat_map(|item| {
                            data.scores
                                .get(&(enrollment.id, item.id))
                                .cloned()
                                .unwrap_or_default()
                        })
                        .collect();
                    let value =
                        integral_letter_from_ebra_scores(&scores).unwrap_or_else(|| "—".to_owned());
                    data.final_values.insert(enrollment.id, value);
                }
            } else {
                let annuals = annual_subject_results::Entity::find()
                    .filter(
                        annual_subject_results::Column::EnrollmentId.is_in(enrollment_ids.clone()),
                    )
                    .filter(
                        annual_subject_results::Column::CourseSubjectId
                            .is_in(course_subject_ids.clone()),
                    )
                    .all(db)
                    .await?;
                let promoted: HashSet<(Uuid, Uuid)> = annuals
                    .into_iter()
                    .filter(|annual| annual.status == AnnualResultStatus::Promoted)
                    .map(|annual| (annual.enrollment_id, annual.course_subject_id))
                    .collect();
                for (enrollment, _, _) in members {
                    let approved = !base.course_subjects.is_empty()
                        && base
                            .course_subjects
                            .iter()
                            .all(|item| promoted.contains(&(enrollment.id, item.id)));
                    data.final_values.insert(
                        enrollment.id,
                        if approved {
                            "Promovido(a)".to_owned()
                        } else {
                            "—".to_owned()
                        },
                    );
                }
            }
        }
        Ok(data)
    }
}

/// Construye el boletín de una matrícula.
///
/// # Errors
///
/// `404` si no existen la matrícula, el curso o el lapso; error de BD en
/// cualquier consulta.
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
    let members = [(&enrollment, &student, &person)];
    let batch = BatchData::load(&ctx.db, &base, &members).await?;
    let report = assemble_report(&base, &enrollment, &student, &person, &batch);
    Ok(PdfData {
        date: date_string(today),
        institution: institution.clone(),
        reports: vec![report],
    })
}

/// Construye el lote de una sección, ordenado por apellidos, nombres y `id`.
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
    range: &super::BatchRange,
) -> Result<PdfData> {
    let base = build_base(&ctx.db, course_id, term_id).await?;
    let members = enrollments::Model::list_reportable_for_course_with_student(
        &ctx.db,
        course_id,
        range.offset,
        range.limit,
    )
    .await?;
    if members.is_empty() {
        return Err(errors::course_no_active_enrollments());
    }
    let batch = BatchData::load(
        &ctx.db,
        &base,
        &members
            .iter()
            .map(|(enrollment, student, person)| (enrollment, student, person))
            .collect::<Vec<_>>(),
    )
    .await?;
    let mut reports = Vec::with_capacity(members.len());
    for (enrollment, student, person) in &members {
        reports.push(assemble_report(&base, enrollment, student, person, &batch));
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

/// Ensambla un `ReportContext` a partir de los datos precargados. Sin acceso a
/// BD: el boletín individual y el lote comparten esta función, por lo que el
/// resultado es idéntico por construcción.
fn assemble_report(
    base: &ReportBase,
    enrollment: &enrollments::Model,
    student: &students::Model,
    person: &people::Model,
    batch: &BatchData,
) -> ReportContext {
    let is_final = base.term.term_number == 3;
    let primary = base.level.grading_regime == GradingRegimeType::QualitativePrimary;

    let mut subject_contexts = Vec::with_capacity(base.course_subjects.len());
    for (course_subject, subject) in base.course_subjects.iter().zip(base.subjects.iter()) {
        let key = (enrollment.id, course_subject.id);
        let indicators = batch
            .indicators
            .get(&key)
            .into_iter()
            .flatten()
            .map(|(_, indicator)| indicator.clone())
            .collect();
        subject_contexts.push(SubjectContext {
            // Solo se cambia el texto inyectado; `boletin.typ` no se toca.
            name: course_subject.display_name(subject),
            indicators,
            observation: if primary {
                None
            } else {
                Some(
                    batch
                        .observations
                        .get(&key)
                        .cloned()
                        .unwrap_or_else(|| "—".to_owned()),
                )
            },
        });
    }

    let final_value = if is_final {
        batch
            .final_values
            .get(&enrollment.id)
            .cloned()
            .unwrap_or_else(|| "—".to_owned())
    } else {
        String::new()
    };

    let student_code = student
        .student_code
        .clone()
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

    ReportContext {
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
    }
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
