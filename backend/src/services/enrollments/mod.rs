
pub mod clone;
pub mod course_subjects;
pub mod courses;
#[allow(clippy::module_inception)]
pub mod enrollments;
pub mod pensum;
pub mod progression;
pub mod promotion;
pub mod section_change;
pub mod sections;
pub mod specialists;
pub mod status;
pub mod subjects;
pub mod teacher_assignments;
pub mod visibility;
pub mod year_close;
pub mod year_promotion;

pub use enrollments::{create_in_txn as create_enrollment_in_txn, get as get_enrollment};
pub(crate) use year_close::{apply as apply_year_close, project as project_year_close};
pub use visibility::teacher_visible_courses;

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DbErr, EntityTrait, JoinType, QueryFilter, QuerySelect,
    RelationTrait, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    core::unique_violation_constraint,
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AcademicStage, EmployeeType, SchoolYearStatus, TeacherAssignmentRole,
            TeacherAssignmentStatus,
        },
        academic_levels, course_subjects as course_subjects_model, courses as courses_model,
        enrollments as enrollments_model, employees, people, school_years, students,
        teacher_assignments as teacher_assignments_model,
    },
    core::dto::{
        academic_calendar::regime_to_str,
        enrollments::{EnrollmentCourseSummary, EnrollmentStudentSummary},
    },
};

pub(crate) fn ensure_course_visible(course_id: Uuid, visible: Option<&[Uuid]>) -> Result<()> {
    if visible.is_some_and(|ids| !ids.contains(&course_id)) {
        return Err(errors::not_found_error("Course was not found"));
    }
    Ok(())
}

const DEFAULT_HOMEROOM_WORKLOAD_CENTS: i64 = 10_000;

pub(crate) const AUTO_WEEKLY_HOURS: i16 = 4;

pub(crate) async fn begin_txn(ctx: &AppContext) -> Result<sea_orm::DatabaseTransaction> {
    Ok(ctx.db.begin().await?)
}

