//! Contrato de `GET /api/v1/grading/audit-summary`.
//!
//! Resumen agregado de una sección por materia para los roles de oficina. No
//! expone notas individuales: solo cifras de carga, borradores y resultados
//! consolidados, con el nombre del docente responsable para poder avisarle.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Filtros de la auditoría: año escolar y lapso.
#[derive(Debug, Deserialize)]
pub struct AuditSummaryQuery {
    pub school_year_id: Uuid,
    pub term_id: Uuid,
}

/// Identidad legible del lapso auditado.
#[derive(Debug, Serialize)]
pub struct AuditTermSummary {
    pub id: Uuid,
    pub term_number: i32,
    pub name: Option<String>,
    pub is_open: bool,
    pub force_open: bool,
}

/// Indicadores globales del lapso, calculados en servidor.
#[derive(Debug, Serialize)]
pub struct AuditKpis {
    pub courses_total: usize,
    pub courses_ready: usize,
    pub courses_with_pending: usize,
    pub draft_evaluations: usize,
}

/// Estado agregado de una materia de curso.
#[derive(Debug, Serialize)]
pub struct AuditSubjectRow {
    pub course_subject_id: Uuid,
    pub subject_name: String,
    pub teacher_name: Option<String>,
    pub is_specialty: bool,
    pub draft_evaluations: usize,
    pub published_evaluations: usize,
    pub loaded_grades: usize,
    pub expected_grades: usize,
    pub missing_grades: usize,
    pub results_consolidated_count: usize,
    pub status: String,
}

/// Estado agregado de una sección (curso).
#[derive(Debug, Serialize)]
pub struct AuditCourseRow {
    pub course_id: Uuid,
    pub level_name: String,
    pub section: String,
    pub stage: String,
    pub grading_regime: String,
    pub homeroom_teacher_name: Option<String>,
    pub active_enrollments_count: usize,
    pub subjects_total: usize,
    pub subjects_ready: usize,
    pub subjects_with_pending: usize,
    pub draft_evaluations: usize,
    pub missing_grades: usize,
    pub status: String,
    pub subjects: Vec<AuditSubjectRow>,
}

/// Respuesta completa del resumen de auditoría.
#[derive(Debug, Serialize)]
pub struct AuditSummaryResponse {
    pub school_year_id: Uuid,
    pub school_year_name: String,
    pub term: AuditTermSummary,
    pub generated_at: DateTime<Utc>,
    pub kpis: AuditKpis,
    pub courses: Vec<AuditCourseRow>,
}
