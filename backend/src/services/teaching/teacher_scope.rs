
use std::collections::HashSet;

use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, Condition, EntityTrait, QueryFilter, QuerySelect};
use uuid::Uuid;

use crate::models::{
    _entities::sea_orm_active_enums::TeacherAssignmentStatus, course_subjects, courses,
    schedule_slots, teacher_assignments,
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TeacherScope {
    direct_course_subject_ids: Vec<Uuid>,
    homeroom_course_ids: Vec<Uuid>,
    team_course_ids: Vec<Uuid>,
    direct_course_ids: Vec<Uuid>,
}

impl TeacherScope {
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    #[cfg(test)]
    #[must_use]
    pub fn new(direct_course_subject_ids: Vec<Uuid>, homeroom_course_ids: Vec<Uuid>) -> Self {
        Self {
            direct_course_subject_ids: dedup(direct_course_subject_ids),
            homeroom_course_ids: dedup(homeroom_course_ids),
            team_course_ids: Vec::new(),
            direct_course_ids: Vec::new(),
        }
    }

    #[must_use]
    pub fn direct_course_subject_ids(&self) -> &[Uuid] {
        &self.direct_course_subject_ids
    }

    #[must_use]
    pub fn homeroom_course_ids(&self) -> &[Uuid] {
        &self.homeroom_course_ids
    }

    #[must_use]
    pub fn visible_course_ids(&self) -> Vec<Uuid> {
        dedup(
            self.team_course_ids
                .iter()
                .chain(&self.direct_course_ids)
                .chain(&self.homeroom_course_ids)
                .copied()
                .collect(),
        )
    }

    #[cfg(test)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.direct_course_subject_ids.is_empty() && self.homeroom_course_ids.is_empty()
    }

    #[must_use]
    pub fn can_view_slot(&self, slot: &schedule_slots::Model) -> bool {
        self.direct_course_subject_ids
            .contains(&slot.course_subject_id)
            || self.homeroom_course_ids.contains(&slot.course_id)
    }

    #[must_use]
    pub fn can_write_course_subject(&self, course_subject_id: Uuid) -> bool {
        self.direct_course_subject_ids.contains(&course_subject_id)
    }
}

pub async fn resolve(ctx: &AppContext, employee_id: Uuid) -> Result<TeacherScope> {
    let direct: Vec<(Uuid, Uuid)> = teacher_assignments::Entity::find()
        .inner_join(course_subjects::Entity)
        .filter(teacher_assignments::Column::EmployeeId.eq(employee_id))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .filter(teacher_assignments::Column::Status.eq(TeacherAssignmentStatus::Active))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .select_only()
        .column(teacher_assignments::Column::CourseSubjectId)
        .column(course_subjects::Column::CourseId)
        .into_tuple()
        .all(&ctx.db)
        .await?;

    let homeroom: Vec<Uuid> = courses::Entity::find()
        .filter(courses::Column::HomeroomTeacherId.eq(employee_id))
        .filter(courses::Column::DeletedAt.is_null())
        .select_only()
        .column(courses::Column::Id)
        .into_tuple()
        .all(&ctx.db)
        .await?;

    let team: Vec<Uuid> = courses::Entity::find()
        .filter(
            Condition::any()
                .add(courses::Column::HomeroomTeacherId.eq(employee_id))
                .add(courses::Column::AssistantTeacherId.eq(employee_id))
                .add(courses::Column::SubstituteTeacherId.eq(employee_id)),
        )
        .filter(courses::Column::DeletedAt.is_null())
        .select_only()
        .column(courses::Column::Id)
        .into_tuple()
        .all(&ctx.db)
        .await?;

    Ok(TeacherScope {
        direct_course_subject_ids: dedup(direct.iter().map(|(cs, _)| *cs).collect()),
        homeroom_course_ids: dedup(homeroom),
        team_course_ids: dedup(team),
        direct_course_ids: dedup(direct.into_iter().map(|(_, course)| course).collect()),
    })
}

fn dedup(values: Vec<Uuid>) -> Vec<Uuid> {
    values
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveTime;
    use sea_orm::entity::prelude::DateTimeWithTimeZone;

    use super::*;

    fn id(value: u128) -> Uuid {
        Uuid::from_u128(value)
    }

    fn slot(course_subject_id: Uuid, course_id: Uuid) -> schedule_slots::Model {
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        schedule_slots::Model {
            id: id(99),
            school_year_id: id(1),
            term_id: None,
            course_id,
            course_subject_id,
            teacher_assignment_id: id(2),
            teacher_employee_id: id(3),
            classroom_id: None,
            day_of_week: 1,
            starts_at: NaiveTime::from_hms_opt(8, 0, 0).expect("valid start time"),
            ends_at: NaiveTime::from_hms_opt(9, 0, 0).expect("valid end time"),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }

    fn scope(direct: Vec<Uuid>, homeroom: Vec<Uuid>) -> TeacherScope {
        TeacherScope {
            direct_course_subject_ids: direct,
            homeroom_course_ids: homeroom,
            team_course_ids: Vec::new(),
            direct_course_ids: Vec::new(),
        }
    }

    fn visible_scope(team: Vec<Uuid>, direct_courses: Vec<Uuid>) -> TeacherScope {
        TeacherScope {
            direct_course_subject_ids: Vec::new(),
            homeroom_course_ids: Vec::new(),
            team_course_ids: team,
            direct_course_ids: direct_courses,
        }
    }

    #[test]
    fn empty_scope_sees_nothing_and_writes_nothing() {
        let scope = TeacherScope::empty();
        assert!(scope.is_empty());
        assert!(!scope.can_view_slot(&slot(id(10), id(20))));
        assert!(!scope.can_write_course_subject(id(10)));
    }

    #[test]
    fn direct_assignment_grants_view_and_write() {
        let scope = scope(vec![id(10)], vec![]);
        assert!(!scope.is_empty());
        assert!(scope.can_view_slot(&slot(id(10), id(20))));
        assert!(scope.can_write_course_subject(id(10)));
        assert!(!scope.can_write_course_subject(id(11)));
    }

    #[test]
    fn homeroom_grants_view_but_never_write() {
        let scope = scope(vec![], vec![id(20)]);
        assert!(!scope.is_empty());
        assert!(scope.can_view_slot(&slot(id(10), id(20))));
        assert!(!scope.can_write_course_subject(id(10)));
        assert!(!scope.can_write_course_subject(id(21)));
    }

    #[test]
    fn accessors_expose_the_direct_and_homeroom_ids() {
        let scope = scope(vec![id(10), id(11)], vec![id(20)]);
        assert_eq!(scope.direct_course_subject_ids(), &[id(10), id(11)]);
        assert_eq!(scope.homeroom_course_ids(), &[id(20)]);
    }

    #[test]
    fn a_slot_outside_both_columns_is_invisible() {
        let scope = scope(vec![id(10)], vec![id(20)]);
        assert!(!scope.can_view_slot(&slot(id(11), id(21))));
    }

    #[test]
    fn visible_courses_union_team_and_direct_assignments_without_duplicates() {
        let scope = visible_scope(vec![id(1), id(2), id(3)], vec![id(3), id(4)]);
        let visible = scope.visible_course_ids();
        assert_eq!(visible.len(), 4);
        for course in [id(1), id(2), id(3), id(4)] {
            assert!(visible.contains(&course));
        }
        assert!(!visible.contains(&id(5)));
    }

    #[test]
    fn empty_scope_has_no_visible_courses() {
        assert!(TeacherScope::empty().visible_course_ids().is_empty());
    }
}
