//! Controladores del directorio: HTTP fino.
//!
//! Extracción, validación de forma, invocación al servicio de dominio y mapeo
//! de respuesta. Permisos: `*Read` para lectura y `*Manage` para escritura.

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use loco_rs::{model::query::PaginationQuery, prelude::*};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    controllers::enrollments::teacher_visible_courses,
    core::authz::{
        EmployeeManage, EmployeeRead, GuardianManage, GuardianRead, Permission, PersonManage,
        PersonRead, RequirePermission, Role, StudentManage, StudentRead,
    },
    errors,
    services::directory::{
        employees, employees_full, guardians, links, people, students, students_full,
    },
    views::directory::{
        CreateEmployeeFullRequest, CreateEmployeeRequest, CreateGuardianRequest,
        CreateStudentFullRequest, CreateStudentRequest, LinkGuardianRequest, ListEmployeesQuery,
        ListGuardiansQuery, ListStudentsQuery, PeopleSearchQuery, PeopleSearchResponse,
        PersonInput, UpdateEmployeeRequest, UpdateGuardianRequest, UpdatePersonRequest,
        UpdateStudentRequest,
    },
};

// ── Personas ───────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_person(
    State(ctx): State<AppContext>,
    _: RequirePermission<PersonManage>,
    Json(input): Json<PersonInput>,
) -> Result<Response> {
    input.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(people::create(&ctx, &input).await?)
}

#[debug_handler]
async fn list_people(
    State(ctx): State<AppContext>,
    Query(pagination): Query<PaginationQuery>,
    _: RequirePermission<PersonRead>,
    // El buscador y el directorio global son de oficina: el docente solo
    // consulta personas desde «Mi Curso» y desde la ficha de su estudiante.
    _: RequirePermission<EmployeeRead>,
) -> Result<Response> {
    format::json(people::list(&ctx, &pagination).await?)
}

#[debug_handler]
async fn get_person(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<PersonRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(people::get(&ctx, id, visible.as_deref()).await?)
}

/// Perfiles activos que cuelgan de la persona (empleado/estudiante/
/// representante). Mismo permiso que `GET /people/{id}`.
#[debug_handler]
async fn get_person_profiles(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<PersonRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(people::profiles(&ctx, id, visible.as_deref()).await?)
}

/// Búsqueda en servidor: documento exacto o texto libre, con perfiles y chips.
///
/// El docente no puede usar este buscador global: aunque tiene `PersonRead`,
/// su acceso al directorio está recortado a los cursos de su alcance.
#[debug_handler]
async fn search_people(
    State(ctx): State<AppContext>,
    Query(query): Query<PeopleSearchQuery>,
    user: CurrentUser,
    _: RequirePermission<PersonRead>,
) -> Result<Response> {
    if Role::from_claim(&user.0.role) == Some(Role::Teacher) {
        return Err(errors::forbidden());
    }
    query.validate().map_err(errors::validation_error)?;
    format::json(PeopleSearchResponse {
        items: people::search(&ctx, &query).await?,
    })
}

/// Autoriza la edición de una persona por perfil, no solo por permiso global.
///
/// `PersonManage` (Dirección/Coordinación) basta. Otros roles solo editan
/// personas con el perfil que gestionan: estudiante, representante o
/// empleado. Así Administración puede editar a un estudiante o a un
/// representante, pero no a un empleado puro; el docente no edita el
/// directorio.
async fn ensure_can_edit_person(
    ctx: &AppContext,
    user: &CurrentUser,
    person_id: Uuid,
) -> Result<()> {
    let role = Role::from_claim(&user.0.role).ok_or_else(errors::forbidden)?;
    if role.has_permission(Permission::PersonManage) {
        return Ok(());
    }
    let profiles = people::profiles_on(&ctx.db, person_id).await?;
    let allowed = (role.has_permission(Permission::StudentManage) && profiles.student.is_some())
        || (role.has_permission(Permission::GuardianManage) && profiles.guardian.is_some())
        || (role.has_permission(Permission::EmployeeManage) && profiles.employee.is_some());
    if allowed {
        Ok(())
    } else {
        Err(errors::forbidden())
    }
}

