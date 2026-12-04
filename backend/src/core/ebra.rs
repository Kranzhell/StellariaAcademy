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

#[must_use]
pub fn final_letter_to_str(letter: QualitativeFinalLetter) -> &'static str {
    match letter {
        QualitativeFinalLetter::A => "A",
        QualitativeFinalLetter::B => "B",
        QualitativeFinalLetter::C => "C",
        QualitativeFinalLetter::D => "D",
        QualitativeFinalLetter::E => "E",
    }
}

#[must_use]
pub fn integral_letter_from_ebra_scores(scores: &[Decimal]) -> Option<String> {
    simple_average(scores)
        .map(final_letter_from_score)
        .map(|letter| final_letter_to_str(letter).to_string())
}
