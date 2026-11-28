//! Casos de uso de matrículas: cursos.
//!
//! Incluye el modelo pedagógico por etapa: en Preescolar y Primaria fijar (o
//! reemplazar) el Docente de Aula mantiene sus asignaciones `primary` activas
//! en las materias regulares del curso.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DbErr, EntityTrait, ExprTrait, QueryFilter, QuerySelect,
    entity::prelude::DateTimeWithTimeZone, sea_query::Expr,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{AcademicStage, EnrollmentStatus},
        academic_levels, course_subjects,
        courses::{ActiveModel, Model},
        employees, enrollments, schedule_slots, school_years, subjects, teacher_assignments,
    },
    services::audit::{self, AuditActor, action},
    services::directory::unique_violation_constraint,
    services::enrollments::{
        PersonLookup, begin_txn, ensure_course_subject, ensure_course_visible,
        ensure_homeroom_assignments, ensure_teaching_employee, ensure_year_open,
        load_course_with_level, lock_school_year, pensum, sections,
        specialists::{
            CourseRole, ensure_course_role_available, ensure_year_specialists_for_course,
        },
        stage_uses_homeroom,
    },
    views::{
        common::Page,
        enrollments::{
            CourseResponse, CourseTeam, CreateCourseRequest, EmployeeSummary, ListCoursesQuery,
            UpdateCourseRequest,
        },
    },
};

/// Crea un curso. La letra de la sección se calcula dentro de la transacción a
/// partir de los cursos hermanos del mismo `(school_year_id,
/// academic_level_id)`: la primera nace `U`, la segunda promueve la `U` a `A` y
/// toma `B`, y las siguientes toman la primera letra libre de `A`..`Z`.
///
/// Ningún curso nace vacío: si no hereda el pensum de una sección hermana ni
/// del mismo nivel del año anterior, se puebla con el catálogo activo de su
/// etapa. Después se auto-asignan el Docente de Aula (materias regulares) y los
/// especialistas ya vigentes del año (materias de especialidad).
///
/// # Errors
///
/// `404` si el año o el nivel no existen; `409 academic_level_inactive` cuando
/// el nivel no está habilitado;
/// `409 school_year_closed`; `409 employee_not_active` /
/// `employee_not_eligible_for_teaching`; `409 teacher_already_assigned_in_year`
/// si algún miembro del equipo de aula ya tiene una dedicación exclusiva en el
/// año (guía, auxiliar, suplente o especialista);
/// `409 course_max_sections_reached` cuando `A`..`Z` están ocupadas.
pub async fn create(ctx: &AppContext, req: &CreateCourseRequest) -> Result<CourseResponse> {
    let level = academic_levels::Model::find_by_uuid(&ctx.db, req.academic_level_id).await?;
    // Los niveles fuera de alcance siguen inactivos en la BD, así que la misma
    // validación de `is_active` los rechaza antes de abrir la transacción.
    if !level.is_active {
        return Err(errors::academic_level_inactive());
    }
    let school_year = ensure_year_open(&ctx.db, req.school_year_id).await?;

    let team = [
        req.homeroom_teacher_id,
        req.assistant_teacher_id,
        req.substitute_teacher_id,
    ];
    ensure_distinct_course_team(team)?;
    for employee_id in team.into_iter().flatten() {
        ensure_teaching_employee(&ctx.db, employee_id).await?;
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, req.school_year_id).await?;

    // Serializa la numeración: primero el año (cubre la carrera "sin
    // hermanos"), después las filas de los cursos hermanos en orden fijo.
    lock_school_year(&txn, req.school_year_id).await?;
    // Exclusividad del equipo de aula: un docente, un cargo por año.
    for employee_id in team.into_iter().flatten() {
        ensure_course_role_available(&txn, req.school_year_id, employee_id, None).await?;
    }
    let siblings = Model::lock_active_for_year_and_level(
        &txn,
        req.school_year_id,
        req.academic_level_id,
        None,
    )
    .await?;
    let plan = sections::plan(siblings.iter().map(|course| course.section.as_str()))
        .map_err(section_limit_error)?;
    for rename in &plan.renames {
        rename_section(&txn, &siblings, rename).await?;
    }

    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        school_year_id: ActiveValue::Set(req.school_year_id),
        academic_level_id: ActiveValue::Set(req.academic_level_id),
        section: ActiveValue::Set(plan.new_section),
        homeroom_teacher_id: ActiveValue::Set(req.homeroom_teacher_id),
        max_capacity: ActiveValue::Set(req.max_capacity),
        assistant_teacher_id: ActiveValue::Set(req.assistant_teacher_id),
        substitute_teacher_id: ActiveValue::Set(req.substitute_teacher_id),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await
    .map_err(map_course_unique)?;

    // La sección nueva hereda el pensum del grado antes de resolver la
    // auto-asignación del Docente de Aula, que cubre las materias regulares
    // recién copiadas.
    let inherited = pensum::inherit(
        &txn,
        model.id,
        req.academic_level_id,
        &siblings,
        school_year.start_date,
        now,
    )
    .await?;

    // Ningún curso nace vacío: sin fuente de herencia se puebla con el
    // catálogo activo de su etapa.
    let populated = if inherited.copied == 0 {
        populate_from_catalog(&txn, model.id, level.stage, now).await?
    } else {
        0
    };

    if stage_uses_homeroom(level.stage)
        && let Some(homeroom_teacher_id) = model.homeroom_teacher_id
    {
        ensure_homeroom_assignments(&txn, model.id, homeroom_teacher_id, today, now).await?;
    }
    // Un curso nuevo hereda también a los especialistas ya vigentes del año.
    ensure_year_specialists_for_course(&txn, model.id, req.school_year_id, today, now).await?;

    txn.commit().await?;
    let mut response = CourseResponse::from_parts(
        &model,
        &level,
        Some(&school_year),
        course_team(&ctx.db, &model).await?,
    );
    response.copied_from_course_id = inherited.source_course_id;
    response.copied_course_subjects = inherited.copied;
    response.populated_course_subjects = populated;
    Ok(response)
}

