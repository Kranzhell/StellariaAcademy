use chrono::{DateTime, Utc};
use sea_orm::prelude::Decimal;
use sea_orm::sea_query::{Expr, IntoCondition, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::sea_orm_active_enums::GradingScaleType;
use crate::entities::{
    academic_audit_logs, enrollments, evaluations, student_evaluation_grades, term_subject_results,
};

// ── Evaluations ────────────────────────────────────────────────────────

pub async fn insert_evaluation<C: ConnectionTrait>(
    db: &C,
    model: evaluations::ActiveModel,
) -> Result<evaluations::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_evaluation_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<evaluations::Model>, AppError> {
    Ok(evaluations::Entity::find_by_id(id)
        .filter(evaluations::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_course_subject_in_course<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    course_id: Uuid,
) -> Result<Option<crate::entities::course_subjects::Model>, AppError> {
    Ok(
        crate::entities::course_subjects::Entity::find_by_id(course_subject_id)
            .filter(crate::entities::course_subjects::Column::CourseId.eq(course_id))
            .filter(crate::entities::course_subjects::Column::DeletedAt.is_null())
            .one(db)
            .await?,
    )
}

pub async fn find_term_in_school_year<C: ConnectionTrait>(
    db: &C,
    term_id: Uuid,
    school_year_id: Uuid,
) -> Result<Option<crate::entities::academic_terms::Model>, AppError> {
    Ok(crate::entities::academic_terms::Entity::find_by_id(term_id)
        .filter(crate::entities::academic_terms::Column::SchoolYearId.eq(school_year_id))
        .one(db)
        .await?)
}

pub async fn find_course_subject_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::course_subjects::Model>, AppError> {
    Ok(crate::entities::course_subjects::Entity::find_by_id(id)
        .filter(crate::entities::course_subjects::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_term_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::academic_terms::Model>, AppError> {
    Ok(crate::entities::academic_terms::Entity::find_by_id(id)
        .one(db)
        .await?)
}

pub async fn find_teacher_assignment_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::teacher_assignments::Model>, AppError> {
    Ok(crate::entities::teacher_assignments::Entity::find_by_id(id)
        .filter(crate::entities::teacher_assignments::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

/// Suma de `weight_percentage` de las evaluaciones activas de un par
/// `(course_subject_id, term_id)`. Excluye la evaluación con id
/// `exclude_id` para permitir actualizaciones que mantienen el peso.
///
/// Implementación: una sola consulta que devuelve las filas activas; la
/// suma se hace en memoria. Es O(N) en el número de evaluaciones del
/// par, no N+1 (no se ejecuta una consulta por fila).
pub async fn sum_active_weights<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    term_id: Uuid,
    exclude_id: Option<Uuid>,
) -> Result<Decimal, AppError> {
    let rows = evaluations::Entity::find()
        .filter(evaluations::Column::CourseSubjectId.eq(course_subject_id))
        .filter(evaluations::Column::TermId.eq(term_id))
        .filter(evaluations::Column::DeletedAt.is_null())
        .all(db)
        .await?;

    let mut sum = Decimal::ZERO;
    for row in rows {
        if let Some(eid) = exclude_id
            && row.id == eid
        {
            continue;
        }
        if let Some(w) = row.weight_percentage {
            sum += w;
        }
    }
    Ok(sum)
}

pub async fn list_evaluations_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    course_subject_id: Option<Uuid>,
    term_id: Option<Uuid>,
    status: Option<crate::entities::sea_orm_active_enums::EvaluationStatus>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<evaluations::Model>, AppError> {
    let mut condition = evaluations::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(evaluations.created_at, evaluations.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(cs) = course_subject_id {
        condition = condition.add(evaluations::Column::CourseSubjectId.eq(cs));
    }
    if let Some(t) = term_id {
        condition = condition.add(evaluations::Column::TermId.eq(t));
    }
    if let Some(s) = status {
        condition = condition.add(evaluations::Column::Status.eq(s));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition = condition.add(evaluations::Column::CourseSubjectId.is_in(ids.iter().copied()));
    }

    let rows = evaluations::Entity::find()
        .filter(condition)
        .order_by_desc(evaluations::Column::CreatedAt)
        .order_by_desc(evaluations::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_course_subjects_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<crate::entities::course_subjects::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(crate::entities::course_subjects::Entity::find()
        .filter(crate::entities::course_subjects::Column::Id.is_in(ids))
        .filter(crate::entities::course_subjects::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn list_terms_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<crate::entities::academic_terms::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(crate::entities::academic_terms::Entity::find()
        .filter(crate::entities::academic_terms::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

pub async fn soft_delete_evaluation<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = evaluations::Entity::update_many()
        .col_expr(evaluations::Column::DeletedAt, Expr::value(Some(now)))
        .filter(evaluations::Column::Id.eq(id))
        .filter(evaluations::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Audit log ──────────────────────────────────────────────────────────

pub async fn insert_audit_log<C: ConnectionTrait>(
    db: &C,
    entry: &crate::modules::grading::dto::AuditEntry<'_>,
) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let model = academic_audit_logs::ActiveModel {
        id: Set(Uuid::new_v4()),
        actor_user_id: Set(entry.actor_user_id),
        actor_employee_id: Set(entry.actor_employee_id),
        entity_table: Set(entry.entity_table.to_string()),
        entity_id: Set(entry.entity_id),
        action: Set(entry.action.to_string()),
        before_data: Set(entry.before_data.clone()),
        after_data: Set(entry.after_data.clone()),
        reason: Set(entry.reason.map(|s| s.to_string())),
        occurred_at: Set(now),
    };
    model.insert(db).await?;
    Ok(())
}

// ── Student evaluation grades ──────────────────────────────────────────

pub async fn insert_grade<C: ConnectionTrait>(
    db: &C,
    model: student_evaluation_grades::ActiveModel,
) -> Result<student_evaluation_grades::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_grade_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<student_evaluation_grades::Model>, AppError> {
    Ok(student_evaluation_grades::Entity::find_by_id(id)
        .one(db)
        .await?)
}

pub async fn find_active_grade_for_pair<C: ConnectionTrait>(
    db: &C,
    enrollment_id: Uuid,
    evaluation_id: Uuid,
) -> Result<Option<student_evaluation_grades::Model>, AppError> {
    Ok(student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::EnrollmentId.eq(enrollment_id))
        .filter(student_evaluation_grades::Column::EvaluationId.eq(evaluation_id))
        .filter(student_evaluation_grades::Column::VoidedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_enrollment_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<enrollments::Model>, AppError> {
    Ok(enrollments::Entity::find_by_id(id)
        .filter(enrollments::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn find_employee_active<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<crate::entities::employees::Model>, AppError> {
    Ok(crate::entities::employees::Entity::find_by_id(id)
        .filter(crate::entities::employees::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_grades_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    enrollment_id: Option<Uuid>,
    evaluation_id: Option<Uuid>,
    course_subject_id: Option<Uuid>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<student_evaluation_grades::Model>, AppError> {
    let mut condition = student_evaluation_grades::Column::VoidedAt
        .is_null()
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(student_evaluation_grades.graded_at, student_evaluation_grades.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(e) = enrollment_id {
        condition = condition.add(student_evaluation_grades::Column::EnrollmentId.eq(e));
    }
    if let Some(ev) = evaluation_id {
        condition = condition.add(student_evaluation_grades::Column::EvaluationId.eq(ev));
    }
    if let Some(cs) = course_subject_id {
        condition = condition.add(student_evaluation_grades::Column::CourseSubjectId.eq(cs));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition = condition
            .add(student_evaluation_grades::Column::CourseSubjectId.is_in(ids.iter().copied()));
    }

    let rows = student_evaluation_grades::Entity::find()
        .filter(condition)
        .order_by_desc(student_evaluation_grades::Column::GradedAt)
        .order_by_desc(student_evaluation_grades::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

/// Devuelve los IDs de `enrollments` cuya fila está vigente (`status` en
/// `('active', 'promoted')`, `deleted_at IS NULL`) y pertenece a un
/// curso del año escolar activo cuyo `homeroom_teacher_id` es el
/// empleado dado. Usado por el filtro de homeroom-view en `Grade*`:
/// una nota o consolidado cuya `course_subject_id` solo entra por
/// homeroom-view debe pasar también por esta verificación, porque la
/// visibilidad del guía se desvanece si el estudiante cambia de
/// curso (ADR-0010 D5-bis.2).
pub async fn list_active_enrollments_in_teacher_courses<C: ConnectionTrait>(
    db: &C,
    enrollment_ids: Vec<Uuid>,
    teacher_employee_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    use crate::entities::sea_orm_active_enums::EnrollmentStatus;
    use crate::entities::{courses, enrollments};

    if enrollment_ids.is_empty() {
        return Ok(Vec::new());
    }

    let ids = enrollments::Entity::find()
        .select_only()
        .column(enrollments::Column::Id)
        .filter(enrollments::Column::Id.is_in(enrollment_ids))
        .filter(
            enrollments::Column::Status
                .is_in([EnrollmentStatus::Active, EnrollmentStatus::Promoted]),
        )
        .filter(enrollments::Column::DeletedAt.is_null())
        .inner_join(courses::Entity)
        .filter(courses::Column::HomeroomTeacherId.eq(teacher_employee_id))
        .filter(courses::Column::DeletedAt.is_null())
        .into_tuple::<Uuid>()
        .all(db)
        .await?;

    Ok(ids)
}

pub async fn list_evaluations_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<evaluations::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(evaluations::Entity::find()
        .filter(evaluations::Column::Id.is_in(ids))
        .filter(evaluations::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

pub async fn void_grade<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    voided_by_employee_id: Option<Uuid>,
    void_reason: &str,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = student_evaluation_grades::Entity::update_many()
        .col_expr(
            student_evaluation_grades::Column::VoidedAt,
            Expr::value(Some(now)),
        )
        .col_expr(
            student_evaluation_grades::Column::VoidedByEmployeeId,
            Expr::value(voided_by_employee_id),
        )
        .col_expr(
            student_evaluation_grades::Column::VoidReason,
            Expr::value(Some(void_reason.to_string())),
        )
        .filter(student_evaluation_grades::Column::Id.eq(id))
        .filter(student_evaluation_grades::Column::VoidedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

// ── Term subject results ──────────────────────────────────────────────

pub async fn insert_term_result<C: ConnectionTrait>(
    db: &C,
    model: term_subject_results::ActiveModel,
) -> Result<term_subject_results::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn find_term_result_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<term_subject_results::Model>, AppError> {
    Ok(term_subject_results::Entity::find_by_id(id).one(db).await?)
}

pub async fn find_term_result_by_triple<C: ConnectionTrait>(
    db: &C,
    enrollment_id: Uuid,
    course_subject_id: Uuid,
    term_id: Uuid,
) -> Result<Option<term_subject_results::Model>, AppError> {
    Ok(term_subject_results::Entity::find()
        .filter(term_subject_results::Column::EnrollmentId.eq(enrollment_id))
        .filter(term_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .filter(term_subject_results::Column::TermId.eq(term_id))
        .one(db)
        .await?)
}

pub async fn list_term_results_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    enrollment_id: Option<Uuid>,
    course_subject_id: Option<Uuid>,
    term_id: Option<Uuid>,
    scope_course_subject_ids: Option<&[Uuid]>,
) -> Result<Vec<term_subject_results::Model>, AppError> {
    let mut condition = term_subject_results::Column::ClosedAt
        .is_null()
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(term_subject_results.calculated_at, term_subject_results.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(e) = enrollment_id {
        condition = condition.add(term_subject_results::Column::EnrollmentId.eq(e));
    }
    if let Some(cs) = course_subject_id {
        condition = condition.add(term_subject_results::Column::CourseSubjectId.eq(cs));
    }
    if let Some(t) = term_id {
        condition = condition.add(term_subject_results::Column::TermId.eq(t));
    }
    if let Some(ids) = scope_course_subject_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        condition =
            condition.add(term_subject_results::Column::CourseSubjectId.is_in(ids.iter().copied()));
    }

    let rows = term_subject_results::Entity::find()
        .filter(condition)
        .order_by_desc(term_subject_results::Column::CalculatedAt)
        .order_by_desc(term_subject_results::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn list_enrollments_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: Vec<Uuid>,
) -> Result<Vec<enrollments::Model>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(enrollments::Entity::find()
        .filter(enrollments::Column::Id.is_in(ids))
        .filter(enrollments::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

// ── Gradebook helpers (Iter 22) ────────────────────────────────────────

/// Devuelve la `grading_scale` activa del `course_subject` dado. Es el
/// helper que `services` invoca para validar `scale_mismatch` per
/// ADR-0011 §D4. La consulta es O(1) con el índice primario.
pub async fn find_course_subject_grading_scale<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
) -> Result<Option<GradingScaleType>, AppError> {
    use crate::entities::course_subjects;
    Ok(course_subjects::Entity::find_by_id(course_subject_id)
        .filter(course_subjects::Column::DeletedAt.is_null())
        .select_only()
        .column(course_subjects::Column::GradingScale)
        .into_tuple::<GradingScaleType>()
        .one(db)
        .await?)
}

/// Carga los `student_evaluation_grades` activos para todas las
/// parejas `(evaluation_id, enrollment_id)` del par
/// `(course_subject_id, term_id)`. Una sola query batch — evita N+1 al
/// componer el `GradebookResponse`.
pub async fn list_grades_for_gradebook<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    evaluation_ids: &[Uuid],
    enrollment_ids: &[Uuid],
) -> Result<Vec<student_evaluation_grades::Model>, AppError> {
    if evaluation_ids.is_empty() || enrollment_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::CourseSubjectId.eq(course_subject_id))
        .filter(
            student_evaluation_grades::Column::EvaluationId.is_in(evaluation_ids.iter().copied()),
        )
        .filter(
            student_evaluation_grades::Column::EnrollmentId.is_in(enrollment_ids.iter().copied()),
        )
        .filter(student_evaluation_grades::Column::VoidedAt.is_null())
        .all(db)
        .await?)
}

/// Carga todos los `enrollments` activos (`status ∈ {active,
/// promoted}`) para el `course_id` dado. El caller es responsable de
/// restringir al año escolar activo si la consulta cruza años (el
/// `/gradebook` ya filtra por `course_subject_id` que vive en un solo
/// año).
pub async fn list_active_enrollments_for_course<C: ConnectionTrait>(
    db: &C,
    course_id: Uuid,
) -> Result<Vec<enrollments::Model>, AppError> {
    use crate::entities::sea_orm_active_enums::EnrollmentStatus;

    Ok(enrollments::Entity::find()
        .filter(enrollments::Column::CourseId.eq(course_id))
        .filter(enrollments::Column::DeletedAt.is_null())
        .filter(
            enrollments::Column::Status
                .is_in([EnrollmentStatus::Active, EnrollmentStatus::Promoted]),
        )
        .all(db)
        .await?)
}

/// Devuelve los ids de `student` y los datos personales para los
/// `student_id`s dados. Usado para construir las columnas "estudiante"
/// del gradebook (un solo JOIN batch).
pub async fn list_student_person_data_for_enrollments<C: ConnectionTrait>(
    db: &C,
    enrollment_ids: &[Uuid],
) -> Result<Vec<StudentForGradebook>, AppError> {
    use crate::entities::{people, students};

    if enrollment_ids.is_empty() {
        return Ok(Vec::new());
    }
    // Selecciona `student.id`, `student_code`, `person.first_names`,
    // `person.last_names` para los estudiantes de los `enrollment_id`
    // dados. Una sola query con JOINs (no N+1).
    Ok(students::Entity::find()
        .select_only()
        .column(students::Column::Id)
        .column(students::Column::StudentCode)
        .column_as(people::Column::FirstNames, "first_names")
        .column_as(people::Column::LastNames, "last_names")
        .inner_join(crate::entities::enrollments::Entity)
        .inner_join(people::Entity)
        .filter(crate::entities::enrollments::Column::Id.is_in(enrollment_ids.iter().copied()))
        .filter(crate::entities::enrollments::Column::DeletedAt.is_null())
        .into_model::<StudentForGradebook>()
        .all(db)
        .await?)
}

#[derive(Debug, sea_orm::FromQueryResult)]
pub struct StudentForGradebook {
    pub id: Uuid,
    pub student_code: Option<String>,
    pub first_names: Option<String>,
    pub last_names: Option<String>,
}

/// Devuelve los `course_subjects` activos del docente según su
/// `TeacherScope` (`base ∪ homeroom-only`). Una sola query batch.
/// Los campos derivados (`course_section`, `subject_name`,
/// `course_stage`) los enriquece `services::my_scope` con 3 queries
/// batch adicionales (courses + subjects + academic_levels). El JOIN
/// de 3 tablas no se soporta vía `inner_join` directo en SeaORM sin
/// una relación `Related` entre `course_subjects` y `academic_levels`.
pub async fn list_course_subjects_in_scope<C: ConnectionTrait>(
    db: &C,
    scope_course_subject_ids: &[Uuid],
) -> Result<Vec<crate::entities::course_subjects::Model>, AppError> {
    use crate::entities::course_subjects;

    if scope_course_subject_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(course_subjects::Entity::find()
        .filter(course_subjects::Column::Id.is_in(scope_course_subject_ids.iter().copied()))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

/// Devuelve las filas de `courses` (id, section, academic_level_id)
/// para los `course_id`s dados en una sola query.
pub async fn list_courses_meta_by_ids<C: ConnectionTrait>(
    db: &C,
    course_ids: &[Uuid],
) -> Result<Vec<crate::entities::courses::Model>, AppError> {
    use crate::entities::courses;

    if course_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(courses::Entity::find()
        .filter(courses::Column::Id.is_in(course_ids.iter().copied()))
        .filter(courses::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

/// Devuelve las filas de `subjects` (id, name) para los `subject_id`s
/// dados en una sola query.
pub async fn list_subjects_meta_by_ids<C: ConnectionTrait>(
    db: &C,
    subject_ids: &[Uuid],
) -> Result<Vec<crate::entities::subjects::Model>, AppError> {
    use crate::entities::subjects;

    if subject_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(subjects::Entity::find()
        .filter(subjects::Column::Id.is_in(subject_ids.iter().copied()))
        .filter(subjects::Column::DeletedAt.is_null())
        .all(db)
        .await?)
}

/// Devuelve las filas de `academic_levels` (id, stage, name) para los
/// `academic_level_id`s dados en una sola query.
pub async fn list_academic_levels_meta_by_ids<C: ConnectionTrait>(
    db: &C,
    academic_level_ids: &[Uuid],
) -> Result<Vec<crate::entities::academic_levels::Model>, AppError> {
    use crate::entities::academic_levels;

    if academic_level_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(academic_levels::Entity::find()
        .filter(academic_levels::Column::Id.is_in(academic_level_ids.iter().copied()))
        .all(db)
        .await?)
}

/// Devuelve los `evaluations` activas del par `(course_subject_id,
/// term_id)`, con la salvedad de que `draft` se incluye sólo si
/// `created_by_employee_id = teacher_employee_id` (i.e. sólo se
/// exponen los drafts propios del docente). El docente **no** ve los
/// drafts ajenos.
pub async fn list_evaluations_for_gradebook<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    term_id: Uuid,
    teacher_employee_id: Option<Uuid>,
) -> Result<Vec<evaluations::Model>, AppError> {
    use sea_orm::sea_query::Expr;
    let mut q = evaluations::Entity::find()
        .filter(evaluations::Column::CourseSubjectId.eq(course_subject_id))
        .filter(evaluations::Column::TermId.eq(term_id))
        .filter(evaluations::Column::DeletedAt.is_null());

    // `cancelled` se excluye siempre; `draft` se incluye solo si es
    // propio del docente.
    if let Some(emp_id) = teacher_employee_id {
        // (status != 'cancelled') AND (status != 'draft' OR created_by_employee_id = emp_id)
        q = q.filter(
            Expr::cust_with_values(
                "(evaluations.status <> 'cancelled'::evaluation_status \
                   AND (evaluations.status <> 'draft'::evaluation_status \
                        OR evaluations.created_by_employee_id = $1::uuid))",
                vec![Value::from(emp_id)],
            )
            .into_condition(),
        );
    } else {
        // Superusuario: `cancelled` se excluye; el resto se incluye.
        q = q.filter(
            Expr::cust_with_values(
                "evaluations.status <> 'cancelled'::evaluation_status",
                Vec::<Value>::new(),
            )
            .into_condition(),
        );
    }
    Ok(q.order_by_asc(evaluations::Column::EvaluationNumber)
        .all(db)
        .await?)
}

/// Devuelve el `term_subject_results` abierto (si existe) para
/// `(course_subject_id, term_id)`. El gradebook lo expone como
/// `term_result` (puede ser null).
pub async fn find_term_result_for_gradebook<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
    term_id: Uuid,
) -> Result<Option<term_subject_results::Model>, AppError> {
    Ok(term_subject_results::Entity::find()
        .filter(term_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .filter(term_subject_results::Column::TermId.eq(term_id))
        .one(db)
        .await?)
}

/// Devuelve los `academic_terms` activos (`is_archived = false`)
/// asociados al `course_subject` dado a través del `school_year_id`
/// de su `course`. Usado por `MyScopeResponse.available_terms`.
///
/// Implementación en dos pasos para evitar un join de 3 tablas que
/// el código generado de SeaORM no soporta vía `inner_join` directo
/// (no hay relación `academic_terms → course_subjects` derivada).
pub async fn list_terms_for_course_subject<C: ConnectionTrait>(
    db: &C,
    course_subject_id: Uuid,
) -> Result<Vec<crate::entities::academic_terms::Model>, AppError> {
    use crate::entities::{academic_terms, course_subjects, courses, school_years};

    let course_id: Option<Uuid> = course_subjects::Entity::find_by_id(course_subject_id)
        .filter(course_subjects::Column::DeletedAt.is_null())
        .select_only()
        .column(courses::Column::Id)
        .inner_join(courses::Entity)
        .into_tuple::<Uuid>()
        .one(db)
        .await?;
    let Some(course_id) = course_id else {
        return Ok(Vec::new());
    };

    let school_year_id: Option<Uuid> = courses::Entity::find_by_id(course_id)
        .select_only()
        .column(courses::Column::SchoolYearId)
        .into_tuple::<Uuid>()
        .one(db)
        .await?;
    let Some(school_year_id) = school_year_id else {
        return Ok(Vec::new());
    };

    Ok(academic_terms::Entity::find()
        .inner_join(school_years::Entity)
        .filter(school_years::Column::Id.eq(school_year_id))
        .filter(school_years::Column::IsArchived.eq(false))
        .order_by_asc(academic_terms::Column::TermNumber)
        .all(db)
        .await?)
}
