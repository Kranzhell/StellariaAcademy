//! Contrato de la reparación de Bachillerato.

use chrono::NaiveDate;
use serde::Deserialize;

/// Payload de `POST /api/v1/annual-results/{id}/remediation`.
///
/// Solo aplica a Bachillerato y a un resultado anual en `in_remediation`. La
/// fecha de reparación es opcional (el servicio usa hoy cuando se omite).
#[derive(Debug, Deserialize)]
pub struct RemediationRequest {
    pub remediation_grade: f64,
    pub remediation_date: Option<NaiveDate>,
    pub remediation_notes: Option<String>,
}

impl RemediationRequest {
    /// Valida la forma del payload.
    ///
    /// # Errors
    ///
    /// Mensaje listo para `400 validation_error`.
    pub fn validate(&self) -> Result<(), String> {
        if !(1.0..=20.0).contains(&self.remediation_grade) {
            return Err("remediation_grade must be between 1.00 and 20.00".to_string());
        }
        if let Some(notes) = self.remediation_notes.as_deref()
            && notes.chars().count() > 2000
        {
            return Err("remediation_notes must be at most 2000 characters".to_string());
        }
        Ok(())
    }
}
