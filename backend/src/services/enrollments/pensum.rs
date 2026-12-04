
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::models::{
    course_subjects,
    courses::{Column, Entity, Model},
    school_years,
};

#[derive(Debug, Default)]
pub(crate) struct InheritedPensum {
    pub source_course_id: Option<Uuid>,
    pub copied: usize,
}

pub(crate) async fn inherit(
    db: &impl ConnectionTrait,
    new_course_id: Uuid,
    academic_level_id: Uuid,
    siblings: &[Model],
    current_year_start: chrono::NaiveDate,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<InheritedPensum> {
    let mut source = best_source(db, siblings).await?;

    if source.is_none()
        && let Some(previous) =
            school_years::Model::find_immediately_previous(db, current_year_start).await?
    {
        let previous_courses = active_courses_for_level(db, previous.id, academic_level_id).await?;
        source = best_source(db, &previous_courses).await?;
    }

    let Some((source_course_id, subjects)) = source else {
        return Ok(InheritedPensum::default());
    };

    let copied = copy_from(db, new_course_id, &subjects, now).await?;

    Ok(InheritedPensum {
        source_course_id: Some(source_course_id),
        copied,
    })
}

pub(crate) async fn copy_from(
    db: &impl ConnectionTrait,
    new_course_id: Uuid,
    subjects: &[course_subjects::Model],
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<usize> {
    let mut copied = 0;
    for subject in subjects {
        course_subjects::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            course_id: ActiveValue::Set(new_course_id),
            subject_id: ActiveValue::Set(subject.subject_id),
            weekly_hours: ActiveValue::Set(subject.weekly_hours),
            report_card_order: ActiveValue::Set(subject.report_card_order),
            subject_name_snapshot: ActiveValue::Set(None),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
            deleted_at: ActiveValue::Set(None),
        }
        .insert(db)
        .await?;
        copied += 1;
    }
    Ok(copied)
}

async fn active_courses_for_level(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
    academic_level_id: Uuid,
) -> Result<Vec<Model>> {
    Ok(Entity::find()
        .filter(Column::DeletedAt.is_null())
        .filter(Column::SchoolYearId.eq(school_year_id))
        .filter(Column::AcademicLevelId.eq(academic_level_id))
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

async fn best_source(
    db: &impl ConnectionTrait,
    courses: &[Model],
) -> Result<Option<(Uuid, Vec<course_subjects::Model>)>> {
    let mut best: Option<(Uuid, Vec<course_subjects::Model>)> = None;
    for course in courses {
        let subjects: Vec<course_subjects::Model> =
            course_subjects::Model::list_active_for_course(db, course.id)
                .await?
                .into_iter()
                .map(|(course_subject, _subject)| course_subject)
                .collect();
        if subjects.is_empty() {
            continue;
        }
        let better = best
            .as_ref()
            .is_none_or(|(_, current)| subjects.len() > current.len());
        if better {
            best = Some((course.id, subjects));
        }
    }
    Ok(best)
}