/// Puebla el pensum de un curso recién creado con todas las materias activas
/// del catálogo que correspondan a la etapa de su nivel.
///
/// # Errors
///
/// Cuando falla alguna consulta o inserción.
pub(crate) async fn populate_from_catalog(
    db: &impl ConnectionTrait,
    course_id: Uuid,
    stage: AcademicStage,
    now: DateTimeWithTimeZone,
) -> Result<usize> {
    let mut populated = 0;
    for subject in subjects::Model::list_active(db, None).await? {
        if !subject.stage_flags().applies_to(stage) {
            continue;
        }
        if course_subjects::Model::find_active_in_course_by_subject(db, course_id, subject.id)
            .await?
            .is_some()
        {
            continue;
        }
        ensure_course_subject(db, course_id, subject.id, subject.report_card_order, now).await?;
        populated += 1;
    }
    Ok(populated)
}

/// Aplica un renombrado de sección a un curso hermano, conservando su id y
/// todas sus matrículas, asignaciones y horarios.
async fn rename_section(
    txn: &sea_orm::DatabaseTransaction,
    siblings: &[Model],
    rename: &sections::SectionRename,
) -> Result<()> {
    let Some(sibling) = siblings
        .iter()
        .find(|course| course.section.trim().eq_ignore_ascii_case(&rename.current))
    else {
        return Ok(());
    };
    let mut active: ActiveModel = sibling.clone().into();
    active.section = ActiveValue::Set(rename.target.clone());
    active.update(txn).await.map_err(map_course_unique)?;
    Ok(())
}

/// Traduce el agotamiento de letras a un conflicto estable de negocio.
fn section_limit_error(_: sections::SectionLimitReached) -> Error {
    errors::business_conflict(
        "course_max_sections_reached",
        "The school year and level already have the maximum number of sections (A-Z)",
    )
}

/// Equipos de aula de un conjunto de cursos, con nombres legibles y sin N+1.
///
/// # Errors
///
/// Cuando falla la consulta de empleados o de sus personas.
async fn course_teams(
    db: &impl ConnectionTrait,
    courses: &[&Model],
) -> Result<HashMap<Uuid, CourseTeam>> {
    let teacher_ids: Vec<Uuid> = courses
        .iter()
        .flat_map(|course| {
            [
                course.homeroom_teacher_id,
                course.assistant_teacher_id,
                course.substitute_teacher_id,
            ]
        })
        .flatten()
        .collect();
    if teacher_ids.is_empty() {
        return Ok(courses
            .iter()
            .map(|course| (course.id, CourseTeam::default()))
            .collect());
    }

    let employees = employees::Entity::find()
        .filter(employees::Column::Id.is_in(teacher_ids))
        .all(db)
        .await?;
    let person_lookup = PersonLookup::load(db, employees.iter().map(|e| e.person_id)).await?;
    let employee_map: HashMap<Uuid, employees::Model> = employees
        .into_iter()
        .map(|employee| (employee.id, employee))
        .collect();

    Ok(courses
        .iter()
        .map(|course| {
            let summary = |employee_id: Option<Uuid>| {
                employee_id
                    .and_then(|id| employee_map.get(&id))
                    .map(|employee| {
                        EmployeeSummary::from_parts(employee, person_lookup.get(employee.person_id))
                    })
            };
            (
                course.id,
                CourseTeam {
                    homeroom: summary(course.homeroom_teacher_id),
                    assistant: summary(course.assistant_teacher_id),
                    substitute: summary(course.substitute_teacher_id),
                },
            )
        })
        .collect())
}

