
use rust_decimal::{Decimal, RoundingStrategy};

use crate::models::_entities::sea_orm_active_enums::{QualitativeEbra, QualitativeFinalLetter};

#[must_use]
pub fn round_2dp(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

#[must_use]
pub fn ebra_rank(letter: QualitativeEbra) -> u8 {
    match letter {
        QualitativeEbra::E => 4,
        QualitativeEbra::B => 3,
        QualitativeEbra::R => 2,
        QualitativeEbra::A => 1,
    }
}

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

#[must_use]
pub fn simple_average(values: &[Decimal]) -> Option<Decimal> {
    if values.is_empty() {
        return None;
    }
    let sum: Decimal = values.iter().copied().sum();
    let count = Decimal::from(u32::try_from(values.len()).unwrap_or(u32::MAX));
    Some(round_2dp(sum / count))
}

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
