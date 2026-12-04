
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
    services::enrollments::{create_enrollment_in_txn, get_enrollment},
    core::dto::directory::{
        CreateStudentFullRequest, CreateStudentFullResponse, FullGuardianInput,
        StudentGuardianResponse,
    },
};

pub async fn create(
    ctx: &AppContext,
    req: &CreateStudentFullRequest,
) -> Result<CreateStudentFullResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();
    let txn = ctx.db.begin().await?;

    let (student, _student_person_id) =
        students_service::create_in_txn(&txn, &req.student, now).await?;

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
                crate::core::dto::directory::parse_relationship(&input.relationship)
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

    let enrollment_id = match req.enrollment.as_ref() {
        Some(input) => {
            let created = create_enrollment_in_txn(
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

    let student_response = students_service::get(ctx, student.id, None).await?;
    let enrollment_response = match enrollment_id {
        Some(id) => Some(get_enrollment(ctx, id, None).await?),
        None => None,
    };
    Ok(CreateStudentFullResponse {
        student: student_response,
        guardians: link_responses,
        enrollment: enrollment_response,
    })
}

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
