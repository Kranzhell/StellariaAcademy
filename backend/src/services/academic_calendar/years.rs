//! Casos de uso del calendario académico: años escolares.

use std::collections::HashMap;

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter, TransactionTrait,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::SchoolYearStatus,
        academic_terms::{self, ActiveModel as TermActive},
        course_subjects,
        school_years::{ActiveModel as SchoolYearActive, Model as SchoolYear},
    },
    services::{
        audit::{self, AuditActor, action},
        enrollments::year_close,
        grading,
    },
    views::{
        academic_calendar::{
            CreateSchoolYearRequest, ListSchoolYearsQuery, SchoolYearResponse,
            UpdateSchoolYearRequest, YearCloseImpactResponse, YearCloseProjected,
            YearCloseUnresolvedEnrollment, parse_status, status_to_str,
        },
        common::Page,
        grading::AnnualCalculationResponse,
    },
};

/// Conteo de lapsos por año en una sola consulta agregada (`GROUP BY`).
///
/// Un año sin lapsos no aparece en el resultado y se interpreta como `(0, 0)`
/// en el llamador. Cero N+1: una única consulta para toda la página.
async fn term_counts_by_year(
    db: &impl ConnectionTrait,
    year_ids: &[Uuid],
) -> Result<HashMap<Uuid, (u8, u8)>> {
    if year_ids.is_empty() {
        return Ok(HashMap::new());
    }
    // Los literales son `int4`: `SUM(int4)` devuelve `int8` (i64) en
    // PostgreSQL, mientras que `SUM(int8)` devolvería `numeric`.
    let open_terms: Expr = Expr::case(
        sea_orm::ColumnTrait::eq(&academic_terms::Column::IsOpen, true),
        Expr::value(1_i32),
    )
    .finally(Expr::value(0_i32))
    .into();
    let rows: Vec<(Uuid, i64, i64)> = academic_terms::Entity::find()
        .select_only()
        .column(academic_terms::Column::SchoolYearId)
        .column_as(
            sea_orm::ExprTrait::count(Expr::col(academic_terms::Column::Id)),
            "term_count",
        )
        .column_as(sea_orm::ExprTrait::sum(open_terms), "open_terms")
        .filter(academic_terms::Column::SchoolYearId.is_in(year_ids.to_vec()))
        .group_by(academic_terms::Column::SchoolYearId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(year_id, total, open)| {
            (
                year_id,
                (
                    u8::try_from(total).unwrap_or(u8::MAX),
                    u8::try_from(open).unwrap_or(u8::MAX),
                ),
            )
        })
        .collect())
}

/// Respuesta de un año con sus conteos de lapsos (1 consulta agregada).
async fn response_with_counts(
    db: &DatabaseConnection,
    year: &SchoolYear,
) -> Result<SchoolYearResponse> {
    let counts = term_counts_by_year(db, &[year.id]).await?;
    let (term_count, open_terms) = counts.get(&year.id).copied().unwrap_or((0, 0));
    Ok(SchoolYearResponse::with_term_counts(
        year, term_count, open_terms,
    ))
}

