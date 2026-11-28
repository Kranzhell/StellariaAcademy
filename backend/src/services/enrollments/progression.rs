//! Progresión oficial y resolución de matrículas al cerrar el año (ADR-0025).
//!
//! La cadena es `1.er/2.do/3.er Nivel → 1.er…6.to Grado → egreso`, por
//! `(stage, level_number)` y no por nombre. El último grado de Primaria no
//! tiene siguiente nivel: su destino es `graduated` cuando aprueba.

use crate::models::_entities::sea_orm_active_enums::{AcademicStage, EnrollmentStatus};

/// Siguiente nivel oficial, o `None` cuando el nivel es terminal (6.º Grado).
#[must_use]
pub fn next_level(stage: AcademicStage, level_number: i16) -> Option<(AcademicStage, i16)> {
    match (stage, level_number) {
        (AcademicStage::Preschool, 1) => Some((AcademicStage::Preschool, 2)),
        (AcademicStage::Preschool, 2) => Some((AcademicStage::Preschool, 3)),
        (AcademicStage::Preschool, 3) => Some((AcademicStage::Primary, 1)),
        (AcademicStage::Primary, level @ 1..=5) => Some((AcademicStage::Primary, level + 1)),
        // ADR-0021: no hay Bachillerato en el contrato.
        (AcademicStage::Primary, 6) | (AcademicStage::HighSchool, _) => None,
        _ => None,
    }
}

/// Resuelve el estado de una matrícula `active` al cerrar el año.
///
/// Preescolar promueve siempre. Primaria usa el literal integral (`A`…`E`):
/// `A`–`D` promueve, `E` repite y 6.º con `A`–`D` egresa. Sin literal
/// (`None`) se repite de forma determinista, sin bloquear el cierre.
///
/// Los niveles fuera del alcance contratado (Bachillerato legacy) devuelven
/// `None` para que el llamador los deje intactos.
#[must_use]
pub fn resolve_on_year_close(
    stage: AcademicStage,
    level_number: i16,
    integral_letter: Option<&str>,
) -> Option<EnrollmentStatus> {
    match (stage, level_number) {
        (AcademicStage::Preschool, 1..=3) => Some(EnrollmentStatus::Promoted),
        (AcademicStage::Primary, level @ 1..=6) => {
            let passed = matches!(integral_letter, Some("A" | "B" | "C" | "D"));
            Some(match (level, passed) {
                (6, true) => EnrollmentStatus::Graduated,
                (_, true) => EnrollmentStatus::Promoted,
                (_, false) => EnrollmentStatus::Repeating,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progression_chain_is_preschool_to_sixth_grade() {
        let mut current = (AcademicStage::Preschool, 1_i16);
        let mut seen = vec![current];
        while let Some(next) = next_level(current.0, current.1) {
            current = next;
            seen.push(current);
        }
        assert_eq!(seen.len(), 9, "3 niveles + 6 grados");
        assert_eq!(seen[2], (AcademicStage::Preschool, 3));
        assert_eq!(seen[3], (AcademicStage::Primary, 1));
        assert_eq!(seen[8], (AcademicStage::Primary, 6));
        assert_eq!(next_level(AcademicStage::Primary, 6), None);
        assert_eq!(next_level(AcademicStage::HighSchool, 1), None);
    }

    #[test]
    fn preschool_always_promotes() {
        for level in 1..=3 {
            assert_eq!(
                resolve_on_year_close(AcademicStage::Preschool, level, None),
                Some(EnrollmentStatus::Promoted)
            );
        }
    }

    #[test]
    fn primary_resolves_from_integral_letter() {
        for level in 1..=5 {
            for letter in ["A", "B", "C", "D"] {
                assert_eq!(
                    resolve_on_year_close(AcademicStage::Primary, level, Some(letter)),
                    Some(EnrollmentStatus::Promoted)
                );
            }
            assert_eq!(
                resolve_on_year_close(AcademicStage::Primary, level, Some("E")),
                Some(EnrollmentStatus::Repeating)
            );
            assert_eq!(
                resolve_on_year_close(AcademicStage::Primary, level, None),
                Some(EnrollmentStatus::Repeating)
            );
        }
    }

    #[test]
    fn sixth_grade_graduates_only_when_approved() {
        assert_eq!(
            resolve_on_year_close(AcademicStage::Primary, 6, Some("A")),
            Some(EnrollmentStatus::Graduated)
        );
        assert_eq!(
            resolve_on_year_close(AcademicStage::Primary, 6, Some("E")),
            Some(EnrollmentStatus::Repeating)
        );
        assert_eq!(
            resolve_on_year_close(AcademicStage::Primary, 6, None),
            Some(EnrollmentStatus::Repeating)
        );
    }

    #[test]
    fn out_of_contract_levels_are_left_untouched() {
        assert_eq!(
            resolve_on_year_close(AcademicStage::HighSchool, 1, Some("A")),
            None
        );
        assert_eq!(
            resolve_on_year_close(AcademicStage::Primary, 9, Some("A")),
            None
        );
    }
}
