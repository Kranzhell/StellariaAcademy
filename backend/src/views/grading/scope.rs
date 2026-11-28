//! Contrato de `GET /api/v1/my-scope`: alcance del home de calificaciones.

use serde::Serialize;
use uuid::Uuid;

use crate::views::grading::TermEvaluationSummary;

#[derive(Debug, Serialize)]
pub struct MyScopeCourseSubject {
    pub id: Uuid,
    pub course_id: Uuid,
    pub course_section: String,
    /// Nombre del nivel (`4.to Grado`) para rotular curso sin recurrir a otro
    /// endpoint; `None` si el nivel ya no existe.
    pub level_name: Option<String>,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub course_stage: String,
    pub grading_regime: String,
    /// Habilita la edición por celda del gradebook. La guía y los roles
    /// administrativos sin asignación activa reciben `false`.
    pub can_write: bool,
    /// Estado del año del curso, para deshabilitar la escritura en años
    /// cerrados sin esperar un `409` (ADR-0025).
    pub school_year_status: String,
    pub available_terms: Vec<TermEvaluationSummary>,
}

#[derive(Debug, Serialize)]
pub struct MyScopeResponse {
    pub stages: Vec<String>,
    pub course_subjects: Vec<MyScopeCourseSubject>,
    /// `true` cuando el docente es Docente Guía de algún curso del año activo;
    /// permite al Shell distinguir al guía del especialista. Los roles globales
    /// y los docentes sin sección guiada reciben `false`.
    pub is_homeroom: bool,
}