/// Payload completo para persistir un año escolar y sus tres lapsos.
pub async fn create(ctx: &AppContext, req: &CreateSchoolYearRequest) -> Result<SchoolYearResponse> {
    let code = format!("{}-{}", req.year_start, req.year_start + 1);
    let name = format!("Año Escolar {code}");

    let start_date = req.start_date.unwrap_or_else(|| date(req.year_start, 9, 1));
    let end_date = req
        .end_date
        .unwrap_or_else(|| date(req.year_start + 1, 7, 31));
    if end_date <= start_date {
        return Err(errors::validation_error(
            "end_date must be greater than start_date",
        ));
    }

    if SchoolYear::find_by_code(&ctx.db, &code).await?.is_some() {
        return Err(errors::business_conflict(
            "school_year_code_taken",
            format!("A school year with code '{code}' already exists"),
        ));
    }
    if SchoolYear::find_overlapping(&ctx.db, start_date, end_date, None)
        .await?
        .is_some()
    {
        return Err(errors::business_conflict(
            "school_year_overlap",
            "The date range overlaps with an existing school year",
        ));
    }

    let terms = default_terms(req.year_start, start_date, end_date)?;
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;

    let year = SchoolYearActive {
        id: ActiveValue::Set(Uuid::new_v4()),
        code: ActiveValue::Set(code),
        name: ActiveValue::Set(name),
        start_date: ActiveValue::Set(start_date),
        end_date: ActiveValue::Set(end_date),
        status: ActiveValue::Set(SchoolYearStatus::Planned),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
    }
    .insert(&txn)
    .await?;

    // Los tres lapsos oficiales se crean siempre junto con el año, en la misma
    // transacción; no hay endpoints para crearlos ni eliminarlos.
    for (idx, (term_start, term_end)) in terms.iter().enumerate() {
        let term_number = i16::try_from(idx + 1).expect("tres lapsos caben en i16");
        TermActive {
            id: ActiveValue::Set(Uuid::new_v4()),
            school_year_id: ActiveValue::Set(year.id),
            term_number: ActiveValue::Set(term_number),
            name: ActiveValue::Set(Some(term_name(term_number).to_string())),
            start_date: ActiveValue::Set(*term_start),
            end_date: ActiveValue::Set(*term_end),
            is_open: ActiveValue::Set(false),
            force_open: ActiveValue::Set(false),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
        }
        .insert(&txn)
        .await?;
    }

    txn.commit().await?;
    response_with_counts(&ctx.db, &year).await
}

/// Lista años escolares paginados (`page`/`page_size`), recientes primero.
pub async fn list(
    ctx: &AppContext,
    query: &ListSchoolYearsQuery,
) -> Result<Page<SchoolYearResponse>> {
    let status = query
        .status
        .as_deref()
        .map(parse_status)
        .transpose()
        .map_err(errors::validation_error)?;
    let page = SchoolYear::paginate(&ctx.db, &query.pagination, status).await?;
    let year_ids: Vec<Uuid> = page.page.iter().map(|year| year.id).collect();
    let counts = term_counts_by_year(&ctx.db, &year_ids).await?;
    Ok(Page::map(page, |year| {
        let (term_count, open_terms) = counts.get(&year.id).copied().unwrap_or((0, 0));
        SchoolYearResponse::with_term_counts(&year, term_count, open_terms)
    }))
}

/// Devuelve un año escolar por id, con sus conteos de lapsos.
///
/// # Errors
///
/// Cuando no existe.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<SchoolYearResponse> {
    let year = SchoolYear::find_by_uuid(&ctx.db, id).await?;
    response_with_counts(&ctx.db, &year).await
}

/// Impacto real de cerrar un año (ADR-0025): checklist antes de la confirmación.
///
/// Solo lectura y con la misma proyección que usa la transacción de cierre.
///
/// # Errors
///
/// `404` si el año no existe; cuando falla alguna consulta.
pub async fn close_impact(ctx: &AppContext, id: Uuid) -> Result<YearCloseImpactResponse> {
    let year = SchoolYear::find_by_uuid(&ctx.db, id).await?;
    let projection = year_close::project(&ctx.db, year.id).await?;
    Ok(YearCloseImpactResponse {
        open_terms: projection.open_terms,
        draft_evaluations: projection.draft_evaluations,
        primary_without_integral: projection.primary_without_integral,
        total_unresolved: projection.total_unresolved,
        unresolved_enrollments: projection
            .unresolved_enrollments
            .into_iter()
            .map(|item| YearCloseUnresolvedEnrollment {
                enrollment_id: item.enrollment_id,
                student_name: item.student_name,
                reason: item.reason.as_str().to_string(),
            })
            .collect(),
        projected: YearCloseProjected {
            promoted: projection.promoted,
            repeating: projection.repeating,
            graduated: projection.graduated,
            unresolved: projection.total_unresolved,
        },
    })
}

