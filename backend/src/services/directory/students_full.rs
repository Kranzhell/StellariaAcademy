//! Alta completa de estudiante: persona, representantes y matrícula en una
//! sola transacción. Cualquier fallo (cupo, cédula duplicada, dos primarios, …)
//! hace que el `drop` de la transacción revierta **todo** lo insertado antes.

use std::collections::HashSet;

use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DatabaseTransaction, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{guardians, people, student_guardians},
    services::directory::{
        links::map_link_error, people as people_service, students as students_service, trimmed_opt,
    },
    services::enrollments::enrollments,
    views::directory::{
        CreateStudentFullRequest, CreateStudentFullResponse, FullGuardianInput,
        StudentGuardianResponse,
    },
};

/// Crea estudiante + representantes + matrícula de forma atómica.
///
/// # Errors
///
/// `400 validation_error` (validado en el controlador); `404 not_found` si un
/// `person_id`/`guardian_id`/curso no existe; `409` con los códigos de cada
/// paso: `person_document_taken`, `guardian_document_taken`,
/// `person_already_student`, `student_code_taken`, `student_guardian_exists`,
/// `duplicate_primary_guardian`, `course_capacity_exceeded`,
/// `student_already_enrolled_in_year`, `student_already_enrolled_in_course`,
/// `school_year_closed`.
pub async fn create(
    ctx: &AppContext,
    req: &CreateStudentFullRequest,
) -> Result<CreateStudentFullResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = ctx.db.begin().await?;

    // Paso 1: el estudiante (incluye su persona y el código EST-####).
    let (student, _student_person_id) =
        students_service::create_in_txn(&txn, &req.student, now).await?;

    // Paso 2: cada representante del payload.
    let mut seen: HashSet<Uuid> = HashSet::new();
    let mut has_primary = false;
    let mut link_responses = Vec::with_capacity(req.guardians.len());
    for input in &req.guardians {
        let guardian_id = resolve_guardian(&txn, input, now).await?;
        if !seen.insert(guardian_id) {
            return Err(errors::business_conflict(
                "student_guardian_exists",
                "This guardian appears more than once in the payload",
            ));
        }
        if input.is_primary {
            if has_primary {
                return Err(errors::business_conflict(
                    "duplicate_primary_guardian",
                    "This student already has a primary guardian",
                ));
            }
            has_primary = true;
        }
        let link = student_guardians::ActiveModel {
            id: ActiveValue::Set(Uuid::new_v4()),
            student_id: ActiveValue::Set(student.id),
            guardian_id: ActiveValue::Set(guardian_id),
            relationship: ActiveValue::Set(
                crate::views::directory::parse_relationship(&input.relationship)
                    .map_err(errors::validation_error)?,
            ),
            is_primary: ActiveValue::Set(input.is_primary),
            can_pick_up: ActiveValue::Set(input.can_pick_up),
            receives_notifications: ActiveValue::Set(input.receives_notifications),
            created_at: ActiveValue::Set(now),
        }
        .insert(&txn)
        .await
        .map_err(map_link_error)?;
        link_responses.push(StudentGuardianResponse::from(&link));
    }

    // Paso 3: la matrícula, reutilizando la lógica del alta suelta dentro de
    // la MISMA transacción (año abierto, FOR UPDATE del curso y cupos).
    let enrollment_id = match req.enrollment.as_ref() {
        Some(input) => {
            let created = enrollments::create_in_txn(
                &txn,
                student.id,
                input.course_id,
                input.enrollment_date,
                now,
                today,
            )
            .await?;
            Some(created.model.id)
        }
        None => None,
    };

    txn.commit().await?;

    // El alta compuesta la ejecuta un rol global: sin recorte por docente.
    let student_response = students_service::get(ctx, student.id, None).await?;
    let enrollment_response = match enrollment_id {
        Some(id) => Some(enrollments::get(ctx, id, None).await?),
        None => None,
    };
    Ok(CreateStudentFullResponse {
        student: student_response,
        guardians: link_responses,
        enrollment: enrollment_response,
    })
}

/// Resuelve el representante de una entrada del payload según la variante:
/// `guardian_id` existente, `person_id` reutilizable o `person` nueva.
async fn resolve_guardian(
    txn: &DatabaseTransaction,
    input: &FullGuardianInput,
    now: DateTimeWithTimeZone,
) -> Result<Uuid> {
    if let Some(guardian_id) = input.guardian_id {
        guardians::Model::find_active_by_id(txn, guardian_id).await?;
        return Ok(guardian_id);
    }

    let person_id = match input.person_id {
        Some(person_id) => people::Model::find_active_by_id(txn, person_id).await?.id,
        None => {
            let person = input.person.as_ref().ok_or_else(|| {
                errors::validation_error("a guardian needs guardian_id, person_id or person")
            })?;
            // Un documento duplicado aquí debe decir `guardian_document_taken`,
            // no el código genérico de persona.
            people_service::create_in_txn_with_code(txn, person, now, "guardian_document_taken")
                .await?
                .id
        }
    };

    if let Some(existing) = guardians::Model::find_active_by_person_id(txn, person_id).await? {
        return Ok(existing.id);
    }
    if guardians::Model::exists_for_person(txn, person_id).await? {
        return Err(errors::business_conflict(
            "person_already_guardian",
            "This person is already registered as a guardian",
        ));
    }

    let guardian = guardians::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        person_id: ActiveValue::Set(person_id),
        occupation: ActiveValue::Set(trimmed_opt(&input.occupation)),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(txn)
    .await?;
    Ok(guardian.id)
}
