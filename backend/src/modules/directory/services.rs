use chrono::Utc;
use sea_orm::{Set, TransactionTrait};
use uuid::Uuid;

use crate::core::errors::{AppError, constraint_name, is_unique_violation};
use crate::core::pagination::{Page, build_page, decode_cursor};
use crate::core::state::AppState;
use crate::entities::sea_orm_active_enums::{DocumentType, EmployeeType, GenderType};
use crate::entities::{employees, guardians, people, student_guardians, students};
use crate::modules::directory::dto::*;
use crate::modules::directory::repositories;

// ── Personas ──────────────────────────────────────────────────────────

pub async fn create_person(
    state: &AppState,
    input: PersonInput,
) -> Result<PersonResponse, AppError> {
    validate_person_input(&input)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let document_type = parse_document_type(input.document_type.as_deref())?;
    let gender = parse_gender(input.gender.as_deref())?;

    let txn = state.db.begin().await?;

    // Validar duplicidad de documento antes de insertar
    if let (Some(dt), Some(dn)) = (document_type.clone(), input.document_number.as_deref())
        && repositories::count_people_by_document(&txn, dt, dn).await? > 0
    {
        return Err(AppError::Conflict {
            code: "person_document_taken",
            message: "A person with this document already exists.".into(),
        });
    }

    let model = people::ActiveModel {
        id: Set(Uuid::new_v4()),
        first_names: Set(input.first_names.clone()),
        last_names: Set(input.last_names.clone()),
        document_type: Set(document_type),
        document_number: Set(input.document_number.clone()),
        birth_date: Set(input.birth_date),
        gender: Set(gender),
        address: Set(input.address.clone()),
        phone: Set(input.phone.clone()),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_person(&txn, model)
        .await
        .map_err(translate_person_db_err)?;

    // Email es citext (#[sea_orm(ignore)]): se setea con Expr::cust_with_values
    if let Some(email) = input.email.as_deref()
        && !email.is_empty()
    {
        repositories::set_person_email(&txn, inserted.id, Some(email)).await?;
    }

    txn.commit().await?;

    let person = repositories::find_person_by_id(&state.db, inserted.id)
        .await?
        .ok_or_else(|| AppError::Internal("person not found after insert".into()))?;
    Ok(to_person_response(&person))
}

pub async fn list_people(
    state: &AppState,
    query: ListPeopleQuery,
) -> Result<Page<PersonResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows = repositories::list_people_paginated(&state.db, cursor, u64::from(limit) + 1).await?;
    let page = build_page(rows, limit, |p| (p.created_at.with_timezone(&Utc), p.id));
    Ok(Page {
        items: page.items.iter().map(to_person_response).collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_person(state: &AppState, id: Uuid) -> Result<PersonResponse, AppError> {
    let person = repositories::find_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(to_person_response(&person))
}

pub async fn delete_person(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_person(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn update_person(
    state: &AppState,
    id: Uuid,
    req: UpdatePersonRequest,
) -> Result<PersonResponse, AppError> {
    validate_update_person_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let person = repositories::find_person_by_id(&txn, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let mut active: people::ActiveModel = person.into();
    if let Some(fn_) = req.first_names {
        active.first_names = Set(fn_);
    }
    if let Some(ln) = req.last_names {
        active.last_names = Set(ln);
    }
    if let Some(bd) = req.birth_date {
        active.birth_date = Set(Some(bd));
    }
    if let Some(g) = req.gender {
        let parsed = parse_gender(Some(&g))?;
        active.gender = Set(parsed);
    }
    if let Some(a) = req.address {
        active.address = Set(Some(a));
    }
    if let Some(p) = req.phone {
        active.phone = Set(Some(p));
    }
    active.updated_at = Set(now);

    let _ = repositories::update_person(&txn, active)
        .await
        .map_err(translate_person_db_err)?;

    // `email` es `citext` (`#[sea_orm(ignore)]`): se persiste con `Expr::cust_with_values`.
    // `Some("")` lo borra; `None` no lo toca (decidido por el consumidor con el body).
    if let Some(email) = req.email.as_deref() {
        let email_value: Option<&str> = if email.is_empty() { None } else { Some(email) };
        repositories::set_person_email(&txn, id, email_value).await?;
    }

    txn.commit().await?;

    let person = repositories::find_person_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::Internal("person not found after update".into()))?;
    Ok(to_person_response(&person))
}

// ── Empleados ─────────────────────────────────────────────────────────

pub async fn create_employee(
    state: &AppState,
    req: CreateEmployeeRequest,
) -> Result<EmployeeResponse, AppError> {
    let employee_type = parse_employee_type(&req.employee_type)?;
    validate_employee_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;

    // Validar duplicidad de employee_code antes de insertar
    if let Some(code) = req.employee_code.as_deref()
        && !code.is_empty()
        && repositories::count_employees_by_code(&txn, code).await? > 0
    {
        return Err(AppError::Conflict {
            code: "employee_code_taken",
            message: format!("Employee code '{code}' is already in use."),
        });
    }

    let employee_id = Uuid::new_v4();
    let model = employees::ActiveModel {
        id: Set(employee_id),
        person_id: Set(person_id),
        employee_code: Set(req.employee_code.clone()),
        employee_type: Set(employee_type),
        position: Set(req.position.clone()),
        specialty: Set(req.specialty.clone()),
        hired_on: Set(req.hired_on),
        ended_on: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let _ = repositories::insert_employee(&txn, model)
        .await
        .map_err(|e| translate_employee_db_err(e, &req))?;

    txn.commit().await?;

    let (emp, person) = repositories::find_employee_with_person_by_id(&state.db, employee_id)
        .await?
        .ok_or_else(|| AppError::Internal("employee not found after insert".into()))?;

    let person =
        person.ok_or_else(|| AppError::Internal("person not found for employee".into()))?;
    Ok(to_employee_response(&emp, &person))
}

pub async fn list_employees(
    state: &AppState,
    query: ListEmployeesQuery,
) -> Result<Page<EmployeeResponse>, AppError> {
    let et = match query.employee_type.as_deref() {
        Some("teacher") => Some(EmployeeType::Teacher),
        Some("administrative") => Some(EmployeeType::Administrative),
        Some("director") => Some(EmployeeType::Director),
        Some("coordinator") => Some(EmployeeType::Coordinator),
        Some(other) => {
            return Err(AppError::Validation(format!(
                "invalid employee_type '{other}'"
            )));
        }
        None => None,
    };

    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows =
        repositories::list_employees_paginated(&state.db, cursor, u64::from(limit) + 1, et).await?;
    let page = build_page(rows, limit, |(emp, _)| {
        (emp.created_at.with_timezone(&Utc), emp.id)
    });
    Ok(Page {
        items: page
            .items
            .into_iter()
            .filter_map(|(emp, person)| person.map(|p| to_employee_response(&emp, &p)))
            .collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_employee(state: &AppState, id: Uuid) -> Result<EmployeeResponse, AppError> {
    let (emp, person) = repositories::find_employee_with_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let person = person.ok_or(AppError::NotFound)?;
    Ok(to_employee_response(&emp, &person))
}

pub async fn delete_employee(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_employee(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn update_employee(
    state: &AppState,
    id: Uuid,
    req: UpdateEmployeeRequest,
) -> Result<EmployeeResponse, AppError> {
    validate_update_employee_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let employee = repositories::find_employee_with_person_by_id(&txn, id)
        .await?
        .ok_or(AppError::NotFound)?
        .0;

    if let Some(code) = req.employee_code.as_deref()
        && !code.is_empty()
        && code != employee.employee_code.as_deref().unwrap_or("")
        && repositories::count_employees_by_code(&txn, code).await? > 0
    {
        return Err(AppError::Conflict {
            code: "employee_code_taken",
            message: format!("Employee code '{code}' is already in use."),
        });
    }

    // Clonar los campos antes de mutar req; se usan para traducir el
    // `DbErr` en caso de violacion UNIQUE en la UPDATE.
    let employee_code_for_err = req.employee_code.clone();
    let employee_type_for_err = req.employee_type.clone();
    let position_for_err = req.position.clone();
    let specialty_for_err = req.specialty.clone();
    let hired_on_for_err = req.hired_on;

    let mut active: employees::ActiveModel = employee.into();
    if let Some(code) = req.employee_code {
        active.employee_code = Set(Some(code));
    }
    if let Some(t) = req.employee_type {
        active.employee_type = Set(parse_employee_type(&t)?);
    }
    if let Some(p) = req.position {
        active.position = Set(Some(p));
    }
    if let Some(s) = req.specialty {
        active.specialty = Set(Some(s));
    }
    if let Some(h) = req.hired_on {
        active.hired_on = Set(Some(h));
    }
    if let Some(e) = req.ended_on {
        active.ended_on = Set(Some(e));
    }
    active.updated_at = Set(now);

    let _ = repositories::update_employee(&txn, active)
        .await
        .map_err(|e| {
            translate_employee_db_err(
                e,
                &CreateEmployeeRequest {
                    person_id: None,
                    person: None,
                    employee_code: employee_code_for_err,
                    employee_type: employee_type_for_err.unwrap_or_default(),
                    position: position_for_err,
                    specialty: specialty_for_err,
                    hired_on: hired_on_for_err,
                },
            )
        })?;

    txn.commit().await?;

    let (emp, person) = repositories::find_employee_with_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let person = person.ok_or(AppError::NotFound)?;
    Ok(to_employee_response(&emp, &person))
}

// ── Estudiantes ───────────────────────────────────────────────────────

pub async fn create_student(
    state: &AppState,
    req: CreateStudentRequest,
) -> Result<StudentResponse, AppError> {
    validate_student_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;

    // Validar duplicidad de student_code antes de insertar
    if let Some(code) = req.student_code.as_deref()
        && !code.is_empty()
        && repositories::count_students_by_code(&txn, code).await? > 0
    {
        return Err(AppError::Conflict {
            code: "student_code_taken",
            message: format!("Student code '{code}' is already in use."),
        });
    }

    let student_id = Uuid::new_v4();
    let model = students::ActiveModel {
        id: Set(student_id),
        person_id: Set(person_id),
        student_code: Set(req.student_code.clone()),
        admission_date: Set(req.admission_date),
        exit_date: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let _ = repositories::insert_student(&txn, model)
        .await
        .map_err(|e| translate_student_db_err(e, &req))?;

    txn.commit().await?;

    let (stu, person) = repositories::find_student_with_person_by_id(&state.db, student_id)
        .await?
        .ok_or_else(|| AppError::Internal("student not found after insert".into()))?;
    let person = person.ok_or_else(|| AppError::Internal("person not found for student".into()))?;
    Ok(to_student_response(&stu, &person))
}

pub async fn list_students(
    state: &AppState,
    query: ListStudentsQuery,
) -> Result<Page<StudentResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows =
        repositories::list_students_paginated(&state.db, cursor, u64::from(limit) + 1).await?;
    let page = build_page(rows, limit, |(stu, _)| {
        (stu.created_at.with_timezone(&Utc), stu.id)
    });
    Ok(Page {
        items: page
            .items
            .into_iter()
            .filter_map(|(stu, person)| person.map(|p| to_student_response(&stu, &p)))
            .collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_student(state: &AppState, id: Uuid) -> Result<StudentResponse, AppError> {
    let (stu, person) = repositories::find_student_with_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let person = person.ok_or(AppError::NotFound)?;
    Ok(to_student_response(&stu, &person))
}

pub async fn delete_student(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_student(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn update_student(
    state: &AppState,
    id: Uuid,
    req: UpdateStudentRequest,
) -> Result<StudentResponse, AppError> {
    validate_update_student_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let student = repositories::find_student_with_person_by_id(&txn, id)
        .await?
        .ok_or(AppError::NotFound)?
        .0;

    if let Some(code) = req.student_code.as_deref()
        && !code.is_empty()
        && code != student.student_code.as_deref().unwrap_or("")
        && repositories::count_students_by_code(&txn, code).await? > 0
    {
        return Err(AppError::Conflict {
            code: "student_code_taken",
            message: format!("Student code '{code}' is already in use."),
        });
    }

    let student_code_for_err = req.student_code.clone();
    let mut active: students::ActiveModel = student.into();
    if let Some(code) = req.student_code {
        active.student_code = Set(Some(code));
    }
    if let Some(d) = req.admission_date {
        active.admission_date = Set(Some(d));
    }
    if let Some(d) = req.exit_date {
        active.exit_date = Set(Some(d));
    }
    active.updated_at = Set(now);

    let _ = repositories::update_student(&txn, active)
        .await
        .map_err(|e| {
            translate_student_db_err(
                e,
                &CreateStudentRequest {
                    person_id: None,
                    person: None,
                    student_code: student_code_for_err,
                    admission_date: None,
                },
            )
        })?;

    txn.commit().await?;

    let (stu, person) = repositories::find_student_with_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let person = person.ok_or(AppError::NotFound)?;
    Ok(to_student_response(&stu, &person))
}

// ── Representantes ────────────────────────────────────────────────────

pub async fn create_guardian(
    state: &AppState,
    req: CreateGuardianRequest,
) -> Result<GuardianResponse, AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let person_id = resolve_or_create_person(&txn, req.person_id, req.person.as_ref(), now).await?;

    let guardian_id = Uuid::new_v4();
    let model = guardians::ActiveModel {
        id: Set(guardian_id),
        person_id: Set(person_id),
        occupation: Set(req.occupation.clone()),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let _ = repositories::insert_guardian(&txn, model).await?;

    txn.commit().await?;

    let (gua, person) = repositories::find_guardian_with_person_by_id(&state.db, guardian_id)
        .await?
        .ok_or_else(|| AppError::Internal("guardian not found after insert".into()))?;
    let person =
        person.ok_or_else(|| AppError::Internal("person not found for guardian".into()))?;
    Ok(to_guardian_response(&gua, &person))
}

pub async fn list_guardians(
    state: &AppState,
    query: ListGuardiansQuery,
) -> Result<Page<GuardianResponse>, AppError> {
    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows =
        repositories::list_guardians_paginated(&state.db, cursor, u64::from(limit) + 1).await?;
    let page = build_page(rows, limit, |(gua, _)| {
        (gua.created_at.with_timezone(&Utc), gua.id)
    });
    Ok(Page {
        items: page
            .items
            .into_iter()
            .filter_map(|(gua, person)| person.map(|p| to_guardian_response(&gua, &p)))
            .collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn get_guardian(state: &AppState, id: Uuid) -> Result<GuardianResponse, AppError> {
    let (gua, person) = repositories::find_guardian_with_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let person = person.ok_or(AppError::NotFound)?;
    Ok(to_guardian_response(&gua, &person))
}

pub async fn delete_guardian(state: &AppState, id: Uuid) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let deleted = repositories::soft_delete_guardian(&state.db, id, now).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn update_guardian(
    state: &AppState,
    id: Uuid,
    req: UpdateGuardianRequest,
) -> Result<GuardianResponse, AppError> {
    validate_update_guardian_request(&req)?;

    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();

    let txn = state.db.begin().await?;

    let guardian = repositories::find_guardian_with_person_by_id(&txn, id)
        .await?
        .ok_or(AppError::NotFound)?
        .0;

    let mut active: guardians::ActiveModel = guardian.into();
    if let Some(o) = req.occupation {
        active.occupation = Set(Some(o));
    }
    active.updated_at = Set(now);

    let _ = repositories::update_guardian(&txn, active).await?;

    txn.commit().await?;

    let (gua, person) = repositories::find_guardian_with_person_by_id(&state.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let person = person.ok_or(AppError::NotFound)?;
    Ok(to_guardian_response(&gua, &person))
}

// ── Relación estudiante-representante ─────────────────────────────────

pub async fn link_guardian_to_student(
    state: &AppState,
    student_id: Uuid,
    req: LinkGuardianRequest,
) -> Result<StudentGuardianResponse, AppError> {
    if req.relationship.trim().is_empty() {
        return Err(AppError::Validation("relationship is required".into()));
    }
    if req.relationship.len() > 50 {
        return Err(AppError::Validation(
            "relationship must be at most 50 characters".into(),
        ));
    }

    // Verificar que el estudiante existe
    let student = repositories::find_student_by_id(&state.db, student_id).await?;
    if student.is_none() {
        return Err(AppError::NotFound);
    }

    // Verificar que el representante existe
    let guardian = repositories::find_guardian_by_id(&state.db, req.guardian_id).await?;
    if guardian.is_none() {
        return Err(AppError::NotFound);
    }

    // Si is_primary, verificar que no haya ya uno principal
    if req.is_primary {
        let count =
            repositories::count_primary_guardians_for_student(&state.db, student_id).await?;
        if count > 0 {
            return Err(AppError::Conflict {
                code: "duplicate_primary_guardian",
                message: "This student already has a primary guardian.".into(),
            });
        }
    }

    let id = Uuid::new_v4();
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = Utc::now().into();
    let model = student_guardians::ActiveModel {
        id: Set(id),
        student_id: Set(student_id),
        guardian_id: Set(req.guardian_id),
        relationship: Set(req.relationship.clone()),
        is_primary: Set(req.is_primary),
        can_pick_up: Set(req.can_pick_up),
        receives_notifications: Set(req.receives_notifications),
        created_at: Set(now),
    };

    let inserted = repositories::link_guardian(&state.db, model)
        .await
        .map_err(translate_student_guardian_db_err)?;

    Ok(to_student_guardian_response(&inserted))
}

pub async fn list_guardians_for_student(
    state: &AppState,
    student_id: Uuid,
    query: ListStudentGuardiansQuery,
) -> Result<Page<StudentGuardianResponse>, AppError> {
    let student = repositories::find_student_by_id(&state.db, student_id).await?;
    if student.is_none() {
        return Err(AppError::NotFound);
    }

    let limit = query.pagination.effective_limit();
    let cursor = match query.pagination.cursor.as_deref() {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let rows = repositories::list_student_guardians_paginated(
        &state.db,
        student_id,
        cursor,
        u64::from(limit) + 1,
    )
    .await?;
    let page = build_page(rows, limit, |m| (m.created_at.with_timezone(&Utc), m.id));
    Ok(Page {
        items: page
            .items
            .iter()
            .map(to_student_guardian_response)
            .collect(),
        next_cursor: page.next_cursor,
    })
}

pub async fn unlink_guardian_from_student(
    state: &AppState,
    student_id: Uuid,
    guardian_id: Uuid,
) -> Result<(), AppError> {
    let deleted = repositories::unlink_guardian(&state.db, student_id, guardian_id).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// ── Helper: resolver o crear persona ──────────────────────────────────

async fn resolve_or_create_person(
    txn: &sea_orm::DatabaseTransaction,
    person_id: Option<Uuid>,
    person_input: Option<&PersonInput>,
    now: sea_orm::entity::prelude::DateTimeWithTimeZone,
) -> Result<Uuid, AppError> {
    if let Some(pid) = person_id {
        let row = repositories::find_person_by_id(txn, pid).await?;
        if row.is_none() {
            return Err(AppError::NotFound);
        }
        return Ok(pid);
    }

    let input = person_input.ok_or_else(|| {
        AppError::Validation("either person_id or person must be provided".into())
    })?;

    validate_person_input(input)?;

    let document_type = parse_document_type(input.document_type.as_deref())?;
    let gender = parse_gender(input.gender.as_deref())?;

    // Validar duplicidad de documento
    if let (Some(dt), Some(dn)) = (document_type.clone(), input.document_number.as_deref())
        && repositories::count_people_by_document(txn, dt, dn).await? > 0
    {
        return Err(AppError::Conflict {
            code: "person_document_taken",
            message: "A person with this document already exists.".into(),
        });
    }

    let model = people::ActiveModel {
        id: Set(Uuid::new_v4()),
        first_names: Set(input.first_names.clone()),
        last_names: Set(input.last_names.clone()),
        document_type: Set(document_type),
        document_number: Set(input.document_number.clone()),
        birth_date: Set(input.birth_date),
        gender: Set(gender),
        address: Set(input.address.clone()),
        phone: Set(input.phone.clone()),
        created_at: Set(now),
        updated_at: Set(now),
        deleted_at: Set(None),
    };

    let inserted = repositories::insert_person(txn, model)
        .await
        .map_err(translate_person_db_err)?;

    if let Some(email) = input.email.as_deref()
        && !email.is_empty()
    {
        repositories::set_person_email(txn, inserted.id, Some(email)).await?;
    }

    Ok(inserted.id)
}

// ── Validaciones ──────────────────────────────────────────────────────

fn validate_person_input(input: &PersonInput) -> Result<(), AppError> {
    if input.first_names.trim().is_empty() || input.last_names.trim().is_empty() {
        return Err(AppError::Validation(
            "first_names and last_names are required".into(),
        ));
    }
    if input.first_names.len() > 100 || input.last_names.len() > 100 {
        return Err(AppError::Validation(
            "first_names and last_names must be at most 100 characters".into(),
        ));
    }
    match (
        input.document_type.as_deref(),
        input.document_number.as_deref(),
    ) {
        (Some(_), None) | (None, Some(_)) => {
            return Err(AppError::Validation(
                "document_type and document_number must be provided together".into(),
            ));
        }
        _ => {}
    }
    if let Some(num) = input.document_number.as_deref()
        && num.len() > 30
    {
        return Err(AppError::Validation(
            "document_number must be at most 30 characters".into(),
        ));
    }
    if let Some(email) = input.email.as_deref()
        && !email.is_empty()
        && (!email.contains('@') || email.len() > 254)
    {
        return Err(AppError::Validation("invalid email format".into()));
    }
    Ok(())
}

fn validate_employee_request(req: &CreateEmployeeRequest) -> Result<(), AppError> {
    if req.person_id.is_none() && req.person.is_none() {
        return Err(AppError::Validation(
            "either person_id or person must be provided".into(),
        ));
    }
    if let Some(code) = req.employee_code.as_deref()
        && code.len() > 30
    {
        return Err(AppError::Validation(
            "employee_code must be at most 30 characters".into(),
        ));
    }
    if let Some(pos) = req.position.as_deref()
        && pos.len() > 100
    {
        return Err(AppError::Validation(
            "position must be at most 100 characters".into(),
        ));
    }
    if let Some(spec) = req.specialty.as_deref()
        && spec.len() > 150
    {
        return Err(AppError::Validation(
            "specialty must be at most 150 characters".into(),
        ));
    }
    Ok(())
}

fn validate_student_request(req: &CreateStudentRequest) -> Result<(), AppError> {
    if req.person_id.is_none() && req.person.is_none() {
        return Err(AppError::Validation(
            "either person_id or person must be provided".into(),
        ));
    }
    if let Some(code) = req.student_code.as_deref()
        && code.len() > 50
    {
        return Err(AppError::Validation(
            "student_code must be at most 50 characters".into(),
        ));
    }
    Ok(())
}

fn validate_update_person_request(req: &UpdatePersonRequest) -> Result<(), AppError> {
    if req.first_names.is_none()
        && req.last_names.is_none()
        && req.birth_date.is_none()
        && req.gender.is_none()
        && req.address.is_none()
        && req.phone.is_none()
        && req.email.is_none()
    {
        return Err(AppError::Validation(
            "at least one field must be provided".into(),
        ));
    }
    if let Some(fn_) = req.first_names.as_deref()
        && (fn_.trim().is_empty() || fn_.len() > 100)
    {
        return Err(AppError::Validation(
            "first_names must be 1-100 characters".into(),
        ));
    }
    if let Some(ln) = req.last_names.as_deref()
        && (ln.trim().is_empty() || ln.len() > 100)
    {
        return Err(AppError::Validation(
            "last_names must be 1-100 characters".into(),
        ));
    }
    if let Some(email) = req.email.as_deref()
        && !email.is_empty()
        && (!email.contains('@') || email.len() > 254)
    {
        return Err(AppError::Validation("invalid email format".into()));
    }
    Ok(())
}

fn validate_update_employee_request(req: &UpdateEmployeeRequest) -> Result<(), AppError> {
    if req.employee_code.is_none()
        && req.employee_type.is_none()
        && req.position.is_none()
        && req.specialty.is_none()
        && req.hired_on.is_none()
        && req.ended_on.is_none()
    {
        return Err(AppError::Validation(
            "at least one field must be provided".into(),
        ));
    }
    if let Some(code) = req.employee_code.as_deref()
        && code.len() > 30
    {
        return Err(AppError::Validation(
            "employee_code must be at most 30 characters".into(),
        ));
    }
    if let Some(pos) = req.position.as_deref()
        && pos.len() > 100
    {
        return Err(AppError::Validation(
            "position must be at most 100 characters".into(),
        ));
    }
    if let Some(spec) = req.specialty.as_deref()
        && spec.len() > 150
    {
        return Err(AppError::Validation(
            "specialty must be at most 150 characters".into(),
        ));
    }
    Ok(())
}

fn validate_update_student_request(req: &UpdateStudentRequest) -> Result<(), AppError> {
    if req.student_code.is_none() && req.admission_date.is_none() && req.exit_date.is_none() {
        return Err(AppError::Validation(
            "at least one field must be provided".into(),
        ));
    }
    if let Some(code) = req.student_code.as_deref()
        && code.len() > 50
    {
        return Err(AppError::Validation(
            "student_code must be at most 50 characters".into(),
        ));
    }
    Ok(())
}

fn validate_update_guardian_request(req: &UpdateGuardianRequest) -> Result<(), AppError> {
    if req.occupation.is_none() {
        return Err(AppError::Validation(
            "at least one field must be provided".into(),
        ));
    }
    if let Some(o) = req.occupation.as_deref()
        && o.len() > 100
    {
        return Err(AppError::Validation(
            "occupation must be at most 100 characters".into(),
        ));
    }
    Ok(())
}

fn parse_document_type(doc_type: Option<&str>) -> Result<Option<DocumentType>, AppError> {
    match doc_type {
        Some("V") => Ok(Some(DocumentType::V)),
        Some("E") => Ok(Some(DocumentType::E)),
        Some("P") => Ok(Some(DocumentType::P)),
        Some(other) => Err(AppError::Validation(format!(
            "invalid document_type '{other}' (expected V|E|P)"
        ))),
        None => Ok(None),
    }
}

fn parse_gender(gender: Option<&str>) -> Result<GenderType, AppError> {
    match gender {
        Some("male") => Ok(GenderType::Male),
        Some("female") => Ok(GenderType::Female),
        Some("other") => Ok(GenderType::Other),
        Some("unspecified") | None => Ok(GenderType::Unspecified),
        Some(other) => Err(AppError::Validation(format!("invalid gender '{other}'"))),
    }
}

fn parse_employee_type(s: &str) -> Result<EmployeeType, AppError> {
    match s {
        "teacher" => Ok(EmployeeType::Teacher),
        "administrative" => Ok(EmployeeType::Administrative),
        "director" => Ok(EmployeeType::Director),
        "coordinator" => Ok(EmployeeType::Coordinator),
        _ => Err(AppError::Validation(format!(
            "invalid employee_type '{s}' (expected teacher, administrative, director, coordinator)"
        ))),
    }
}

// ── Traducción de errores de DB ───────────────────────────────────────

fn translate_person_db_err(err: AppError) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_people_document_active") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "person_document_taken",
            message: "A person with this document already exists.".into(),
        };
    }
    err
}

fn translate_employee_db_err(err: AppError, req: &CreateEmployeeRequest) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_employees_code_active") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "employee_code_taken",
            message: format!(
                "Employee code '{}' is already in use.",
                req.employee_code.as_deref().unwrap_or("")
            ),
        };
    }
    err
}

fn translate_student_db_err(err: AppError, req: &CreateStudentRequest) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_students_code_active") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "student_code_taken",
            message: format!(
                "Student code '{}' is already in use.",
                req.student_code.as_deref().unwrap_or("")
            ),
        };
    }
    err
}

fn translate_student_guardian_db_err(err: AppError) -> AppError {
    let AppError::Db(db_err) = &err else {
        return err;
    };
    if is_unique_violation(db_err)
        && let Some("ux_student_guardian") = constraint_name(db_err)
    {
        return AppError::Conflict {
            code: "student_guardian_exists",
            message: "This guardian is already linked to this student.".into(),
        };
    }
    err
}

// ── Conversores a DTO de respuesta ────────────────────────────────────

/// Convierte un `people::Model` a `PersonResponse`. El campo `email` es
/// `citext` y la entidad lo marca `#[sea_orm(ignore)]`, por lo que no está
/// disponible en el modelo; se devuelve `None`.
fn to_person_response(p: &people::Model) -> PersonResponse {
    PersonResponse {
        id: p.id,
        first_names: p.first_names.clone(),
        last_names: p.last_names.clone(),
        document_type: p.document_type.as_ref().map(|dt| {
            match dt {
                DocumentType::V => "V",
                DocumentType::E => "E",
                DocumentType::P => "P",
            }
            .to_string()
        }),
        document_number: p.document_number.clone(),
        birth_date: p.birth_date,
        gender: match p.gender {
            GenderType::Male => "male",
            GenderType::Female => "female",
            GenderType::Other => "other",
            GenderType::Unspecified => "unspecified",
        }
        .to_string(),
        address: p.address.clone(),
        phone: p.phone.clone(),
        email: None, // citext: #[sea_orm(ignore)] — no disponible en el modelo
    }
}

fn to_employee_response(emp: &employees::Model, person: &people::Model) -> EmployeeResponse {
    EmployeeResponse {
        id: emp.id,
        person_id: emp.person_id,
        employee_code: emp.employee_code.clone(),
        employee_type: match emp.employee_type {
            EmployeeType::Teacher => "teacher",
            EmployeeType::Administrative => "administrative",
            EmployeeType::Director => "director",
            EmployeeType::Coordinator => "coordinator",
        }
        .to_string(),
        position: emp.position.clone(),
        specialty: emp.specialty.clone(),
        hired_on: emp.hired_on,
        ended_on: emp.ended_on,
        person: to_person_response(person),
    }
}

fn to_student_response(stu: &students::Model, person: &people::Model) -> StudentResponse {
    StudentResponse {
        id: stu.id,
        person_id: stu.person_id,
        student_code: stu.student_code.clone(),
        admission_date: stu.admission_date,
        exit_date: stu.exit_date,
        person: to_person_response(person),
    }
}

fn to_guardian_response(gua: &guardians::Model, person: &people::Model) -> GuardianResponse {
    GuardianResponse {
        id: gua.id,
        person_id: gua.person_id,
        occupation: gua.occupation.clone(),
        person: to_person_response(person),
    }
}

fn to_student_guardian_response(m: &student_guardians::Model) -> StudentGuardianResponse {
    StudentGuardianResponse {
        id: m.id,
        student_id: m.student_id,
        guardian_id: m.guardian_id,
        relationship: m.relationship.clone(),
        is_primary: m.is_primary,
        can_pick_up: m.can_pick_up,
        receives_notifications: m.receives_notifications,
    }
}