/// Equipo de aula de un curso, con nombres legibles.
///
/// # Errors
///
/// Cuando falla la consulta de empleados o de sus personas.
async fn course_team(db: &impl ConnectionTrait, course: &Model) -> Result<CourseTeam> {
    let mut teams = course_teams(db, &[course]).await?;
    Ok(teams.remove(&course.id).unwrap_or_default())
}

/// Los tres cargos del equipo de aula deben ser docentes distintos.
fn ensure_distinct_course_team(team: [Option<Uuid>; 3]) -> Result<()> {
    let mut seen = HashSet::new();
    for employee_id in team.into_iter().flatten() {
        if !seen.insert(employee_id) {
            return Err(errors::teacher_already_assigned_in_year());
        }
    }
    Ok(())
}

/// Lista cursos activos paginados con filtros por año, nivel y docente de aula.
///
/// `visible_course_ids`, cuando se aporta, restringe el listado al alcance del
/// docente autenticado (equipo de aula + asignaciones directas) en la propia
/// consulta paginada.
pub async fn list(
    ctx: &AppContext,
    query: &ListCoursesQuery,
    visible_course_ids: Option<&[Uuid]>,
) -> Result<Page<CourseResponse>> {
    let page = Model::paginate_active_with_level(
        &ctx.db,
        &query.pagination,
        query.school_year_id,
        query.academic_level_id,
        query.homeroom_teacher_id,
        query.q.as_deref(),
        visible_course_ids,
    )
    .await?;
    let year_ids: Vec<Uuid> = page
        .page
        .iter()
        .map(|(course, _level)| course.school_year_id)
        .collect();
    let years = school_years::Entity::find()
        .filter(school_years::Column::Id.is_in(year_ids))
        .all(&ctx.db)
        .await?;
    let year_map: HashMap<Uuid, school_years::Model> =
        years.into_iter().map(|year| (year.id, year)).collect();
    let courses: Vec<&Model> = page.page.iter().map(|(course, _level)| course).collect();
    let mut teams = course_teams(&ctx.db, &courses).await?;
    let course_ids: Vec<Uuid> = courses.iter().map(|course| course.id).collect();
    let enrollment_counts = count_active_enrollments(&ctx.db, &course_ids).await?;

    Ok(Page::map(page, |(course, level)| {
        let level = level.expect("course.academic_level_id is NOT NULL and FK-enforced");
        let mut response = CourseResponse::from_parts(
            &course,
            &level,
            year_map.get(&course.school_year_id),
            teams.remove(&course.id).unwrap_or_default(),
        );
        response.enrolled_count = Some(enrollment_counts.get(&course.id).copied().unwrap_or(0));
        response
    }))
}

/// Cuenta matrículas vivas por curso en una sola consulta (`GROUP BY`).
///
/// # Errors
///
/// Cuando falla la consulta.
pub(crate) async fn count_active_enrollments(
    db: &impl sea_orm::ConnectionTrait,
    course_ids: &[Uuid],
) -> Result<HashMap<Uuid, u64>> {
    if course_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(Uuid, i64)> = enrollments::Entity::find()
        .select_only()
        .column(enrollments::Column::CourseId)
        .column_as(Expr::col(enrollments::Column::Id).count(), "total")
        .filter(enrollments::Column::CourseId.is_in(course_ids.to_vec()))
        .filter(enrollments::Column::DeletedAt.is_null())
        .filter(enrollments::Column::Status.eq(EnrollmentStatus::Active))
        .group_by(enrollments::Column::CourseId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(course_id, count)| (course_id, Ord::max(count, 0) as u64))
        .collect())
}

/// Devuelve un curso activo por id. Con `visible` (docente) fuera de su
/// alcance responde `404`.
///
/// # Errors
///
/// `404` si no existe, está borrado o queda fuera del alcance docente.
pub async fn get(ctx: &AppContext, id: Uuid, visible: Option<&[Uuid]>) -> Result<CourseResponse> {
    ensure_course_visible(id, visible)?;
    let (course, level) = load_course_with_level(&ctx.db, id).await?;
    let school_year = school_years::Entity::find_by_id(course.school_year_id)
        .one(&ctx.db)
        .await?;
    Ok(CourseResponse::from_parts(
        &course,
        &level,
        school_year.as_ref(),
        course_team(&ctx.db, &course).await?,
    ))
}