/// Edita fechas y aplica transiciones de estado unidireccionales.
///
/// Reglas:
/// * `planned → active → closed`; nunca al revés (409 `school_year_state_immutable`).
/// * Pasar a `active` exige que no haya otro año activo
///   (409 `school_year_active_exists`).
/// * Cerrar un año cierra sus lapsos abiertos, consolida las definitivas y
///   resuelve las matrículas `active` (ADR-0025) en la misma transacción.
/// * Las fechas solo cambian mientras el año está `planned`
///   (409 `school_year_dates_immutable`).
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateSchoolYearRequest,
    actor: &AuditActor,
) -> Result<SchoolYearResponse> {
    let year = SchoolYear::find_by_uuid(&ctx.db, id).await?;

    if req.start_date.is_none() && req.end_date.is_none() && req.status.is_none() {
        return response_with_counts(&ctx.db, &year).await;
    }

    let requested_status = match req.status.as_deref() {
        Some(raw) => Some(parse_status(raw).map_err(errors::validation_error)?),
        None => None,
    };

    if let Some(target) = requested_status
        && target != year.status
    {
        let allowed = matches!(
            (year.status, target),
            (SchoolYearStatus::Planned, SchoolYearStatus::Active)
                | (SchoolYearStatus::Active, SchoolYearStatus::Closed)
        );
        if !allowed {
            return Err(errors::business_conflict(
                "school_year_state_immutable",
                "School year state transitions are unidirectional: planned -> active -> closed",
            ));
        }
        if target == SchoolYearStatus::Active
            && SchoolYear::find_active_excluding(&ctx.db, Some(id))
                .await?
                .is_some()
        {
            return Err(errors::business_conflict(
                "school_year_active_exists",
                "Another school year is already active",
            ));
        }
    }

    let new_start = req.start_date.unwrap_or(year.start_date);
    let new_end = req.end_date.unwrap_or(year.end_date);
    let dates_changed = new_start != year.start_date || new_end != year.end_date;

    if dates_changed {
        if year.status != SchoolYearStatus::Planned {
            return Err(errors::business_conflict(
                "school_year_dates_immutable",
                "Only planned school years can change their dates",
            ));
        }
        if new_end < new_start {
            return Err(errors::validation_error(
                "end_date must be greater than or equal to start_date",
            ));
        }
        if SchoolYear::find_overlapping(&ctx.db, new_start, new_end, Some(id))
            .await?
            .is_some()
        {
            return Err(errors::business_conflict(
                "school_year_overlap",
                "The date range overlaps with an existing school year",
            ));
        }
        for term in crate::models::academic_terms::Model::list_by_year(&ctx.db, id).await? {
            if term.start_date < new_start || term.end_date > new_end {
                return Err(errors::business_rule(
                    "school_year_terms_out_of_range",
                    "Term dates must stay within the school year range",
                ));
            }
        }
    }

    let closing = requested_status == Some(SchoolYearStatus::Closed)
        && year.status != SchoolYearStatus::Closed;
    let status_transition = requested_status.filter(|target| *target != year.status);
    let previous_status = year.status;

    let txn = ctx.db.begin().await?;
    let mut active: SchoolYearActive = year.into();
    if dates_changed {
        active.start_date = ActiveValue::Set(new_start);
        active.end_date = ActiveValue::Set(new_end);
    }
    if let Some(target) = requested_status {
        active.status = ActiveValue::Set(target);
    }
    let updated = active.update(&txn).await?;

    if closing {
        // Orden transaccional: primero se consolidan los lapsos que se cierran
        // (Primaria) y después el cierre anual lee esas definitivas.
        let now: DateTimeWithTimeZone = chrono::Utc::now().into();
        let open_terms = academic_terms::Entity::find()
            .filter(academic_terms::Column::SchoolYearId.eq(id))
            .filter(academic_terms::Column::IsOpen.eq(true))
            .all(&txn)
            .await?;
        for term in &open_terms {
            grading::term_results::ensure_primary_results_for_term(
                &txn,
                term.id,
                actor.employee_id,
                now,
            )
            .await?;
        }
        academic_terms::Model::close_open_in_year(&txn, id).await?;
        grading::annual::ensure_annual_results_for_year(&txn, id, actor.employee_id, actor, now)
            .await?;
        // Opción B: se congelan los nombres de materia con el catálogo vigente
        // antes de cerrar, en esta misma transacción. Las lecturas históricas
        // pasarán a usar el snapshot desde ahora.
        course_subjects::freeze_subject_names_for_year(&txn, id).await?;
        // Misma proyección que el `close-impact`: lo anunciado es lo aplicado.
        let projection = year_close::project(&txn, id).await?;
        year_close::apply(&txn, id, &projection, actor, now).await?;
    }

    if let Some(target) = status_transition {
        audit::record(
            &txn,
            actor,
            &audit::AuditEvent::new("school_years", id, action::SCHOOL_YEAR_STATUS_CHANGED)
                .before(serde_json::json!({ "status": status_to_str(previous_status) }))
                .after(serde_json::json!({ "status": status_to_str(target) })),
        )
        .await?;
    }

    txn.commit().await?;
    response_with_counts(&ctx.db, &updated).await
}

