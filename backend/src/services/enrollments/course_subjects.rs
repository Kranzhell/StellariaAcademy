//! Casos de uso de matrículas: materias de un curso.
//!
//! Auto-asignación del Docente de Aula: al agregar una materia regular
//! (`is_specialty = false`) a un curso de Preescolar/Primaria con
//! `homeroom_teacher_id`, se crea su asignación `primary` activa salvo que el
//! payload traiga un docente explícito. Las materias de especialidad nunca se
//! auto-asignan.
//!
//! Sincronización opcional: con `propagate_to_siblings`, el alta, la edición de
//! horas/orden y la baja se replican en las demás secciones del mismo
//! `(school_year_id, academic_level_id)` para mantener alineado el pensum del
//! grado.

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DatabaseTransaction, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{
            AcademicStage, TeacherAssignmentRole, TeacherAssignmentStatus,
        },
        course_subjects::{ActiveModel, Model},
        courses, subjects,
    },
    services::enrollments::{
        NewAssignment, begin_txn, ensure_teaching_employee, ensure_year_open, insert_assignment,
        insert_primary_assignment, level_regime, load_course_with_level, lock_school_year,
        map_course_subject_unique,
        specialists::{
            ensure_specialist_available, ensure_specialty_subject_free,
            ensure_year_specialist_assignment,
        },
        stage_uses_homeroom,
    },
    views::{
        common::Page,
        enrollments::{
            CourseSubjectResponse, CreateCourseSubjectRequest, UpdateCourseSubjectRequest,
            parse_teacher_role,
        },
    },
};

/// Agrega una materia al curso.
///
/// Las materias regulares se auto-asignan al Docente de Aula del curso
/// (Preescolar/Primaria). Las de especialidad se auto-asignan al especialista
/// vigente del año, si ya existe; un docente explícito sobre una especialidad
/// valida las reglas B y C del año.
///
/// # Errors
///
/// `404` si el curso o la materia no existen; `409 school_year_closed`;
/// `409 course_subject_already_in_course`; `409 employee_not_active` /
/// `409 employee_not_eligible_for_teaching` si el docente explícito no es válido;
/// `409 teacher_already_assigned_in_year` / `409 specialty_already_assigned_in_year`
/// si el docente explícito rompe la exclusividad del año.
pub async fn create(
    ctx: &AppContext,
    course_id: Uuid,
    req: &CreateCourseSubjectRequest,
) -> Result<CourseSubjectResponse> {
    let (course, level) = load_course_with_level(&ctx.db, course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;
    let subject = subjects::Model::find_active_by_id(&ctx.db, req.subject_id).await?;
    let explicit_employee = match req.teacher_employee_id {
        Some(employee_id) => Some(ensure_teaching_employee(&ctx.db, employee_id).await?),
        None => None,
    };
    let explicit_role = req
        .teacher_role
        .as_deref()
        .map(parse_teacher_role)
        .transpose()
        .map_err(errors::validation_error)?
        .unwrap_or(TeacherAssignmentRole::Primary);

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, course.school_year_id).await?;
    if subject.is_specialty {
        // El especialista del año se resuelve con el año bloqueado: la
        // asignación automática y las reglas B/C se serializan con el resto de
        // escrituras del año.
        lock_school_year(&txn, course.school_year_id).await?;
        if let Some(employee) = explicit_employee.as_ref()
            && explicit_role == TeacherAssignmentRole::Primary
        {
            ensure_specialist_available(&txn, course.school_year_id, employee.id, subject.id)
                .await?;
            ensure_specialty_subject_free(&txn, course.school_year_id, subject.id, employee.id)
                .await?;
        }
    }
    let siblings = if req.propagate_to_siblings {
        lock_siblings(&txn, &course).await?
    } else {
        Vec::new()
    };

    let model = insert_row(
        &txn,
        course.id,
        subject.id,
        req.weekly_hours,
        req.report_card_order,
        now,
    )
    .await?;

    if let Some(employee) = explicit_employee {
        insert_assignment(
            &txn,
            NewAssignment {
                course_subject_id: model.id,
                employee_id: employee.id,
                role: explicit_role,
                status: TeacherAssignmentStatus::Active,
                valid_from: Some(today),
                valid_until: None,
                workload_percentage: sea_orm::prelude::Decimal::new(10_000, 2),
                now,
            },
        )
        .await?;
    } else {
        auto_assign_subject(
            &txn,
            &course,
            level.stage,
            &subject,
            model.id,
            course.school_year_id,
            today,
            now,
        )
        .await?;
    }

    for sibling in &siblings {
        sync_subject_in_sibling(
            &txn,
            sibling,
            level.stage,
            &subject,
            req.weekly_hours,
            req.report_card_order,
            course.school_year_id,
            today,
            now,
        )
        .await?;
    }

    txn.commit().await?;
    Ok(CourseSubjectResponse::from_parts(
        &model,
        &subject,
        level_regime(&level),
    ))
}