/// Edita un curso activo.
///
/// La sección no se edita: la gobierna la numeración automática. El equipo de
/// aula es tri-estado por columna (ausente conserva, `null` desvincula, UUID
/// fija) y sus cargos son mutuamente excluyentes en el año. Auxiliar y
/// suplente no generan asignaciones de materia ni acceso a notas.
///
/// En Preescolar/Primaria, cambiar el Docente de Aula de `A` a `B` inactiva en
/// una sola transacción las asignaciones `primary` de `A` en materias regulares
/// (`valid_until = hoy`) y crea las de `B` (`valid_from = hoy`), preservando a
/// los especialistas. Desvincular el docente de aula inactiva las de `A`.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed`; `409 employee_not_active` /
/// `employee_not_eligible_for_teaching`;
/// `409 teacher_already_assigned_in_year` si algún miembro del equipo de aula
/// ya tiene una dedicación exclusiva en el año;
/// `409 course_capacity_below_current` si el cupo baja de las matrículas activas.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateCourseRequest,
    actor: &AuditActor,
) -> Result<CourseResponse> {
    let (course, level) = load_course_with_level(&ctx.db, id).await?;
    let school_year = ensure_year_open(&ctx.db, course.school_year_id).await?;

    let previous_homeroom = course.homeroom_teacher_id;
    let previous_assistant = course.assistant_teacher_id;
    let previous_substitute = course.substitute_teacher_id;
    let previous_capacity = course.max_capacity;
    let new_homeroom = req.homeroom_teacher_id.unwrap_or(previous_homeroom);
    let new_assistant = req.assistant_teacher_id.unwrap_or(previous_assistant);
    let new_substitute = req.substitute_teacher_id.unwrap_or(previous_substitute);

    ensure_distinct_course_team([new_homeroom, new_assistant, new_substitute])?;
    for employee_id in [new_homeroom, new_assistant, new_substitute]
        .into_iter()
        .flatten()
    {
        ensure_teaching_employee(&ctx.db, employee_id).await?;
    }
    if let Some(max_capacity) = req.max_capacity {
        let active = enrollments::Model::count_active_in_course(&ctx.db, course.id).await?;
        if u64::try_from(max_capacity).unwrap_or(0) < active {
            return Err(errors::business_conflict(
                "course_capacity_below_current",
                "max_capacity cannot be lower than the active enrollments",
            ));
        }
    }

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let homeroom_changed = req.homeroom_teacher_id.is_some() && previous_homeroom != new_homeroom;
    let assistant_changed =
        req.assistant_teacher_id.is_some() && previous_assistant != new_assistant;
    let substitute_changed =
        req.substitute_teacher_id.is_some() && previous_substitute != new_substitute;

    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, course.school_year_id).await?;
    // Serializa la validación de exclusividad con el resto de escrituras del
    // año (el índice único de guías cubre la carrera, pero los tres cargos del
    // equipo de aula se validan en el servicio).
    lock_school_year(&txn, course.school_year_id).await?;
    for (changed, employee_id, role) in [
        (homeroom_changed, new_homeroom, CourseRole::Homeroom),
        (assistant_changed, new_assistant, CourseRole::Assistant),
        (substitute_changed, new_substitute, CourseRole::Substitute),
    ] {
        if changed && let Some(employee_id) = employee_id {
            ensure_course_role_available(
                &txn,
                course.school_year_id,
                employee_id,
                Some((course.id, role)),
            )
            .await?;
        }
    }

    let mut active: ActiveModel = course.into();
    if req.homeroom_teacher_id.is_some() {
        active.homeroom_teacher_id = ActiveValue::Set(new_homeroom);
    }
    if req.assistant_teacher_id.is_some() {
        active.assistant_teacher_id = ActiveValue::Set(new_assistant);
    }
    if req.substitute_teacher_id.is_some() {
        active.substitute_teacher_id = ActiveValue::Set(new_substitute);
    }
    if let Some(max_capacity) = req.max_capacity {
        active.max_capacity = ActiveValue::Set(max_capacity);
    }
    let updated = active.update(&txn).await.map_err(map_course_unique)?;

    if stage_uses_homeroom(level.stage) && homeroom_changed {
        if let Some(previous_homeroom) = previous_homeroom {
            teacher_assignments::Model::inactivate_primary_for_employee_in_course(
                &txn,
                previous_homeroom,
                updated.id,
                today,
                now,
            )
            .await?;
        }
        if let Some(new_homeroom) = new_homeroom {
            ensure_homeroom_assignments(&txn, updated.id, new_homeroom, today, now).await?;
        }
    }

    if homeroom_changed {
        audit::record(
            &txn,
            actor,
            &audit::AuditEvent::new("courses", updated.id, action::COURSE_HOMEROOM_CHANGED)
                .before(serde_json::json!({ "homeroom_teacher_id": previous_homeroom }))
                .after(serde_json::json!({ "homeroom_teacher_id": new_homeroom })),
        )
        .await?;
    }

    let capacity_changed = req
        .max_capacity
        .is_some_and(|value| value != previous_capacity);
    if capacity_changed && let Some(max_capacity) = req.max_capacity {
        audit::record(
            &txn,
            actor,
            &audit::AuditEvent::new("courses", updated.id, action::COURSE_CAPACITY_CHANGED)
                .before(serde_json::json!({ "max_capacity": previous_capacity }))
                .after(serde_json::json!({ "max_capacity": max_capacity })),
        )
        .await?;
    }

    if assistant_changed || substitute_changed {
        audit::record(
            &txn,
            actor,
            &audit::AuditEvent::new("courses", updated.id, action::COURSE_TEAM_CHANGED)
                .before(serde_json::json!({
                    "assistant_teacher_id": previous_assistant,
                    "substitute_teacher_id": previous_substitute,
                }))
                .after(serde_json::json!({
                    "assistant_teacher_id": new_assistant,
                    "substitute_teacher_id": new_substitute,
                })),
        )
        .await?;
    }

    txn.commit().await?;
    Ok(CourseResponse::from_parts(
        &updated,
        &level,
        Some(&school_year),
        course_team(&ctx.db, &updated).await?,
    ))
}

