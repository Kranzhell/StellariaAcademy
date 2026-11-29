//! Matriz del libro de calificaciones (`GET /gradebook`).
//!
//! Devuelve en una sola respuesta la materia, el lapso, las evaluaciones
//! `published`/`closed`, las matrículas activas del curso, las notas vigentes y
//! los resultados de lapso, más las banderas de acceso (`via_homeroom_view`,
//! `can_write`).

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::EvaluationStatus, academic_terms, evaluations, people,
        school_years, student_evaluation_grades, students, subjects, term_subject_results,
    },
    services::{
        grading::{
            access::GradingAccess, load_course_subject_context, summaries::GradingIdentityLoader,
            term_results::list_reportable_enrollments,
        },
        teaching::teacher_scope::TeacherScope,
    },
    views::{
        academic_calendar::{regime_to_str, stage_to_str, status_to_str},
        enrollments::enrollment_status_to_str,
        grading::{
            EvaluationResponse, GradeResponse, GradebookCourseSubject, GradebookEnrollment,
            GradebookQuery, GradebookResponse, TermEvaluationSummary, TermResultResponse,
        },
    },
};

/// Devuelve la matriz del libro de calificaciones de una materia y lapso.
///
/// # Errors
///
/// `403` fuera de alcance; `404` si la materia de curso, el lapso o la materia
/// no existen; `400` si el lapso no pertenece al año del curso.
pub async fn get(
    ctx: &AppContext,
    query: &GradebookQuery,
    access: &GradingAccess,
    actor_scope: &TeacherScope,
) -> Result<GradebookResponse> {
    let context = load_course_subject_context(&ctx.db, query.course_subject_id).await?;
    access.ensure_read(&context.course_subject)?;
    let term = academic_terms::Entity::find_by_id(query.term_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Academic term was not found"))?;
    if term.school_year_id != context.course.school_year_id {
        return Err(errors::validation_error(
            "term_id does not belong to the course's school year",
        ));
    }
    // El course_subject puede pertenecer a un año cerrado cuyo catálogo ya se
    // retiró: se carga por ID sin filtrar deleted_at y se usa el snapshot.
    let subject = subjects::Entity::find_by_id(context.course_subject.subject_id)
        .one(&ctx.db)
        .await?
        .ok_or_else(|| errors::not_found_error("Subject was not found"))?;
    let school_year_status = school_years::Entity::find_by_id(context.course.school_year_id)
        .one(&ctx.db)
        .await?
        .map(|year| status_to_str(year.status).to_string())
        .unwrap_or_default();

    let via_homeroom_view = access.via_homeroom_view(&context.course_subject);
    let can_write =
        !access.is_read_only() && actor_scope.can_write_course_subject(context.course_subject.id);

    let evaluation_models =
        evaluations::Model::list_gradable_for_term(&ctx.db, context.course_subject.id, term.id)
            .await?;
    let evaluations_response: Vec<EvaluationResponse> = evaluation_models
        .iter()
        .map(|evaluation| {
            EvaluationResponse::from_parts(evaluation, Some(&context.course_subject), Some(&term))
        })
        .collect();
    // Los borradores no son calificables, pero la auditoría debe verlos como
    // columnas etiquetadas: una consulta adicional, nunca una por evaluación.
    let draft_models = evaluations::Entity::find()
        .filter(evaluations::Column::CourseSubjectId.eq(context.course_subject.id))
        .filter(evaluations::Column::TermId.eq(term.id))
        .filter(evaluations::Column::Status.eq(EvaluationStatus::Draft))
        .filter(evaluations::Column::DeletedAt.is_null())
        .all(&ctx.db)
        .await?;
    let draft_response: Vec<EvaluationResponse> = draft_models
        .iter()
        .map(|evaluation| {
            EvaluationResponse::from_parts(evaluation, Some(&context.course_subject), Some(&term))
        })
        .collect();

    let enrollments = list_reportable_enrollments(&ctx.db, context.course.id).await?;
    let student_ids = unique_ids(enrollments.iter().map(|enrollment| enrollment.student_id));
    let student_models = if student_ids.is_empty() {
        Vec::new()
    } else {
        students::Entity::find()
            .filter(students::Column::Id.is_in(student_ids))
            .filter(students::Column::DeletedAt.is_null())
            .all(&ctx.db)
            .await?
    };
    let person_ids = unique_ids(student_models.iter().map(|student| student.person_id));
    let person_models = if person_ids.is_empty() {
        Vec::new()
    } else {
        people::Entity::find()
            .filter(people::Column::Id.is_in(person_ids))
            .filter(people::Column::DeletedAt.is_null())
            .all(&ctx.db)
            .await?
    };
    let people_by_id: HashMap<Uuid, people::Model> = person_models
        .into_iter()
        .map(|person| (person.id, person))
        .collect();
    let students_by_id: HashMap<Uuid, students::Model> = student_models
        .into_iter()
        .map(|student| (student.id, student))
        .collect();

    let mut enrollments_response: Vec<GradebookEnrollment> = enrollments
        .iter()
        .map(|enrollment| {
            let student = students_by_id.get(&enrollment.student_id);
            let person = student.and_then(|student| people_by_id.get(&student.person_id));
            GradebookEnrollment {
                id: enrollment.id,
                student_id: enrollment.student_id,
                student_code: student.and_then(|student| student.student_code.clone()),
                first_names: person.map(|person| person.first_names.clone()),
                last_names: person.map(|person| person.last_names.clone()),
                status: enrollment_status_to_str(enrollment.status).to_string(),
            }
        })
        .collect();
    // Orden alfabético (apellidos, nombres) para el N.º de lista de la planilla.
    enrollments_response.sort_by(|left, right| {
        left.last_names
            .as_deref()
            .unwrap_or_default()
            .to_lowercase()
            .cmp(
                &right
                    .last_names
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase(),
            )
            .then_with(|| {
                left.first_names
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .cmp(
                        &right
                            .first_names
                            .as_deref()
                            .unwrap_or_default()
                            .to_lowercase(),
                    )
            })
            .then_with(|| left.id.cmp(&right.id))
    });

    let grade_models = student_evaluation_grades::Model::list_valid_for_term(
        &ctx.db,
        context.course_subject.id,
        term.id,
    )
    .await?;
    let identity = GradingIdentityLoader::load(
        &ctx.db,
        &context.course_subject,
        &context.level,
        enrollments.iter().map(|enrollment| enrollment.id),
    )
    .await?;
    let grades_response: Vec<GradeResponse> = grade_models
        .iter()
        .map(|(grade, evaluation)| {
            let mut response =
                GradeResponse::from_parts(grade, Some(evaluation), via_homeroom_view);
            response.attach_identity(identity.student(grade.enrollment_id), identity.context());
            response.term = Some(TermEvaluationSummary::from(&term));
            response
        })
        .collect();

    let term_results =
        term_subject_results::Model::list_for_term(&ctx.db, context.course_subject.id, term.id)
            .await?;
    let term_results_response: Vec<TermResultResponse> = term_results
        .iter()
        .map(|result| {
            let mut response =
                TermResultResponse::from_parts(result, Some(&term), via_homeroom_view);
            response.attach_identity(identity.student(result.enrollment_id), identity.context());
            response
        })
        .collect();

    Ok(GradebookResponse {
        course_subject: GradebookCourseSubject {
            id: context.course_subject.id,
            course_id: context.course.id,
            subject_id: context.course_subject.subject_id,
            course_section: context.course.section.clone(),
            subject_name: context.course_subject.display_name(&subject),
            course_stage: stage_to_str(context.level.stage).to_string(),
            grading_regime: regime_to_str(context.level.grading_regime).to_string(),
        },
        term: TermEvaluationSummary::from(&term),
        evaluations: evaluations_response,
        draft_evaluations: draft_response,
        enrollments: enrollments_response,
        grades: grades_response,
        term_results: term_results_response,
        via_homeroom_view,
        can_write,
        school_year_status,
    })
}

fn unique_ids(iter: impl Iterator<Item = Uuid>) -> Vec<Uuid> {
    iter.collect::<HashSet<_>>().into_iter().collect()
}