pub async fn ensure_year_open(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<school_years::Model> {
    let year = school_years::Entity::find_by_id(school_year_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("School year was not found"))?;
    if year.status == SchoolYearStatus::Closed {
        return Err(errors::business_conflict(
            "school_year_closed",
            "The school year is closed; writes are not allowed",
        ));
    }
    Ok(year)
}

pub(crate) async fn lock_school_year(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> Result<school_years::Model> {
    school_years::Entity::find_by_id(school_year_id)
        .lock_exclusive()
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("School year was not found"))
}

pub(crate) async fn ensure_teaching_employee(
    db: &impl ConnectionTrait,
    employee_id: Uuid,
) -> Result<employees::Model> {
    let employee = employees::Entity::find_by_id(employee_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Employee was not found"))?;
    if employee.deleted_at.is_some()
        || employee
            .ended_on
            .is_some_and(|ended| ended <= chrono::Local::now().date_naive())
    {
        return Err(errors::business_conflict(
            "employee_not_active",
            "Employee is not active",
        ));
    }
    if !matches!(
        employee.employee_type,
        EmployeeType::Teacher | EmployeeType::Coordinator | EmployeeType::Director
    ) {
        return Err(errors::business_conflict(
            "employee_not_eligible_for_teaching",
            "Only teachers, coordinators and directors can be assigned to teaching",
        ));
    }
    Ok(employee)
}

pub(crate) async fn load_course_with_level(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<(courses_model::Model, academic_levels::Model)> {
    courses_model::Model::find_active_with_level(db, course_id)
        .await
        .map_err(Into::into)
}

pub(crate) async fn load_course_any(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<courses_model::Model> {
    courses_model::Entity::find_by_id(course_id)
        .one(db)
        .await?
        .ok_or_else(|| errors::not_found_error("Course was not found"))
}

pub(crate) async fn load_course_summary(
    db: &impl ConnectionTrait,
    course: &courses_model::Model,
) -> Result<EnrollmentCourseSummary> {
    let level = academic_levels::Entity::find_by_id(course.academic_level_id)
        .one(db)
        .await?;
    let year = school_years::Entity::find_by_id(course.school_year_id)
        .one(db)
        .await?;
    Ok(EnrollmentCourseSummary::from_parts(
        course,
        level.as_ref().map(|level| level.name.as_str()),
        year.as_ref().map(|year| year.name.as_str()),
    ))
}

pub(crate) async fn load_student_summary(
    db: &impl ConnectionTrait,
    student: &students::Model,
) -> Result<EnrollmentStudentSummary> {
    let person = people::Entity::find_by_id(student.person_id)
        .one(db)
        .await?;
    Ok(EnrollmentStudentSummary::from_parts(
        student,
        person.as_ref(),
    ))
}

#[derive(Default)]
pub(crate) struct CourseLookup {
    courses: HashMap<Uuid, courses_model::Model>,
    levels: HashMap<Uuid, academic_levels::Model>,
    years: HashMap<Uuid, school_years::Model>,
}

impl CourseLookup {
    pub(crate) async fn load(
        db: &impl ConnectionTrait,
        course_ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<Self> {
        let course_ids: Vec<Uuid> = course_ids
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if course_ids.is_empty() {
            return Ok(Self::default());
        }
        let courses = courses_model::Entity::find()
            .filter(courses_model::Column::Id.is_in(course_ids))
            .all(db)
            .await?;
        let level_ids: Vec<Uuid> = courses
            .iter()
            .map(|course| course.academic_level_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let year_ids: Vec<Uuid> = courses
            .iter()
            .map(|course| course.school_year_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let levels = academic_levels::Entity::find()
            .filter(academic_levels::Column::Id.is_in(level_ids))
            .all(db)
            .await?;
        let years = school_years::Entity::find()
            .filter(school_years::Column::Id.is_in(year_ids))
            .all(db)
            .await?;
        Ok(Self {
            courses: courses
                .into_iter()
                .map(|course| (course.id, course))
                .collect(),
            levels: levels.into_iter().map(|level| (level.id, level)).collect(),
            years: years.into_iter().map(|year| (year.id, year)).collect(),
        })
    }

    #[must_use]
    pub(crate) fn summary(&self, course_id: Uuid) -> Option<EnrollmentCourseSummary> {
        let course = self.courses.get(&course_id)?;
        Some(EnrollmentCourseSummary::from_parts(
            course,
            self.levels
                .get(&course.academic_level_id)
                .map(|level| level.name.as_str()),
            self.years
                .get(&course.school_year_id)
                .map(|year| year.name.as_str()),
        ))
    }
}

#[derive(Default)]
pub(crate) struct PersonLookup {
    people: HashMap<Uuid, people::Model>,
}

impl PersonLookup {
    pub(crate) async fn load(
        db: &impl ConnectionTrait,
        person_ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<Self> {
        let person_ids: Vec<Uuid> = person_ids
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if person_ids.is_empty() {
            return Ok(Self::default());
        }
        let rows = people::Entity::find()
            .filter(people::Column::Id.is_in(person_ids))
            .all(db)
            .await?;
        Ok(Self {
            people: rows.into_iter().map(|person| (person.id, person)).collect(),
        })
    }

    #[must_use]
    pub(crate) fn get(&self, person_id: Uuid) -> Option<&people::Model> {
        self.people.get(&person_id)
    }
}

#[must_use]
pub(crate) fn stage_uses_homeroom(stage: AcademicStage) -> bool {
    matches!(stage, AcademicStage::Preschool | AcademicStage::Primary)
}

#[must_use]
pub(crate) fn level_regime(level: &academic_levels::Model) -> &'static str {
    regime_to_str(level.grading_regime)
}

pub(crate) async fn insert_primary_assignment(
    db: &impl ConnectionTrait,
    course_subject_id: Uuid,
    employee_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    insert_assignment(
        db,
        NewAssignment {
            course_subject_id,
            employee_id,
            role: TeacherAssignmentRole::Primary,
            status: TeacherAssignmentStatus::Active,
            valid_from: Some(today),
            valid_until: None,
            workload_percentage: sea_orm::prelude::Decimal::new(DEFAULT_HOMEROOM_WORKLOAD_CENTS, 2),
            now,
        },
    )
    .await?;
    Ok(())
}

pub(crate) struct NewAssignment {
    pub course_subject_id: Uuid,
    pub employee_id: Uuid,
    pub role: TeacherAssignmentRole,
    pub status: TeacherAssignmentStatus,
    pub valid_from: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
    pub workload_percentage: sea_orm::prelude::Decimal,
    pub now: DateTimeWithTimeZone,
}

pub(crate) async fn insert_assignment(
    db: &impl ConnectionTrait,
    new: NewAssignment,
) -> Result<teacher_assignments_model::Model> {
    teacher_assignments_model::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_subject_id: ActiveValue::Set(new.course_subject_id),
        employee_id: ActiveValue::Set(new.employee_id),
        role: ActiveValue::Set(new.role),
        status: ActiveValue::Set(new.status),
        valid_from: ActiveValue::Set(new.valid_from),
        valid_until: ActiveValue::Set(new.valid_until),
        workload_percentage: ActiveValue::Set(new.workload_percentage),
        created_at: ActiveValue::Set(new.now),
        updated_at: ActiveValue::Set(new.now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(db)
    .await
    .map_err(map_teacher_assignment_unique)
}

pub(crate) async fn ensure_homeroom_assignments(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    employee_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let assigned: HashSet<Uuid> =
        teacher_assignments_model::Model::list_active_primary_ids_in_course(db, course_id)
            .await?
            .into_iter()
            .collect();
    let course_subjects =
        course_subjects_model::Model::list_active_regular_for_course(db, course_id).await?;
    for course_subject in course_subjects {
        if assigned.contains(&course_subject.id) {
            continue;
        }
        insert_primary_assignment(db, course_subject.id, employee_id, today, now).await?;
    }
    Ok(())
}

pub(crate) async fn ensure_course_subject(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    subject_id: Uuid,
    report_card_order: Option<i32>,
    now: DateTimeWithTimeZone,
) -> Result<course_subjects_model::Model> {
    if let Some(existing) =
        course_subjects_model::Model::find_active_in_course_by_subject(db, course_id, subject_id)
            .await?
    {
        return Ok(existing);
    }
    course_subjects_model::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_id: ActiveValue::Set(course_id),
        subject_id: ActiveValue::Set(subject_id),
        weekly_hours: ActiveValue::Set(AUTO_WEEKLY_HOURS),
        report_card_order: ActiveValue::Set(report_card_order),
        subject_name_snapshot: ActiveValue::Set(None),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(db)
    .await
    .map_err(map_course_subject_unique)
}

#[must_use]
pub(crate) fn map_course_subject_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_course_subjects_course_subject_active") => errors::business_conflict(
            "course_subject_already_in_course",
            "This subject is already assigned to the course",
        ),
        _ => err.into(),
    }
}

#[must_use]
pub(crate) fn map_teacher_assignment_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_teacher_assignments_one_primary_active") => errors::business_conflict(
            "teacher_assignment_multiple_primary",
            "This course subject already has an active primary teacher",
        ),
        Some("ux_teacher_assignments_no_duplicate_active") => errors::business_conflict(
            "teacher_assignment_duplicate",
            "This employee already has an active assignment with this role",
        ),
        _ => err.into(),
    }
}

pub fn directory_enrollment_status_condition(historical: bool) -> Condition {
    if historical {
        enrollments_model::reportable_status_condition()
    } else {
        Condition::any().add(enrollments_model::Column::Status.eq(
            crate::models::_entities::sea_orm_active_enums::EnrollmentStatus::Active,
        ))
    }
}

pub async fn count_course_subjects_for_year_with_grading_regime(
    db: &impl ConnectionTrait,
    year_id: Uuid,
    regime: crate::models::_entities::sea_orm_active_enums::GradingRegimeType,
) -> Result<u64> {
    Ok(course_subjects_model::Entity::find()
        .filter(course_subjects_model::Column::DeletedAt.is_null())
        .join(
            JoinType::InnerJoin,
            crate::models::_entities::course_subjects::Relation::Courses.def(),
        )
        .filter(courses_model::Column::SchoolYearId.eq(year_id))
        .filter(courses_model::Column::DeletedAt.is_null())
        .join(JoinType::InnerJoin, crate::models::_entities::courses::Relation::AcademicLevels.def())
        .filter(academic_levels::Column::GradingRegime.eq(regime))
        .count(db)
        .await?)
}

pub async fn school_year_ids_for_courses(
    db: &impl ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<Vec<Uuid>> {
    Ok(courses_model::Entity::find()
        .filter(courses_model::Column::Id.is_in(course_ids.to_vec()))
        .all(db)
        .await?
        .into_iter()
        .map(|course| course.school_year_id)
        .collect())
}

pub async fn find_enrollment_by_id(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<Option<enrollments_model::Model>> {
    Ok(enrollments_model::Entity::find_by_id(id).one(db).await?)
}

pub async fn lock_enrollment_by_id(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<Option<enrollments_model::Model>> {
    Ok(enrollments_model::Entity::find_by_id(id)
        .lock_exclusive()
        .one(db)
        .await?)
}

pub async fn find_active_enrollment_in_course(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<Option<enrollments_model::Model>> {
    Ok(enrollments_model::Entity::find_by_id(id)
        .filter(enrollments_model::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_enrollments_by_ids(
    db: &impl ConnectionTrait,
    ids: &[Uuid],
) -> Result<Vec<enrollments_model::Model>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(enrollments_model::Entity::find()
        .filter(enrollments_model::Column::Id.is_in(ids.to_vec()))
        .filter(enrollments_model::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn count_reportable_enrollments_by_courses(
    db: &impl ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<HashMap<Uuid, usize>> {
    if course_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = enrollments_model::Entity::find()
        .filter(enrollments_model::Column::CourseId.is_in(course_ids.to_vec()))
        .filter(enrollments_model::reportable_status_condition())
        .filter(enrollments_model::Column::DeletedAt.is_null())
        .all(db)
        .await?;
    let mut counts: HashMap<Uuid, usize> = HashMap::new();
    for row in rows {
        *counts.entry(row.course_id).or_default() += 1;
    }
    Ok(counts)
}

pub async fn list_active_enrollments_for_course(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<Vec<enrollments_model::Model>> {
    Ok(enrollments_model::Entity::find()
        .filter(enrollments_model::Column::CourseId.eq(course_id))
        .filter(enrollments_model::Column::DeletedAt.is_null())
        .filter(enrollments_model::Column::Status.eq(
            crate::models::_entities::sea_orm_active_enums::EnrollmentStatus::Active,
        ))
        .all(db)
        .await?)
}

pub async fn list_reportable_enrollments_for_course(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<Vec<enrollments_model::Model>> {
    Ok(enrollments_model::Entity::find()
        .filter(enrollments_model::Column::CourseId.eq(course_id))
        .filter(enrollments_model::Column::DeletedAt.is_null())
        .filter(enrollments_model::reportable_status_condition())
        .all(db)
        .await?)
}

pub async fn find_live_enrollment(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<enrollments_model::Model> {
    Ok(enrollments_model::Model::find_live_by_id(db, id).await?)
}

pub async fn list_reportable_enrollments_with_people(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    offset: Option<u64>,
    limit: Option<u64>,
) -> Result<Vec<(enrollments_model::Model, students::Model, people::Model)>> {
    Ok(
        enrollments_model::Model::list_reportable_for_course_with_student(
            db, course_id, offset, limit,
        )
        .await?,
    )
}

pub async fn count_reportable_in_course(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<u64> {
    Ok(enrollments_model::Model::count_reportable_in_course(db, course_id).await?)
}

pub async fn find_active_course_by_id(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<Option<courses_model::Model>> {
    Ok(courses_model::Model::find_active_by_id(db, id).await.ok())
}

pub async fn find_active_course_with_level(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<(courses_model::Model, academic_levels::Model)> {
    Ok(courses_model::Model::find_active_with_level(db, id).await?)
}

pub async fn list_active_courses_for_year(
    db: &impl ConnectionTrait,
    year_id: Uuid,
) -> Result<Vec<courses_model::Model>> {
    Ok(courses_model::Model::list_active_for_year(db, year_id).await?)
}

pub async fn find_homeroom_course(
    db: &impl ConnectionTrait,
    employee_id: Uuid,
    year_id: Option<Uuid>,
) -> Result<Option<courses_model::Model>> {
    let mut query = courses_model::Entity::find()
        .filter(courses_model::Column::HomeroomTeacherId.eq(employee_id))
        .filter(courses_model::Column::DeletedAt.is_null());
    if let Some(year_id) = year_id {
        query = query.filter(courses_model::Column::SchoolYearId.eq(year_id));
    }
    Ok(query.one(db).await?)
}

pub async fn find_active_course_subject_by_id(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<Option<course_subjects_model::Model>> {
    Ok(course_subjects_model::Model::find_active_by_id(db, id)
        .await
        .ok())
}

pub async fn lock_course_subject_by_id(
    db: &impl ConnectionTrait,
    id: Uuid,
) -> Result<Option<course_subjects_model::Model>> {
    Ok(course_subjects_model::Entity::find_by_id(id)
        .lock_exclusive()
        .one(db)
        .await?)
}

pub async fn list_active_course_subjects_for_year(
    db: &impl ConnectionTrait,
    year_id: Uuid,
) -> Result<Vec<(course_subjects_model::Model, Option<courses_model::Model>)>> {
    Ok(course_subjects_model::Model::list_active_for_school_year(db, year_id).await?)
}

pub async fn list_active_course_subjects_by_ids(
    db: &impl ConnectionTrait,
    ids: &[Uuid],
) -> Result<Vec<(course_subjects_model::Model, Option<courses_model::Model>)>> {
    Ok(course_subjects_model::Model::list_active_by_ids(db, ids).await?)
}

pub async fn list_active_course_subjects_for_courses(
    db: &impl ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<Vec<(course_subjects_model::Model, Option<courses_model::Model>)>> {
    Ok(course_subjects_model::Model::list_active_for_courses(db, course_ids).await?)
}

pub async fn list_active_course_subjects_for_course(
    db: &impl ConnectionTrait,
    course_id: Uuid,
) -> Result<Vec<(course_subjects_model::Model, crate::models::subjects::Model)>> {
    Ok(course_subjects_model::Model::list_active_for_course(db, course_id).await?)
}