/// Aplica soft-delete a un curso y a sus materias activas, inactivando sus
/// asignaciones docentes en la misma transacción. Si tras el borrado queda una
/// sola sección viva del `(año, nivel)`, la renumera a `U` (Única).
///
/// # Errors
///
/// `404` si no existe o ya estaba borrado; `409 school_year_closed`.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let course = Model::find_active_by_id(&ctx.db, id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, course.school_year_id).await?;
    lock_school_year(&txn, course.school_year_id).await?;
    let siblings = Model::lock_active_for_year_and_level(
        &txn,
        course.school_year_id,
        course.academic_level_id,
        Some(course.id),
    )
    .await?;

    let course_subjects = course_subjects::Model::list_active_for_course(&txn, course.id).await?;
    for (course_subject, _subject) in course_subjects {
        teacher_assignments::Model::inactivate_active_for_course_subject(
            &txn,
            course_subject.id,
            today,
            now,
        )
        .await?;
    }

    course_subjects::Entity::update_many()
        .col_expr(course_subjects::Column::DeletedAt, Expr::value(now))
        .col_expr(course_subjects::Column::UpdatedAt, Expr::value(now))
        .filter(course_subjects::Column::CourseId.eq(course.id))
        .filter(course_subjects::Column::DeletedAt.is_null())
        .exec(&txn)
        .await?;

    // Los horarios del curso se borran lógicamente con él: de lo contrario
    // seguirían bloqueando aulas y docentes en los chequeos de solape.
    schedule_slots::Model::soft_delete_for_course(&txn, course.id, now).await?;

    let mut active: ActiveModel = course.into();
    active.deleted_at = ActiveValue::Set(Some(now));
    active.update(&txn).await?;

    // La última sección viva de un grado recupera la letra única.
    if let [last] = siblings.as_slice()
        && !last
            .section
            .trim()
            .eq_ignore_ascii_case(sections::UNIQUE_SECTION)
    {
        let mut last_active: ActiveModel = last.clone().into();
        last_active.section = ActiveValue::Set(sections::UNIQUE_SECTION.to_string());
        last_active.update(&txn).await?;
    }

    txn.commit().await?;
    Ok(())
}

/// Traduce las violaciones del índice único de cursos.
pub(crate) fn map_course_unique(err: DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_courses_year_level_section_active") => errors::business_conflict(
            "course_year_level_section_taken",
            "A course with this section already exists for the school year and level",
        ),
        Some(
            "ux_courses_one_homeroom_per_year"
            | "ux_courses_one_assistant_per_year"
            | "ux_courses_one_substitute_per_year",
        ) => errors::teacher_already_assigned_in_year(),
        _ => err.into(),
    }
}
