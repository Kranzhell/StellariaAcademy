
pub mod employees;
pub mod employees_full;
pub mod guardians;
pub mod links;
pub mod people;
pub mod students;
pub mod students_full;

use loco_rs::prelude::*;
use sea_orm::{Condition, ConnectionTrait, entity::prelude::DateTimeWithTimeZone};
use uuid::Uuid;

use crate::{errors, models::people as people_model, core::dto::directory::PersonInput};

pub use crate::core::{
    map_unique_violation, trimmed_opt, trimmed_text, unique_violation_constraint,
};

#[must_use]
fn enrollment_status_condition(historical: bool) -> Condition {
    crate::services::enrollments::directory_enrollment_status_condition(historical)
}

pub(crate) async fn enrollment_status_condition_for_year(
    db: &impl ConnectionTrait,
    school_year_id: Option<Uuid>,
) -> Result<Condition> {
    let Some(year_id) = school_year_id else {
        return Ok(enrollment_status_condition(false));
    };
    let historical =
        crate::services::academic_calendar::is_school_year_closed(db, year_id).await?;
    Ok(enrollment_status_condition(historical))
}

pub(crate) async fn enrollment_status_condition_for_courses(
    db: &impl ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<Condition> {
    if course_ids.is_empty() {
        return Ok(enrollment_status_condition(false));
    }
    let year_ids =
        crate::services::enrollments::school_year_ids_for_courses(db, course_ids).await?;
    let historical =
        crate::services::academic_calendar::any_school_year_closed(db, &year_ids).await?;
    Ok(enrollment_status_condition(historical))
}

pub(crate) async fn resolve_or_create_person(
    txn: &sea_orm::DatabaseTransaction,
    person_id: Option<Uuid>,
    person: Option<&PersonInput>,
    now: DateTimeWithTimeZone,
) -> Result<Uuid> {
    if let Some(person_id) = person_id {
        let existing = people_model::Model::find_active_by_id(txn, person_id).await?;
        return Ok(existing.id);
    }

    let input = person
        .ok_or_else(|| errors::validation_error("either person_id or person must be provided"))?;
    let created = people::create_in_txn(txn, input, now).await?;
    Ok(created.id)
}