/// Consolida las definitivas anuales de un año escolar sin cambiar su estado.
///
/// Es idempotente: cada materia hace upsert por `(enrollment, course_subject)`.
/// Lo invoca oficina desde el detalle del año, incluso con el año cerrado.
///
/// # Errors
///
/// `404` si el año no existe; error de BD en la consolidación.
pub async fn consolidate_annual_results(
    ctx: &AppContext,
    id: Uuid,
    actor: &AuditActor,
) -> Result<AnnualCalculationResponse> {
    let _year = SchoolYear::find_by_uuid(&ctx.db, id).await?;
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let txn = ctx.db.begin().await?;
    let summary =
        grading::annual::ensure_annual_results_for_year(&txn, id, actor.employee_id, actor, now)
            .await?;
    audit::record(
        &txn,
        actor,
        &audit::AuditEvent::new("school_years", id, action::SCHOOL_YEAR_ANNUAL_CONSOLIDATED).after(
            serde_json::json!({
                "calculated": summary.calculated,
                "skipped": summary.skipped,
            }),
        ),
    )
    .await?;
    txn.commit().await?;
    Ok(summary)
}

/// Fechas oficiales de los tres lapsos, recortadas al rango del año.
fn default_terms(
    year_start: i32,
    year_start_date: NaiveDate,
    year_end_date: NaiveDate,
) -> Result<[(NaiveDate, NaiveDate); 3]> {
    let defaults = [
        (date(year_start, 9, 1), date(year_start, 12, 15)),
        (date(year_start + 1, 1, 7), date(year_start + 1, 4, 15)),
        (date(year_start + 1, 4, 16), date(year_start + 1, 7, 15)),
    ];

    let mut terms = [(year_start_date, year_start_date); 3];
    for (idx, (start, end)) in defaults.into_iter().enumerate() {
        let clamped_start = start.max(year_start_date);
        let clamped_end = end.min(year_end_date);
        if clamped_end < clamped_start {
            return Err(errors::business_rule(
                "school_year_range_too_short",
                "The school year range is too short to fit the three official terms",
            ));
        }
        terms[idx] = (clamped_start, clamped_end);
    }
    Ok(terms)
}

fn term_name(term_number: i16) -> &'static str {
    match term_number {
        1 => "Primer Lapso",
        2 => "Segundo Lapso",
        _ => "Tercer Lapso",
    }
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("fecha de calendario válida")
}
