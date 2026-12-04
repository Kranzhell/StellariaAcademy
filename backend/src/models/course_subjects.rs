
pub use super::_entities::course_subjects::{ActiveModel, Column, Entity, Model};
use loco_rs::model::query::{PageResponse, PaginationQuery, fetch_page};
use loco_rs::prelude::*;
use sea_orm::{
    QuerySelect,
    entity::prelude::*,
    sea_query::{CaseStatement, Expr},
};

use super::courses;
use super::subjects;

pub type CourseSubjects = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

impl Model {
    #[must_use]
    pub fn display_name(&self, subject: &subjects::Model) -> String {
        self.subject_name_snapshot
            .clone()
            .unwrap_or_else(|| subject.name.clone())
    }

    pub async fn find_active_by_id(db: &impl ConnectionTrait, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn find_active_in_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        course_subject_id: Uuid,
    ) -> ModelResult<Self> {
        Entity::find_by_id(course_subject_id)
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    pub async fn find_active_in_course_by_subject(
        db: &impl ConnectionTrait,
        course_id: Uuid,
        subject_id: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::SubjectId.eq(subject_id))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?)
    }

    pub async fn paginate_active_for_course(
        db: &DatabaseConnection,
        course_id: Uuid,
        query: &PaginationQuery,
    ) -> Result<PageResponse<(Self, Option<subjects::Model>)>> {
        let select = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(subjects::Entity)
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id);
        fetch_page(db, select, query).await
    }

    pub async fn list_active_for_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<Vec<(Self, subjects::Model)>> {
        let rows = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(subjects::Entity)
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(course_subject, subject)| {
                subject.map(|subject| (course_subject, subject))
            })
            .collect())
    }

    pub async fn list_active_regular_for_course(
        db: &impl ConnectionTrait,
        course_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        let rows = Entity::find()
            .filter(Column::CourseId.eq(course_id))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(subjects::Entity)
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .filter(|(_, subject)| {
                subject
                    .as_ref()
                    .is_some_and(|subject| !subject.is_specialty)
            })
            .map(|(course_subject, _)| course_subject)
            .collect())
    }

    pub async fn list_active_for_school_year(
        db: &impl ConnectionTrait,
        school_year_id: Uuid,
    ) -> ModelResult<Vec<(Self, Option<courses::Model>)>> {
        Ok(Entity::find()
            .filter(Column::DeletedAt.is_null())
            .find_also_related(courses::Entity)
            .filter(courses::Column::SchoolYearId.eq(school_year_id))
            .filter(courses::Column::DeletedAt.is_null())
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    pub async fn list_active_by_ids(
        db: &impl ConnectionTrait,
        ids: &[Uuid],
    ) -> ModelResult<Vec<(Self, Option<courses::Model>)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::Id.is_in(ids.to_vec()))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(courses::Entity)
            .filter(courses::Column::DeletedAt.is_null())
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }

    pub async fn list_active_for_courses(
        db: &impl ConnectionTrait,
        course_ids: &[Uuid],
    ) -> ModelResult<Vec<(Self, Option<courses::Model>)>> {
        if course_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Entity::find()
            .filter(Column::CourseId.is_in(course_ids.to_vec()))
            .filter(Column::DeletedAt.is_null())
            .find_also_related(courses::Entity)
            .filter(courses::Column::DeletedAt.is_null())
            .order_by_asc(Column::ReportCardOrder)
            .order_by_asc(Column::Id)
            .all(db)
            .await?)
    }
}

pub(crate) async fn freeze_subject_names_for_year(
    db: &impl ConnectionTrait,
    school_year_id: Uuid,
) -> ModelResult<usize> {
    let course_ids: Vec<Uuid> = courses::Entity::find()
        .select_only()
        .column(courses::Column::Id)
        .filter(courses::Column::SchoolYearId.eq(school_year_id))
        .filter(courses::Column::DeletedAt.is_null())
        .into_tuple()
        .all(db)
        .await?;
    if course_ids.is_empty() {
        return Ok(0);
    }

    let pairs: Vec<(Uuid, String)> = Entity::find()
        .filter(Column::CourseId.is_in(course_ids))
        .filter(Column::DeletedAt.is_null())
        .find_also_related(subjects::Entity)
        .all(db)
        .await?
        .into_iter()
        .filter_map(|(course_subject, subject)| {
            subject.map(|subject| (course_subject.id, subject.name))
        })
        .collect();
    if pairs.is_empty() {
        return Ok(0);
    }

    let mut case = CaseStatement::new();
    for (id, name) in &pairs {
        case = case.case(Column::Id.eq(*id), Expr::value(name.clone()));
    }
    case = case.finally(Expr::col(Column::SubjectNameSnapshot));

    let affected = Entity::update_many()
        .col_expr(Column::SubjectNameSnapshot, case.into())
        .filter(Column::Id.is_in(pairs.iter().map(|(id, _)| *id).collect::<Vec<_>>()))
        .exec(db)
        .await?
        .rows_affected;
    Ok(usize::try_from(affected).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_prefiere_el_snapshot_y_cae_al_catalogo() {
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        let subject = subjects::Model {
            id: Uuid::from_u128(1),
            code: None,
            name: "Nombre actual".to_owned(),
            is_specialty: false,
            report_card_order: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
            applies_to_preschool: false,
            applies_to_primary: true,
        };
        let mut course_subject = Model {
            id: Uuid::from_u128(2),
            course_id: Uuid::from_u128(3),
            subject_id: subject.id,
            weekly_hours: 4,
            report_card_order: None,
            subject_name_snapshot: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        assert_eq!(course_subject.display_name(&subject), "Nombre actual");
        course_subject.subject_name_snapshot = Some("Nombre congelado".to_owned());
        assert_eq!(course_subject.display_name(&subject), "Nombre congelado");
    }
}
