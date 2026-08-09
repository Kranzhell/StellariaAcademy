use chrono::{DateTime, Utc};
use sea_orm::sea_query::{Alias, Expr, IntoTableRef, Query, TableRef, Value};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, Order,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::sea_orm_active_enums::{DocumentType, EmployeeType};
use crate::entities::{employees, guardians, people, student_guardians, students};

// ── Personas ──────────────────────────────────────────────────────────

pub async fn insert_person<C: ConnectionTrait>(
    db: &C,
    model: people::ActiveModel,
) -> Result<people::Model, AppError> {
    Ok(model.insert(db).await?)
}

/// Setea el email de una persona. El email es `citext` y la entidad lo marca
/// `#[sea_orm(ignore)]`, por lo que se usa `Expr::cust_with_values` con cast
/// `$1::citext` (parámetro parametrizado, mismo patrón que `identity` para
/// `users.email`).
pub async fn set_person_email<C: ConnectionTrait>(
    db: &C,
    person_id: Uuid,
    email: Option<&str>,
) -> Result<(), AppError> {
    let table: TableRef = (Alias::new("public"), Alias::new("people")).into_table_ref();
    let id_expr = Expr::value(person_id);

    let email_value = if let Some(em) = email {
        Expr::cust_with_values("$1::citext", vec![Value::from(em.to_string())])
    } else {
        Expr::value(Option::<String>::None)
    };

    let stmt = Query::update()
        .table(table)
        .value(Alias::new("email"), email_value)
        .and_where(Expr::col(Alias::new("id")).eq(&id_expr).into())
        .to_owned();
    db.execute(&stmt).await?;
    Ok(())
}
pub async fn find_person_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<people::Model>, AppError> {
    Ok(people::Entity::find_by_id(id)
        .filter(people::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn list_people(db: &DatabaseConnection) -> Result<Vec<people::Model>, AppError> {
    Ok(people::Entity::find()
        .filter(people::Column::DeletedAt.is_null())
        .order_by(people::Column::LastNames, Order::Asc)
        .order_by(people::Column::FirstNames, Order::Asc)
        .all(db)
        .await?)
}

/// Lista personas activas con paginación cursor-based. El caller debe
/// solicitar `fetch_limit` elementos (típicamente `effective_limit() + 1`)
/// para que [`crate::core::pagination::build_page`] detecte si hay página
/// siguiente. Ordena por `(created_at DESC, id DESC)`.
pub async fn list_people_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<people::Model>, AppError> {
    use sea_orm::sea_query::IntoCondition;

    let mut condition = people::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(people.created_at, people.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = people::Entity::find()
        .filter(condition)
        .order_by_desc(people::Column::CreatedAt)
        .order_by_desc(people::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn soft_delete_person<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = people::Entity::update_many()
        .col_expr(people::Column::DeletedAt, Expr::value(Some(now)))
        .filter(people::Column::Id.eq(id))
        .filter(people::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Actualiza una persona existente con un `ActiveModel` ya mutado por el
/// servicio. La llamada al backend traduce `DbErr` para preservar los
/// códigos estables de conflicto (`person_document_taken`).
pub async fn update_person<C: ConnectionTrait>(
    db: &C,
    model: people::ActiveModel,
) -> Result<people::Model, AppError> {
    Ok(model.update(db).await?)
}

pub async fn count_people_by_document<C: ConnectionTrait>(
    db: &C,
    document_type: DocumentType,
    document_number: &str,
) -> Result<u64, AppError> {
    let count = people::Entity::find()
        .filter(people::Column::DocumentType.eq(document_type))
        .filter(people::Column::DocumentNumber.eq(document_number))
        .filter(people::Column::DeletedAt.is_null())
        .count(db)
        .await?;
    Ok(count)
}

// ── Empleados ─────────────────────────────────────────────────────────

pub async fn insert_employee<C: ConnectionTrait>(
    db: &C,
    model: employees::ActiveModel,
) -> Result<employees::Model, AppError> {
    Ok(model.insert(db).await?)
}

/// Lista empleados activos con su persona, paginación cursor-based y
/// filtro opcional por `employee_type`. El caller debe solicitar
/// `fetch_limit` elementos (típicamente `effective_limit() + 1`) para
/// que [`crate::core::pagination::build_page`] detecte si hay página
/// siguiente. Ordena por `(employees.created_at DESC, employees.id DESC)`.
/// Usa `find_also_related` (sin N+1).
pub async fn list_employees_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
    employee_type: Option<EmployeeType>,
) -> Result<Vec<(employees::Model, Option<people::Model>)>, AppError> {
    use sea_orm::sea_query::IntoCondition;

    let mut condition = employees::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(employees.created_at, employees.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }
    if let Some(et) = employee_type {
        condition = condition.add(employees::Column::EmployeeType.eq(et));
    }

    let rows = employees::Entity::find()
        .filter(condition)
        .order_by_desc(employees::Column::CreatedAt)
        .order_by_desc(employees::Column::Id)
        .limit(fetch_limit)
        .find_also_related(people::Entity)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn find_employee_with_person_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<(employees::Model, Option<people::Model>)>, AppError> {
    Ok(employees::Entity::find_by_id(id)
        .filter(employees::Column::DeletedAt.is_null())
        .find_also_related(people::Entity)
        .one(db)
        .await?)
}

pub async fn soft_delete_employee<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = employees::Entity::update_many()
        .col_expr(employees::Column::DeletedAt, Expr::value(Some(now)))
        .filter(employees::Column::Id.eq(id))
        .filter(employees::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Actualiza un empleado existente con un `ActiveModel` ya mutado por el
/// servicio.
pub async fn update_employee<C: ConnectionTrait>(
    db: &C,
    model: employees::ActiveModel,
) -> Result<employees::Model, AppError> {
    Ok(model.update(db).await?)
}

pub async fn count_employees_by_code<C: ConnectionTrait>(
    db: &C,
    code: &str,
) -> Result<u64, AppError> {
    let count = employees::Entity::find()
        .filter(employees::Column::EmployeeCode.eq(code))
        .filter(employees::Column::DeletedAt.is_null())
        .count(db)
        .await?;
    Ok(count)
}

// ── Estudiantes ───────────────────────────────────────────────────────

pub async fn insert_student<C: ConnectionTrait>(
    db: &C,
    model: students::ActiveModel,
) -> Result<students::Model, AppError> {
    Ok(model.insert(db).await?)
}

/// Lista estudiantes activos con su persona, paginación cursor-based.
/// Ordena por `(students.created_at DESC, students.id DESC)`. Usa
/// `find_also_related` (sin N+1).
pub async fn list_students_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<(students::Model, Option<people::Model>)>, AppError> {
    use sea_orm::sea_query::IntoCondition;

    let mut condition = students::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(students.created_at, students.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = students::Entity::find()
        .filter(condition)
        .order_by_desc(students::Column::CreatedAt)
        .order_by_desc(students::Column::Id)
        .limit(fetch_limit)
        .find_also_related(people::Entity)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn find_student_with_person_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<(students::Model, Option<people::Model>)>, AppError> {
    Ok(students::Entity::find_by_id(id)
        .filter(students::Column::DeletedAt.is_null())
        .find_also_related(people::Entity)
        .one(db)
        .await?)
}

pub async fn find_student_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<students::Model>, AppError> {
    Ok(students::Entity::find_by_id(id)
        .filter(students::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn soft_delete_student<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = students::Entity::update_many()
        .col_expr(students::Column::DeletedAt, Expr::value(Some(now)))
        .filter(students::Column::Id.eq(id))
        .filter(students::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Actualiza un estudiante existente con un `ActiveModel` ya mutado por el
/// servicio.
pub async fn update_student<C: ConnectionTrait>(
    db: &C,
    model: students::ActiveModel,
) -> Result<students::Model, AppError> {
    Ok(model.update(db).await?)
}

pub async fn count_students_by_code<C: ConnectionTrait>(
    db: &C,
    code: &str,
) -> Result<u64, AppError> {
    let count = students::Entity::find()
        .filter(students::Column::StudentCode.eq(code))
        .filter(students::Column::DeletedAt.is_null())
        .count(db)
        .await?;
    Ok(count)
}

// ── Representantes ────────────────────────────────────────────────────

pub async fn insert_guardian<C: ConnectionTrait>(
    db: &C,
    model: guardians::ActiveModel,
) -> Result<guardians::Model, AppError> {
    Ok(model.insert(db).await?)
}

/// Lista representantes activos con su persona, paginación cursor-based.
/// Ordena por `(guardians.created_at DESC, guardians.id DESC)`. Usa
/// `find_also_related` (sin N+1).
pub async fn list_guardians_paginated<C: ConnectionTrait>(
    db: &C,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<(guardians::Model, Option<people::Model>)>, AppError> {
    use sea_orm::sea_query::IntoCondition;

    let mut condition = guardians::Column::DeletedAt.is_null().into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(guardians.created_at, guardians.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = guardians::Entity::find()
        .filter(condition)
        .order_by_desc(guardians::Column::CreatedAt)
        .order_by_desc(guardians::Column::Id)
        .limit(fetch_limit)
        .find_also_related(people::Entity)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn find_guardian_with_person_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<(guardians::Model, Option<people::Model>)>, AppError> {
    Ok(guardians::Entity::find_by_id(id)
        .filter(guardians::Column::DeletedAt.is_null())
        .find_also_related(people::Entity)
        .one(db)
        .await?)
}

pub async fn find_guardian_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<guardians::Model>, AppError> {
    Ok(guardians::Entity::find_by_id(id)
        .filter(guardians::Column::DeletedAt.is_null())
        .one(db)
        .await?)
}

pub async fn soft_delete_guardian<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<bool, AppError> {
    let result = guardians::Entity::update_many()
        .col_expr(guardians::Column::DeletedAt, Expr::value(Some(now)))
        .filter(guardians::Column::Id.eq(id))
        .filter(guardians::Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

/// Actualiza un representante existente con un `ActiveModel` ya mutado por
/// el servicio.
pub async fn update_guardian<C: ConnectionTrait>(
    db: &C,
    model: guardians::ActiveModel,
) -> Result<guardians::Model, AppError> {
    Ok(model.update(db).await?)
}

// ── Relación estudiante-representante ─────────────────────────────────

pub async fn link_guardian<C: ConnectionTrait>(
    db: &C,
    model: student_guardians::ActiveModel,
) -> Result<student_guardians::Model, AppError> {
    Ok(model.insert(db).await?)
}

pub async fn list_guardians_for_student(
    db: &DatabaseConnection,
    student_id: Uuid,
) -> Result<Vec<student_guardians::Model>, AppError> {
    Ok(student_guardians::Entity::find()
        .filter(student_guardians::Column::StudentId.eq(student_id))
        .all(db)
        .await?)
}

/// Lista las filas `student_guardians` activas de un estudiante, con
/// paginación cursor-based. Ordena por
/// `(student_guardians.created_at DESC, student_guardians.id DESC)`.
pub async fn list_student_guardians_paginated<C: ConnectionTrait>(
    db: &C,
    student_id: Uuid,
    cursor: Option<(DateTime<Utc>, Uuid)>,
    fetch_limit: u64,
) -> Result<Vec<student_guardians::Model>, AppError> {
    use sea_orm::sea_query::IntoCondition;

    let mut condition = student_guardians::Column::StudentId
        .eq(student_id)
        .into_condition();

    if let Some((ts, id)) = cursor {
        let filter = Expr::cust_with_values(
            "(student_guardians.created_at, student_guardians.id) < ($1::timestamptz, $2::uuid)",
            vec![Value::from(ts.naive_utc()), Value::from(id)],
        )
        .into_condition();
        condition = condition.add(filter);
    }

    let rows = student_guardians::Entity::find()
        .filter(condition)
        .order_by_desc(student_guardians::Column::CreatedAt)
        .order_by_desc(student_guardians::Column::Id)
        .limit(fetch_limit)
        .all(db)
        .await?;

    Ok(rows)
}

pub async fn unlink_guardian<C: ConnectionTrait>(
    db: &C,
    student_id: Uuid,
    guardian_id: Uuid,
) -> Result<bool, AppError> {
    let result = student_guardians::Entity::delete_many()
        .filter(student_guardians::Column::StudentId.eq(student_id))
        .filter(student_guardians::Column::GuardianId.eq(guardian_id))
        .exec(db)
        .await?;
    Ok(result.rows_affected > 0)
}

pub async fn count_primary_guardians_for_student<C: ConnectionTrait>(
    db: &C,
    student_id: Uuid,
) -> Result<u64, AppError> {
    let count = student_guardians::Entity::find()
        .filter(student_guardians::Column::StudentId.eq(student_id))
        .filter(student_guardians::Column::IsPrimary.eq(true))
        .count(db)
        .await?;
    Ok(count)
}
