//! Conjuntos estables de estados de matrícula (ADR-0025).
//!
//! `active` es el único estado de escritura. `promoted`, `repeating` y
//! `graduated` son estados históricos legibles: un año cerrado debe seguir
//! imprimiendo boletines y mostrando planillas. `withdrawn`, `transferred` y
//! `cancelled` quedan fuera de las lecturas agregadas para no contar matrículas
//! retiradas, aunque el acceso puntual por id (`find_live_by_id`) sigue
//! permitiendo consultarlas.
//!
//! La promoción en lote es más estrecha todavía: solo `promoted`/`repeating`.

use sea_orm::ColumnTrait;

use crate::models::_entities::sea_orm_active_enums::EnrollmentStatus;
use crate::models::enrollments::Column;

/// Estados que participan en lecturas históricas (todo salvo bajas).
pub const REPORTABLE_STATUSES: [EnrollmentStatus; 4] = [
    EnrollmentStatus::Active,
    EnrollmentStatus::Promoted,
    EnrollmentStatus::Repeating,
    EnrollmentStatus::Graduated,
];

/// Estados que pueden promoverse en lote al año siguiente.
pub const PROMOTABLE_STATUSES: [EnrollmentStatus; 2] =
    [EnrollmentStatus::Promoted, EnrollmentStatus::Repeating];

/// Indica si el estado es legible en informes históricos.
#[must_use]
pub fn is_reportable(status: EnrollmentStatus) -> bool {
    REPORTABLE_STATUSES.contains(&status)
}

/// Condición SeaORM reutilizable en los scopes históricos.
#[must_use]
pub fn reportable_status_condition() -> sea_orm::Condition {
    sea_orm::Condition::any()
        .add(Column::Status.eq(EnrollmentStatus::Active))
        .add(Column::Status.eq(EnrollmentStatus::Promoted))
        .add(Column::Status.eq(EnrollmentStatus::Repeating))
        .add(Column::Status.eq(EnrollmentStatus::Graduated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reportable_excludes_inactive_statuses() {
        assert!(is_reportable(EnrollmentStatus::Active));
        assert!(is_reportable(EnrollmentStatus::Promoted));
        assert!(is_reportable(EnrollmentStatus::Repeating));
        assert!(is_reportable(EnrollmentStatus::Graduated));
        assert!(!is_reportable(EnrollmentStatus::Withdrawn));
        assert!(!is_reportable(EnrollmentStatus::Transferred));
        assert!(!is_reportable(EnrollmentStatus::Cancelled));
    }

    #[test]
    fn promotable_is_narrower_than_reportable() {
        assert_eq!(PROMOTABLE_STATUSES.len(), 2);
        assert!(
            PROMOTABLE_STATUSES
                .iter()
                .all(|status| is_reportable(*status))
        );
        assert!(!PROMOTABLE_STATUSES.contains(&EnrollmentStatus::Graduated));
    }
}