/// Lista las materias activas del curso, paginadas.
///
/// # Errors
///
/// `404` si el curso no existe o está borrado.
pub async fn list(
    ctx: &AppContext,
    course_id: Uuid,
    query: &loco_rs::model::query::PaginationQuery,
) -> Result<Page<CourseSubjectResponse>> {
    let (_course, level) = load_course_with_level(&ctx.db, course_id).await?;
    let regime = level_regime(&level);
    let page = Model::paginate_active_for_course(&ctx.db, course_id, query).await?;
    Ok(Page::map(page, |(course_subject, subject)| {
        let subject = subject.expect("course_subject.subject_id is NOT NULL and FK-enforced");
        CourseSubjectResponse::from_parts(&course_subject, &subject, regime)
    }))
}

/// Devuelve una materia activa del curso.
///
/// # Errors
///
/// `404` si el curso o la materia de curso no existen.
pub async fn get(
    ctx: &AppContext,
    course_id: Uuid,
    course_subject_id: Uuid,
) -> Result<CourseSubjectResponse> {
    let (_course, level) = load_course_with_level(&ctx.db, course_id).await?;
    let model = Model::find_active_in_course(&ctx.db, course_id, course_subject_id).await?;
    let subject = subjects::Model::find_active_by_id(&ctx.db, model.subject_id).await?;
    Ok(CourseSubjectResponse::from_parts(
        &model,
        &subject,
        level_regime(&level),
    ))
}

/// Edita las horas semanales y el orden de boletín de una materia del curso.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed`.
pub async fn update(
    ctx: &AppContext,
    course_id: Uuid,
    course_subject_id: Uuid,
    req: &UpdateCourseSubjectRequest,
) -> Result<CourseSubjectResponse> {
    let (course, level) = load_course_with_level(&ctx.db, course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;
    let model = Model::find_active_in_course(&ctx.db, course_id, course_subject_id).await?;
    let subject = subjects::Model::find_active_by_id(&ctx.db, model.subject_id).await?;

    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, course.school_year_id).await?;
    let siblings = if req.propagate_to_siblings {
        lock_siblings(&txn, &course).await?
    } else {
        Vec::new()
    };

    let mut active: ActiveModel = model.into();
    if let Some(weekly_hours) = req.weekly_hours {
        active.weekly_hours = ActiveValue::Set(weekly_hours);
    }
    if let Some(report_card_order) = req.report_card_order {
        active.report_card_order = ActiveValue::Set(Some(report_card_order));
    }
    let updated = active.update(&txn).await?;

    for sibling in &siblings {
        let Some(existing) =
            Model::find_active_in_course_by_subject(&txn, sibling.id, updated.subject_id).await?
        else {
            continue;
        };
        let mut sibling_active: ActiveModel = existing.into();
        if let Some(weekly_hours) = req.weekly_hours {
            sibling_active.weekly_hours = ActiveValue::Set(weekly_hours);
        }
        if let Some(report_card_order) = req.report_card_order {
            sibling_active.report_card_order = ActiveValue::Set(Some(report_card_order));
        }
        sibling_active.update(&txn).await?;
    }

    txn.commit().await?;
    Ok(CourseSubjectResponse::from_parts(
        &updated,
        &subject,
        level_regime(&level),
    ))
}

/// Aplica soft-delete a una materia del curso e inactiva sus asignaciones
/// docentes activas. Con `propagate`, la quita también de las secciones
/// hermanas del mismo grado y año.
///
/// # Errors
///
/// `404` si no existe; `409 school_year_closed`.
pub async fn delete(
    ctx: &AppContext,
    course_id: Uuid,
    course_subject_id: Uuid,
    propagate: bool,
) -> Result<()> {
    let (course, _level) = load_course_with_level(&ctx.db, course_id).await?;
    ensure_year_open(&ctx.db, course.school_year_id).await?;
    let model = Model::find_active_in_course(&ctx.db, course_id, course_subject_id).await?;
    let subject_id = model.subject_id;

    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = begin_txn(ctx).await?;
    ensure_year_open(&txn, course.school_year_id).await?;
    let siblings = if propagate {
        lock_siblings(&txn, &course).await?
    } else {
        Vec::new()
    };

    soft_delete(&txn, model, today, now).await?;

    for sibling in &siblings {
        if let Some(existing) =
            Model::find_active_in_course_by_subject(&txn, sibling.id, subject_id).await?
        {
            soft_delete(&txn, existing, today, now).await?;
        }
    }

    txn.commit().await?;
    Ok(())
}

