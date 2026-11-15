//! Cálculos puros de calificación.
//!
//! Todo el cálculo monetario-escala se hace con [`Decimal`] (nunca `f64`):
//! pesos y promedios ponderados se redondean half-up a 2 decimales, que es la
//! precisión de `NUMERIC(4,2)`/`NUMERIC(5,2)` en la base.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::models::_entities::sea_orm_active_enums::QualitativeEbra;

/// Convierte un valor JSON (`f64`) a `Decimal` con 2 decimales half-up.
///
/// # Errors
///
/// `None` si el valor no es representable (NaN, infinito).
#[must_use]
pub fn decimal_from_f64(value: f64) -> Option<Decimal> {
    Decimal::try_from(value).ok().map(round_2dp)
}

/// Redondea half-up a 2 decimales.
#[must_use]
pub fn round_2dp(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Promedio ponderado exacto sobre los pares disponibles.
///
/// El denominador es la suma de los pesos de las evaluaciones **con nota
/// válida**, de modo que una nota anulada se excluye del denominador y no se
/// cuenta como cero. Devuelve `None` si no hay peso acumulado.
#[must_use]
pub fn weighted_average(pairs: &[(Decimal, Decimal)]) -> Option<Decimal> {
    let mut weighted = Decimal::ZERO;
    let mut weight = Decimal::ZERO;
    for (grade, percentage) in pairs {
        weighted += *grade * *percentage;
        weight += *percentage;
    }
    if weight.is_zero() {
        return None;
    }
    Some(round_2dp(weighted / weight))
}

/// Valor numérico de la escala EBRA para consolidar y desempatar.
#[must_use]
pub fn ebra_rank(letter: QualitativeEbra) -> u8 {
    match letter {
        QualitativeEbra::E => 4,
        QualitativeEbra::B => 3,
        QualitativeEbra::R => 2,
        QualitativeEbra::A => 1,
    }
}

/// Síntesis EBRA por moda. En empate gana la letra con mayor valor
/// (`E > B > R > A`). Devuelve `None` sin indicadores.
#[must_use]
pub fn ebra_mode(letters: &[QualitativeEbra]) -> Option<QualitativeEbra> {
    let mut counts = [0_usize; 4];
    for letter in letters {
        let index = match letter {
            QualitativeEbra::E => 0,
            QualitativeEbra::B => 1,
            QualitativeEbra::R => 2,
            QualitativeEbra::A => 3,
        };
        counts[index] += 1;
    }
    let (index, _) = counts
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .max_by(|(left_index, left_count), (right_index, right_count)| {
            left_count
                .cmp(right_count)
                .then_with(|| right_index.cmp(left_index))
        })?;
    Some(match index {
        0 => QualitativeEbra::E,
        1 => QualitativeEbra::B,
        2 => QualitativeEbra::R,
        _ => QualitativeEbra::A,
    })
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::FromPrimitive;

    use super::*;

    fn dec(value: f64) -> Decimal {
        Decimal::from_f64(value).expect("representable decimal")
    }

    #[test]
    fn weighted_average_keeps_two_decimals_without_ceil() {
        let average = weighted_average(&[(dec(14.0), dec(60.0)), (dec(14.625), dec(40.0))])
            .expect("weighted average");
        assert_eq!(average, dec(14.25));
    }

    #[test]
    fn weighted_average_excludes_voided_evaluations_from_denominator() {
        // Solo queda la evaluación de 60%: el promedio es la nota, no el 60% de
        // ella.
        let average = weighted_average(&[(dec(12.0), dec(60.0))]).expect("weighted average");
        assert_eq!(average, dec(12.0));
    }

    #[test]
    fn weighted_average_rounds_half_up() {
        let average = weighted_average(&[(dec(14.125), dec(100.0))]).expect("weighted average");
        assert_eq!(average, dec(14.13));
    }

    #[test]
    fn weighted_average_without_weight_is_none() {
        assert!(weighted_average(&[]).is_none());
        assert!(weighted_average(&[(dec(15.0), dec(0.0))]).is_none());
    }

    #[test]
    fn ebra_mode_picks_the_most_frequent_letter() {
        assert_eq!(
            ebra_mode(&[QualitativeEbra::E, QualitativeEbra::B, QualitativeEbra::E,]),
            Some(QualitativeEbra::E)
        );
    }

    #[test]
    fn ebra_mode_breaks_ties_towards_the_better_letter() {
        assert_eq!(
            ebra_mode(&[QualitativeEbra::B, QualitativeEbra::E]),
            Some(QualitativeEbra::E)
        );
        assert_eq!(
            ebra_mode(&[QualitativeEbra::A, QualitativeEbra::R]),
            Some(QualitativeEbra::R)
        );
    }

    #[test]
    fn ebra_mode_without_indicators_is_none() {
        assert!(ebra_mode(&[]).is_none());
    }
}
