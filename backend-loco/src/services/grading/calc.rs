//! Cálculos puros de calificación.
//!
//! Todo el cálculo monetario-escala se hace con [`Decimal`] (nunca `f64`):
//! pesos y promedios ponderados se redondean half-up a 2 decimales, que es la
//! precisión de `NUMERIC(4,2)`/`NUMERIC(5,2)` en la base.

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};

use crate::models::_entities::sea_orm_active_enums::{QualitativeEbra, QualitativeFinalLetter};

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

/// Promedio simple exacto sobre los valores disponibles. Se usa para la
/// definitiva anual (`regular_grade`) y el promedio general del boletín.
/// Devuelve `None` sin valores.
#[must_use]
pub fn simple_average(values: &[Decimal]) -> Option<Decimal> {
    if values.is_empty() {
        return None;
    }
    let sum: Decimal = values.iter().copied().sum();
    let count = Decimal::from(u32::try_from(values.len()).unwrap_or(u32::MAX));
    Some(round_2dp(sum / count))
}

/// Techo entero de la definitiva anual, acotado a `1..=20`.
///
/// Es el único punto de la escala numérica donde se redondea hacia arriba: el
/// promedio anual (`regular_grade`) conserva sus decimales.
#[must_use]
pub fn ceil_grade(value: Decimal) -> i16 {
    let ceiled = round_2dp(value).ceil().to_i16().unwrap_or(1);
    ceiled.clamp(1, 20)
}

/// Literal integral `A`–`E` a partir del consolidado numérico (`E=4, B=3,
/// R=2, A=1`) de Primaria.
///
/// Umbrales: `>= 3.50 A`, `>= 2.75 B`, `>= 2.00 C`, `>= 1.25 D`, resto `E`.
#[must_use]
pub fn final_letter_from_score(score: Decimal) -> QualitativeFinalLetter {
    if score >= Decimal::new(350, 2) {
        QualitativeFinalLetter::A
    } else if score >= Decimal::new(275, 2) {
        QualitativeFinalLetter::B
    } else if score >= Decimal::new(200, 2) {
        QualitativeFinalLetter::C
    } else if score >= Decimal::new(125, 2) {
        QualitativeFinalLetter::D
    } else {
        QualitativeFinalLetter::E
    }
}

/// Consolida indicadores EBRA válidos (`E=4, B=3, R=2, A=1`) en el literal
/// anual `A`–`E`. Devuelve `None` sin indicadores.
#[must_use]
pub fn final_letter_from_ebra(letters: &[QualitativeEbra]) -> Option<QualitativeFinalLetter> {
    if letters.is_empty() {
        return None;
    }
    let scores: Vec<Decimal> = letters
        .iter()
        .map(|letter| Decimal::from(ebra_rank(*letter)))
        .collect();
    let average = simple_average(&scores)?;
    Some(final_letter_from_score(average))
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

    #[test]
    fn simple_average_rounds_half_up_to_two_decimals() {
        let average = simple_average(&[dec(14.0), dec(15.0), dec(14.0)]).expect("average");
        assert_eq!(average, dec(14.33));
        assert_eq!(
            simple_average(&[dec(9.0), dec(9.0), dec(9.0)]),
            Some(dec(9.0))
        );
    }

    #[test]
    fn simple_average_without_values_is_none() {
        assert!(simple_average(&[]).is_none());
    }

    #[test]
    fn ceil_grade_rounds_up_and_clamps_between_one_and_twenty() {
        assert_eq!(ceil_grade(dec(9.0)), 9);
        assert_eq!(ceil_grade(dec(9.01)), 10);
        assert_eq!(ceil_grade(dec(14.25)), 15);
        assert_eq!(ceil_grade(dec(20.0)), 20);
        assert_eq!(ceil_grade(dec(0.5)), 1);
    }

    #[test]
    fn final_letter_thresholds_are_exact() {
        let cases = [
            (4.0, QualitativeFinalLetter::A),
            (3.5, QualitativeFinalLetter::A),
            (3.49, QualitativeFinalLetter::B),
            (2.75, QualitativeFinalLetter::B),
            (2.74, QualitativeFinalLetter::C),
            (2.0, QualitativeFinalLetter::C),
            (1.99, QualitativeFinalLetter::D),
            (1.25, QualitativeFinalLetter::D),
            (1.24, QualitativeFinalLetter::E),
            (1.0, QualitativeFinalLetter::E),
        ];
        for (score, expected) in cases {
            assert_eq!(
                final_letter_from_score(dec(score)),
                expected,
                "score {score}"
            );
        }
    }

    #[test]
    fn final_letter_from_ebra_consolidates_valid_indicators() {
        assert_eq!(
            final_letter_from_ebra(&[QualitativeEbra::E, QualitativeEbra::E, QualitativeEbra::B]),
            Some(QualitativeFinalLetter::A)
        );
        assert_eq!(
            final_letter_from_ebra(&[QualitativeEbra::A, QualitativeEbra::A, QualitativeEbra::A]),
            Some(QualitativeFinalLetter::E)
        );
        assert_eq!(
            final_letter_from_ebra(&[
                QualitativeEbra::E,
                QualitativeEbra::B,
                QualitativeEbra::R,
                QualitativeEbra::A,
            ]),
            Some(QualitativeFinalLetter::C)
        );
        assert!(final_letter_from_ebra(&[]).is_none());
    }
}
