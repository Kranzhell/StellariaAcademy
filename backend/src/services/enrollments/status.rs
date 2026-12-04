
use crate::models::_entities::sea_orm_active_enums::EnrollmentStatus;

pub use crate::models::enrollments::{REPORTABLE_STATUSES, reportable_status_condition};

pub const PROMOTABLE_STATUSES: [EnrollmentStatus; 2] =
    [EnrollmentStatus::Promoted, EnrollmentStatus::Repeating];

#[must_use]
pub fn is_reportable(status: EnrollmentStatus) -> bool {
    REPORTABLE_STATUSES.contains(&status)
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
