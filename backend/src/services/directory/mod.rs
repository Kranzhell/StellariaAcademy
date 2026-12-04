
pub mod employees;
pub mod employees_full;
pub mod guardians;
pub mod links;
pub mod people;
pub mod students;
pub mod students_full;

use loco_rs::prelude::*;
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{EnrollmentStatus, SchoolYearStatus},
        courses, enrollments, people as people_model, school_years,
    },
    views::directory::PersonInput,
};

pub use crate::core::{
    map_unique_violation, trimmed_opt, trimmed_text, unique_violation_constraint,
};

#[must_use]
fn enrollment_status_condition(historical: bool) -> Condition {
    if historical {
        enrollments::reportable_status_condition()
    } else {
        Condition::any().add(enrollments::Column::Status.eq(EnrollmentStatus::Active))
    }
}

pub(crate) async fn enrollment_status_condition_for_year(
    db: &impl ConnectionTrait,
    school_year_id: Option<Uuid>,
) -> Result<Condition> {
    let Some(year_id) = school_year_id else {
        return Ok(enrollment_status_condition(false));
    };
    let historical = school_years::Entity::find_by_id(year_id)
        .one(db)
        .await?
        .is_some_and(|year| year.status == SchoolYearStatus::Closed);
    Ok(enrollment_status_condition(historical))
}

pub(crate) async fn enrollment_status_condition_for_courses(
    db: &impl ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<Condition> {
    if course_ids.is_empty() {
        return Ok(enrollment_status_condition(false));
    }
    let year_ids: Vec<Uuid> = courses::Entity::find()
        .filter(courses::Column::Id.is_in(course_ids.to_vec()))
        .all(db)
        .await?
        .into_iter()
        .map(|course| course.school_year_id)
        .collect();
    let historical = school_years::Entity::find()
        .filter(school_years::Column::Id.is_in(year_ids))
        .filter(school_years::Column::Status.eq(SchoolYearStatus::Closed))
        .one(db)
        .await?
        .is_some();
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