#[debug_handler]
async fn update_person(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    Json(req): Json<UpdatePersonRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    ensure_can_edit_person(&ctx, &user, id).await?;
    format::json(people::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_person(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<PersonManage>,
) -> Result<Response> {
    people::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Empleados ──────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_employee(
    State(ctx): State<AppContext>,
    _: RequirePermission<EmployeeManage>,
    Json(req): Json<CreateEmployeeRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(employees::create(&ctx, &req).await?)
}

/// Alta atómica de empleado + cuenta opcional. `EmployeeManage` siempre;
/// `UserManage` solo cuando se pide una cuenta.
#[debug_handler]
async fn create_employee_full(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<EmployeeManage>,
    Json(req): Json<CreateEmployeeFullRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    ensure_extra_permission(&user, Permission::UserManage, req.account.is_some())?;
    format::render()
        .status(StatusCode::CREATED)
        .json(employees_full::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_employees(
    State(ctx): State<AppContext>,
    Query(query): Query<ListEmployeesQuery>,
    _: RequirePermission<EmployeeRead>,
) -> Result<Response> {
    format::json(employees::list(&ctx, &query).await?)
}

#[debug_handler]
async fn get_employee(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EmployeeRead>,
) -> Result<Response> {
    format::json(employees::get(&ctx, id).await?)
}

#[debug_handler]
async fn update_employee(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EmployeeManage>,
    Json(req): Json<UpdateEmployeeRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(employees::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_employee(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<EmployeeManage>,
) -> Result<Response> {
    employees::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Estudiantes ────────────────────────────────────────────────────────────

#[debug_handler]
async fn create_student(
    State(ctx): State<AppContext>,
    _: RequirePermission<StudentManage>,
    Json(req): Json<CreateStudentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(students::create(&ctx, &req).await?)
}

/// Alta atómica de estudiante + representantes + matrícula. `StudentManage`
/// siempre; `GuardianManage` y `EnrollmentManage` según el payload.
#[debug_handler]
async fn create_student_full(
    State(ctx): State<AppContext>,
    user: CurrentUser,
    _: RequirePermission<StudentManage>,
    Json(req): Json<CreateStudentFullRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    ensure_extra_permission(&user, Permission::GuardianManage, !req.guardians.is_empty())?;
    ensure_extra_permission(
        &user,
        Permission::EnrollmentManage,
        req.enrollment.is_some(),
    )?;
    format::render()
        .status(StatusCode::CREATED)
        .json(students_full::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_students(
    State(ctx): State<AppContext>,
    Query(query): Query<ListStudentsQuery>,
    user: CurrentUser,
    _: RequirePermission<StudentRead>,
) -> Result<Response> {
    // Mismo alcance que `/enrollments`: lo listado en Mi Curso se puede abrir.
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(students::list(&ctx, &query, visible.as_deref()).await?)
}

#[debug_handler]
async fn get_student(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<StudentRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(students::get(&ctx, id, visible.as_deref()).await?)
}

#[debug_handler]
async fn update_student(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<StudentManage>,
    Json(req): Json<UpdateStudentRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(students::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_student(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<StudentManage>,
) -> Result<Response> {
    students::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Representantes ─────────────────────────────────────────────────────────

#[debug_handler]
async fn create_guardian(
    State(ctx): State<AppContext>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<CreateGuardianRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(guardians::create(&ctx, &req).await?)
}

#[debug_handler]
async fn list_guardians(
    State(ctx): State<AppContext>,
    Query(query): Query<ListGuardiansQuery>,
    user: CurrentUser,
    _: RequirePermission<GuardianRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(guardians::list(&ctx, &query, visible.as_deref()).await?)
}

#[debug_handler]
async fn get_guardian(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    user: CurrentUser,
    _: RequirePermission<GuardianRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(guardians::get(&ctx, id, visible.as_deref()).await?)
}

#[debug_handler]
async fn update_guardian(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<UpdateGuardianRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::json(guardians::update(&ctx, id, &req).await?)
}

#[debug_handler]
async fn delete_guardian(
    State(ctx): State<AppContext>,
    Path(id): Path<Uuid>,
    _: RequirePermission<GuardianManage>,
) -> Result<Response> {
    guardians::delete(&ctx, id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

// ── Vínculos estudiante-representante ──────────────────────────────────────

#[debug_handler]
async fn link_guardian(
    State(ctx): State<AppContext>,
    Path(student_id): Path<Uuid>,
    _: RequirePermission<GuardianManage>,
    Json(req): Json<LinkGuardianRequest>,
) -> Result<Response> {
    req.validate().map_err(errors::validation_error)?;
    format::render()
        .status(StatusCode::CREATED)
        .json(links::link(&ctx, student_id, &req).await?)
}

#[debug_handler]
async fn list_student_guardians(
    State(ctx): State<AppContext>,
    Path(student_id): Path<Uuid>,
    Query(pagination): Query<PaginationQuery>,
    user: CurrentUser,
    _: RequirePermission<GuardianRead>,
) -> Result<Response> {
    let visible = teacher_visible_courses(&ctx, &user).await?;
    format::json(links::list_for_student(&ctx, student_id, &pagination, visible.as_deref()).await?)
}

#[debug_handler]
async fn unlink_guardian(
    State(ctx): State<AppContext>,
    Path((student_id, guardian_id)): Path<(Uuid, Uuid)>,
    _: RequirePermission<GuardianManage>,
) -> Result<Response> {
    links::unlink(&ctx, student_id, guardian_id).await?;
    format::render().status(StatusCode::NO_CONTENT).empty()
}

/// Comprueba un permiso adicional solo cuando el payload lo requiere.
fn ensure_extra_permission(user: &CurrentUser, permission: Permission, needed: bool) -> Result<()> {
    if !needed {
        return Ok(());
    }
    let role = Role::from_claim(&user.0.role).ok_or_else(errors::forbidden)?;
    if role.has_permission(permission) {
        Ok(())
    } else {
        Err(errors::forbidden())
    }
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/v1")
        .add("/people", get(list_people).post(create_person))
        .add("/people/search", get(search_people))
        .add(
            "/people/{id}",
            get(get_person).patch(update_person).delete(delete_person),
        )
        .add("/people/{id}/profiles", get(get_person_profiles))
        .add("/employees", get(list_employees).post(create_employee))
        .add("/employees/full", post(create_employee_full))
        .add(
            "/employees/{id}",
            get(get_employee)
                .patch(update_employee)
                .delete(delete_employee),
        )
        .add("/students", get(list_students).post(create_student))
        .add("/students/full", post(create_student_full))
        .add(
            "/students/{id}",
            get(get_student)
                .patch(update_student)
                .delete(delete_student),
        )
        .add("/guardians", get(list_guardians).post(create_guardian))
        .add(
            "/guardians/{id}",
            get(get_guardian)
                .patch(update_guardian)
                .delete(delete_guardian),
        )
        .add(
            "/students/{student_id}/guardians",
            get(list_student_guardians).post(link_guardian),
        )
        .add(
            "/students/{student_id}/guardians/{guardian_id}",
            axum::routing::delete(unlink_guardian),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthClaims;

    fn user(role: &str) -> CurrentUser {
        CurrentUser(AuthClaims {
            sub: Uuid::from_u128(1),
            username: Some("usuario".to_string()),
            email: "usuario@test.edu".to_string(),
            role: role.to_string(),
            employee_id: None,
        })
    }

    #[test]
    fn conditional_permissions_only_run_when_needed() {
        let teacher = user("teacher");
        assert!(ensure_extra_permission(&teacher, Permission::GuardianManage, false).is_ok());
        assert!(ensure_extra_permission(&teacher, Permission::GuardianManage, true).is_err());

        let administrative = user("administrative");
        assert!(ensure_extra_permission(&administrative, Permission::UserManage, false).is_ok());
        assert!(ensure_extra_permission(&administrative, Permission::UserManage, true).is_err());
        assert!(ensure_extra_permission(&administrative, Permission::GuardianManage, true).is_ok());

        let director = user("director");
        assert!(ensure_extra_permission(&director, Permission::UserManage, true).is_ok());
    }
}
