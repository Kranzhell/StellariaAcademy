
pub use crate::core::ebra::{
    ebra_mode, ebra_rank, final_letter_from_ebra, final_letter_from_score, round_2dp,
    simple_average,
};

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::FromPrimitive;

    use crate::models::_entities::sea_orm_active_enums::{QualitativeEbra, QualitativeFinalLetter};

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
