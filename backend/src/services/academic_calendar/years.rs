//! Casos de uso del calendario académico: años escolares.

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, TransactionTrait, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::SchoolYearStatus,
        academic_terms::ActiveModel as TermActive,
        school_years::{ActiveModel as SchoolYearActive, Model as SchoolYear},
    },
    services::audit::{self, AuditActor, action},
    views::{
        academic_calendar::{
            CreateSchoolYearRequest, ListSchoolYearsQuery, SchoolYearResponse,
            UpdateSchoolYearRequest, parse_status, status_to_str,
        },
        common::Page,
    },
};

/// Payload completo para persistir un año escolar y sus tres lapsos.
pub async fn create(ctx: &AppContext, req: &CreateSchoolYearRequest) -> Result<SchoolYearResponse> {
    let code = format!("{}-{}", req.year_start, req.year_start + 1);
    let name = format!("Año Escolar {code}");

    let start_date = req.start_date.unwrap_or_else(|| date(req.year_start, 9, 1));
    let end_date = req
        .end_date
        .unwrap_or_else(|| date(req.year_start + 1, 7, 31));
    if end_date < start_date {
        return Err(errors::validation_error(
            "end_date must be greater than or equal to start_date",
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
    Ok(SchoolYearResponse::from(&year))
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
    Ok(Page::from_query(page))
}

/// Devuelve un año escolar por id.
///
/// # Errors
///
/// Cuando no existe.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<SchoolYearResponse> {
    let year = SchoolYear::find_by_uuid(&ctx.db, id).await?;
    Ok(SchoolYearResponse::from(&year))
}

/// Edita fechas y aplica transiciones de estado unidireccionales.
///
/// Reglas:
/// * `planned → active → closed`; nunca al revés (409 `school_year_state_immutable`).
/// * Pasar a `active` exige que no haya otro año activo
///   (409 `school_year_active_exists`).
/// * Cerrar un año cierra sus lapsos abiertos en la misma transacción.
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
        return Ok(SchoolYearResponse::from(&year));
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
        crate::models::academic_terms::Model::close_open_in_year(&txn, id).await?;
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
    Ok(SchoolYearResponse::from(&updated))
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