/// Bloquea el año y las secciones hermanas en orden fijo para serializar la
/// sincronización del pensum.
async fn lock_siblings(
    txn: &DatabaseTransaction,
    course: &courses::Model,
) -> Result<Vec<courses::Model>> {
    lock_school_year(txn, course.school_year_id).await?;
    Ok(courses::Model::lock_active_for_year_and_level(
        txn,
        course.school_year_id,
        course.academic_level_id,
        Some(course.id),
    )
    .await?)
}

/// Inserta la fila de `course_subjects` y traduce el índice único.
async fn insert_row(
    txn: &DatabaseTransaction,
    course_id: Uuid,
    subject_id: Uuid,
    weekly_hours: i16,
    report_card_order: Option<i32>,
    now: DateTimeWithTimeZone,
) -> Result<Model> {
    ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        course_id: ActiveValue::Set(course_id),
        subject_id: ActiveValue::Set(subject_id),
        weekly_hours: ActiveValue::Set(weekly_hours),
        report_card_order: ActiveValue::Set(report_card_order),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .map_err(map_course_subject_unique)
}

/// Auto-asigna el Docente de Aula del curso a una materia regular recién
/// agregada (solo Preescolar/Primaria).
async fn auto_assign_homeroom(
    txn: &DatabaseTransaction,
    course: &courses::Model,
    stage: AcademicStage,
    subject: &subjects::Model,
    course_subject_id: Uuid,
    today: chrono::NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    if stage_uses_homeroom(stage)
        && !subject.is_specialty
        && let Some(homeroom_teacher_id) = course.homeroom_teacher_id
    {
        insert_primary_assignment(txn, course_subject_id, homeroom_teacher_id, today, now).await?;
    }
    Ok(())
}

/// Replica una materia en una sección hermana: actualiza horas/orden si ya
/// existía o la inserta con la auto-asignación de su propio Docente de Aula o
/// del especialista vigente del año.
#[allow(clippy::too_many_arguments)]
async fn sync_subject_in_sibling(
    txn: &DatabaseTransaction,
    sibling: &courses::Model,
    stage: AcademicStage,
    subject: &subjects::Model,
    weekly_hours: i16,
    report_card_order: Option<i32>,
    school_year_id: Uuid,
    today: chrono::NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    if let Some(existing) =
        Model::find_active_in_course_by_subject(txn, sibling.id, subject.id).await?
    {
        let mut active: ActiveModel = existing.into();
        active.weekly_hours = ActiveValue::Set(weekly_hours);
        if report_card_order.is_some() {
            active.report_card_order = ActiveValue::Set(report_card_order);
        }
        let updated = active.update(txn).await?;
        return auto_assign_subject(
            txn,
            sibling,
            stage,
            subject,
            updated.id,
            school_year_id,
            today,
            now,
        )
        .await;
    }
    let created = insert_row(
        txn,
        sibling.id,
        subject.id,
        weekly_hours,
        report_card_order,
        now,
    )
    .await?;
    auto_assign_subject(
        txn,
        sibling,
        stage,
        subject,
        created.id,
        school_year_id,
        today,
        now,
    )
    .await
}

/// Auto-asigna la materia a su Docente de Aula (regular) o al especialista
/// vigente del año (especialidad), sin duplicar titulares.
#[allow(clippy::too_many_arguments)]
async fn auto_assign_subject(
    txn: &DatabaseTransaction,
    course: &courses::Model,
    stage: AcademicStage,
    subject: &subjects::Model,
    course_subject_id: Uuid,
    school_year_id: Uuid,
    today: chrono::NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    auto_assign_homeroom(txn, course, stage, subject, course_subject_id, today, now).await?;
    ensure_year_specialist_assignment(txn, course_subject_id, subject, school_year_id, today, now)
        .await
}

/// Inactiva asignaciones activas y aplica soft-delete a una materia de curso.
async fn soft_delete(
    txn: &DatabaseTransaction,
    model: Model,
    today: chrono::NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    crate::models::teacher_assignments::Model::inactivate_active_for_course_subject(
        txn, model.id, today, now,
    )
    .await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(now));
    active.update(txn).await?;
    Ok(())
}
