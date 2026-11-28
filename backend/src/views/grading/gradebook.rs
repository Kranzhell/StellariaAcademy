//! Contrato de `GET /api/v1/gradebook`: matriz del libro de calificaciones.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::views::grading::{
    EvaluationResponse, GradeResponse, TermEvaluationSummary, TermResultResponse,
};

#[derive(Debug, Serialize)]
pub struct GradebookCourseSubject {
    pub id: Uuid,
    pub course_id: Uuid,
    pub subject_id: Uuid,
    pub course_section: String,
    pub subject_name: String,
    pub course_stage: String,
    pub grading_regime: String,
}

#[derive(Debug, Serialize)]
pub struct GradebookEnrollment {
    pub id: Uuid,
    pub student_id: Uuid,
    pub student_code: Option<String>,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct GradebookResponse {
    pub course_subject: GradebookCourseSubject,
    pub term: TermEvaluationSummary,
    pub evaluations: Vec<EvaluationResponse>,
    /// Evaluaciones en borrador del lapso: no son calificables, pero se
    /// muestran como columnas en modo auditoría para ver qué falta publicar.
    pub draft_evaluations: Vec<EvaluationResponse>,
    pub enrollments: Vec<GradebookEnrollment>,
    pub grades: Vec<GradeResponse>,
    pub term_results: Vec<TermResultResponse>,
    pub via_homeroom_view: bool,
    /// `false` para la guía, `administrative` y directivos sin asignación
    /// activa en la materia; el frontend deshabilita la edición por celda.
    pub can_write: bool,
    /// Estado del año del curso (`planned`/`active`/`closed`). Con `closed`,
    /// la SPA deshabilita la escritura y muestra un aviso (ADR-0025).
    pub school_year_status: String,
}

/// Query string de `GET /api/v1/gradebook`.
#[derive(Debug, Deserialize)]
pub struct GradebookQuery {
    pub course_subject_id: Uuid,
    pub term_id: Uuid,
}
