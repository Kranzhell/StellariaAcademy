//! Tarea `seed`: escenario de demostración E2E de un colegio venezolano.
//!
//! Puebla una base **limpia** usando los servicios de dominio (nunca HTTP), de
//! modo que la propia seed respete las invariantes pedagógicas y genere trazas
//! reales de auditoría. El escenario cubre Preescolar, Primaria y Bachillerato:
//! año activo con tres lapsos abiertos, personal con credenciales de acceso,
//! aulas, bloques horarios, estudiantes con representantes, matrículas,
//! evaluaciones, notas, cierres de lapso, cierres anuales y una reparación
//! aprobada.
//!
//! Uso:
//!
//! ```sh
//! cargo loco db reset
//! cargo loco task seed
//! ```
//!
//! Falla de forma explícita si la base ya tiene usuarios.

use async_trait::async_trait;
use chrono::{NaiveDate, NaiveTime};
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::{
    models::{
        _entities::sea_orm_active_enums::{AnnualResultStatus, TeacherAssignmentStatus},
        annual_subject_results, teacher_assignments,
        users::{self, RegisterParams},
    },
    services::{
        academic_calendar::{levels, terms, years},
        audit::AuditActor,
        directory::{employees, guardians, links, students},
        enrollments::{course_subjects, courses, enrollments, subjects},
        grading::{
            access::GradingAccess, annual, evaluations, grades, remediation, report_card,
            term_results,
        },
        identity::auth,
        scheduling::{classrooms, slots},
    },
    views::{
        academic_calendar::{CreateSchoolYearRequest, UpdateSchoolYearRequest, UpdateTermRequest},
        auth::BootstrapParams,
        directory::{
            CreateEmployeeRequest, CreateGuardianRequest, CreateStudentRequest,
            LinkGuardianRequest, PersonInput,
        },
        enrollments::{
            CourseResponse, CreateCourseRequest, CreateCourseSubjectRequest,
            CreateEnrollmentRequest, CreateSubjectRequest,
        },
        grading::{
            CalculateTermResultsRequest, CreateEvaluationRequest, GradeRequest, RemediationRequest,
            TermResultEntry, UpdateEvaluationRequest,
        },
        scheduling::{CreateClassroomRequest, CreateScheduleSlotRequest},
    },
};

const YEAR_START: i32 = 2026;
const DIRECTOR_USERNAME: &str = "director";
const DIRECTOR_EMAIL: &str = "director@stellaria.edu.ve";
/// Contraseña compartida por todas las cuentas de demostración.
const DEMO_PASSWORD: &str = "Stellaria2026!";

/// Tarea de siembra del escenario de demostración.
pub struct Seed;

#[async_trait]
impl Task for Seed {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "seed".to_string(),
            detail: "Puebla una base limpia con el colegio de demostración (Preescolar, Primaria y Bachillerato)"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &task::Vars) -> Result<()> {
        seed(ctx).await
    }
}

/// Estructura del colegio de demostración, resuelta durante la siembra.
struct Demo {
    year_id: Uuid,
    term_ids: Vec<Uuid>,
}

async fn seed(ctx: &AppContext) -> Result<()> {
    if users::Model::any_exists(&ctx.db).await? {
        return Err(Error::Message(
            "the database already has users; run `cargo loco db reset` before `cargo loco task seed`"
                .to_string(),
        ));
    }

    let (director, _role) = auth::bootstrap(
        ctx,
        &BootstrapParams {
            username: DIRECTOR_USERNAME.to_string(),
            email: DIRECTOR_EMAIL.to_string(),
            password: DEMO_PASSWORD.to_string(),
            first_names: "María".to_string(),
            last_names: "González".to_string(),
            document_type: None,
            document_number: None,
        },
    )
    .await?;
    let actor = AuditActor::new(Some(director.id), director.employee_id);
    let access = GradingAccess::full(Some(director.id), director.employee_id);
    tracing::info!(director = DIRECTOR_USERNAME, "seed: director creado");

    let demo = create_calendar(ctx, &actor).await?;
    let staff = create_staff(ctx).await?;
    let subjects = create_subjects(ctx).await?;

    let classrooms = create_classrooms(ctx).await?;
    let preescolar = build_preescolar(ctx, &demo, &staff, &subjects).await?;
    let primary = build_primary(ctx, &demo, &staff, &subjects).await?;
    let bachillerato = build_bachillerato(ctx, &demo, &staff, &subjects).await?;

    seed_preescolar_grading(ctx, &demo, &preescolar, &access).await?;
    seed_primary_grading(ctx, &demo, &primary, &access).await?;
    seed_bachillerato_grading(ctx, &demo, &bachillerato, &access).await?;
    close_annual_results(ctx, &[&preescolar, &primary, &bachillerato], &access).await?;
    apply_demo_remediation(ctx, &bachillerato, &access).await?;
    create_schedule_slots(
        ctx,
        &demo,
        &preescolar,
        &primary,
        &bachillerato,
        &classrooms,
    )
    .await?;
    verify_report_cards(ctx, &primary, &bachillerato, &access).await?;

    tracing::info!(
        username = DIRECTOR_USERNAME,
        password = DEMO_PASSWORD,
        "seed: escenario de demostración listo"
    );
    log_credentials();
    Ok(())
}

// ── Calendario ─────────────────────────────────────────────────────────────

async fn create_calendar(ctx: &AppContext, actor: &AuditActor) -> Result<Demo> {
    let year = years::create(
        ctx,
        &CreateSchoolYearRequest {
            year_start: YEAR_START,
            start_date: None,
            end_date: None,
        },
    )
    .await?;
    years::update(
        ctx,
        year.id,
        &UpdateSchoolYearRequest {
            start_date: None,
            end_date: None,
            status: Some("active".to_string()),
        },
        actor,
    )
    .await?;

    let term_models = terms::list(ctx, year.id).await?;
    for term in &term_models {
        terms::update(
            ctx,
            year.id,
            term.id,
            &UpdateTermRequest {
                start_date: None,
                end_date: None,
                is_open: Some(true),
                force_open: None,
            },
            actor,
        )
        .await?;
    }
    tracing::info!(year = %year.name, "seed: año escolar activo con tres lapsos abiertos");

    Ok(Demo {
        year_id: year.id,
        term_ids: term_models.iter().map(|term| term.id).collect(),
    })
}

// ── Personal ───────────────────────────────────────────────────────────────

/// Empleados con acceso al sistema, indexados por clave legible.
struct Staff {
    preescolar_teacher: Uuid,
    primary_teacher: Uuid,
    primary_specialist: Uuid,
    math_teacher: Uuid,
    language_teacher: Uuid,
    science_teacher: Uuid,
    history_teacher: Uuid,
}

async fn create_staff(ctx: &AppContext) -> Result<Staff> {
    let _ = create_staff_account(
        ctx,
        "COORD-001",
        "coordinator",
        "Carolina",
        "Rodríguez",
        "coordinador",
        "coordinador@stellaria.edu.ve",
    )
    .await?;
    let _ = create_staff_account(
        ctx,
        "ADM-001",
        "administrative",
        "Luis",
        "Martínez",
        "administrativo",
        "administrativo@stellaria.edu.ve",
    )
    .await?;
    let (preescolar_teacher, _) = create_staff_account(
        ctx,
        "DOC-001",
        "teacher",
        "Ana",
        "Pérez",
        "docente.preescolar",
        "preescolar@stellaria.edu.ve",
    )
    .await?;
    let (primary_teacher, _) = create_staff_account(
        ctx,
        "DOC-002",
        "teacher",
        "José",
        "Ramírez",
        "docente.primaria",
        "primaria@stellaria.edu.ve",
    )
    .await?;
    let (primary_specialist, _) = create_staff_account(
        ctx,
        "DOC-003",
        "teacher",
        "Emily",
        "Torres",
        "docente.ingles",
        "ingles@stellaria.edu.ve",
    )
    .await?;
    let (math_teacher, _) = create_staff_account(
        ctx,
        "DOC-004",
        "teacher",
        "Pedro",
        "Salazar",
        "docente.matematica",
        "matematica@stellaria.edu.ve",
    )
    .await?;
    let (language_teacher, _) = create_staff_account(
        ctx,
        "DOC-005",
        "teacher",
        "Gabriela",
        "Mendoza",
        "docente.lengua",
        "lengua@stellaria.edu.ve",
    )
    .await?;
    let (science_teacher, _) = create_staff_account(
        ctx,
        "DOC-006",
        "teacher",
        "Ricardo",
        "Vargas",
        "docente.ciencias",
        "ciencias@stellaria.edu.ve",
    )
    .await?;
    let (history_teacher, _) = create_staff_account(
        ctx,
        "DOC-007",
        "teacher",
        "Beatriz",
        "Castro",
        "docente.historia",
        "historia@stellaria.edu.ve",
    )
    .await?;

    tracing::info!("seed: personal docente y administrativo creado");
    Ok(Staff {
        preescolar_teacher,
        primary_teacher,
        primary_specialist,
        math_teacher,
        language_teacher,
        science_teacher,
        history_teacher,
    })
}

async fn create_staff_account(
    ctx: &AppContext,
    code: &str,
    employee_type: &str,
    first_names: &str,
    last_names: &str,
    username: &str,
    email: &str,
) -> Result<(Uuid, Uuid)> {
    let employee = employees::create(
        ctx,
        &CreateEmployeeRequest {
            person_id: None,
            person: Some(PersonInput {
                first_names: first_names.to_string(),
                last_names: last_names.to_string(),
                document_type: None,
                document_number: None,
                birth_date: None,
                gender: None,
                address: None,
                phone: None,
                email: Some(email.to_string()),
            }),
            employee_code: Some(code.to_string()),
            employee_type: employee_type.to_string(),
            position: None,
            specialty: None,
            hired_on: None,
        },
    )
    .await?;

    let user = users::Model::create_with_password(
        &ctx.db,
        &RegisterParams {
            username: username.to_string(),
            email: email.to_string(),
            password: DEMO_PASSWORD.to_string(),
        },
    )
    .await?;
    let user_id = user.id;
    let mut active: users::ActiveModel = user.into();
    active.employee_id = ActiveValue::Set(Some(employee.id));
    active.update(&ctx.db).await?;
    Ok((employee.id, user_id))
}

// ── Materias ───────────────────────────────────────────────────────────────

struct Subjects {
    lengua: Uuid,
    matematica: Uuid,
    ciencias: Uuid,
    sociales: Uuid,
    ingles: Uuid,
    educacion_fisica: Uuid,
    historia: Uuid,
    fisica: Uuid,
    quimica: Uuid,
}

/// El `code` de cada materia declara su alcance en el pensum (`PRE`, `PRI`,
/// `BAC`, `BAC{n}`); la UI filtra por él en el selector de materias.
async fn create_subjects(ctx: &AppContext) -> Result<Subjects> {
    let lengua = create_subject(ctx, "LEN.PRE.PRI", "Lengua y Literatura", false, 1).await?;
    let matematica = create_subject(ctx, "MAT.PRI.BAC", "Matemática", false, 2).await?;
    let ciencias = create_subject(ctx, "CNA.PRE.PRI", "Ciencias Naturales", false, 3).await?;
    let sociales = create_subject(ctx, "CSO.PRI", "Ciencias Sociales", false, 4).await?;
    let ingles = create_subject(ctx, "ING.PRI.BAC", "Inglés", true, 5).await?;
    let educacion_fisica = create_subject(ctx, "EFI.PRI.BAC", "Educación Física", true, 6).await?;
    let historia = create_subject(ctx, "HVE.BAC", "Historia de Venezuela", true, 7).await?;
    let fisica = create_subject(ctx, "FIS.BAC3", "Física", false, 8).await?;
    let quimica = create_subject(ctx, "QUI.BAC3", "Química", false, 9).await?;
    tracing::info!("seed: materias del pensum creadas");
    Ok(Subjects {
        lengua,
        matematica,
        ciencias,
        sociales,
        ingles,
        educacion_fisica,
        historia,
        fisica,
        quimica,
    })
}

async fn create_subject(
    ctx: &AppContext,
    code: &str,
    name: &str,
    is_specialty: bool,
    order: i32,
) -> Result<Uuid> {
    let subject = subjects::create(
        ctx,
        &CreateSubjectRequest {
            code: Some(code.to_string()),
            name: name.to_string(),
            is_specialty,
            report_card_order: Some(order),
        },
    )
    .await?;
    Ok(subject.id)
}

// ── Aulas ──────────────────────────────────────────────────────────────────

struct Classrooms {
    preescolar: Uuid,
    primaria: Uuid,
    bachillerato: Uuid,
}

async fn create_classrooms(ctx: &AppContext) -> Result<Classrooms> {
    let preescolar = classrooms::create(
        ctx,
        &CreateClassroomRequest {
            code: "PRE-A1".to_string(),
            name: Some("Aula Preescolar A".to_string()),
            capacity: Some(25),
        },
    )
    .await?;
    let primaria = classrooms::create(
        ctx,
        &CreateClassroomRequest {
            code: "PRI-B2".to_string(),
            name: Some("Aula 4.º Grado B".to_string()),
            capacity: Some(30),
        },
    )
    .await?;
    let bachillerato = classrooms::create(
        ctx,
        &CreateClassroomRequest {
            code: "BAC-C3".to_string(),
            name: Some("Aula 3.er Año C".to_string()),
            capacity: Some(35),
        },
    )
    .await?;
    tracing::info!("seed: aulas creadas");
    Ok(Classrooms {
        preescolar: preescolar.id,
        primaria: primaria.id,
        bachillerato: bachillerato.id,
    })
}

// ── Cursos, materias y matrículas ──────────────────────────────────────────

/// Curso sembrado con sus materias de curso y matrículas.
struct CourseSeed {
    course_id: Uuid,
    course_subjects: Vec<Uuid>,
    enrollments: Vec<Uuid>,
}

async fn build_preescolar(
    ctx: &AppContext,
    demo: &Demo,
    staff: &Staff,
    subjects: &Subjects,
) -> Result<CourseSeed> {
    let level = level_id(ctx, "preschool", 3).await?;
    let course_id = create_course(ctx, demo.year_id, level, Some(staff.preescolar_teacher))
        .await?
        .id;
    let course_subjects = vec![
        add_course_subject(ctx, course_id, subjects.lengua, None, 1).await?,
        add_course_subject(ctx, course_id, subjects.matematica, None, 2).await?,
        add_course_subject(ctx, course_id, subjects.ciencias, None, 3).await?,
    ];
    let enrollments = create_students_and_enrollments(
        ctx,
        course_id,
        &[
            ("PRE-001", "Sofía", "Hernández", "Valeria", "Hernández"),
            ("PRE-002", "Diego", "López", "Andrés", "López"),
            ("PRE-003", "Camila", "Díaz", "Rosa", "Díaz"),
        ],
    )
    .await?;
    Ok(CourseSeed {
        course_id,
        course_subjects,
        enrollments,
    })
}

async fn build_primary(
    ctx: &AppContext,
    demo: &Demo,
    staff: &Staff,
    subjects: &Subjects,
) -> Result<CourseSeed> {
    let level = level_id(ctx, "primary", 4).await?;
    let course_id = create_course(ctx, demo.year_id, level, Some(staff.primary_teacher))
        .await?
        .id;
    let course_subjects = vec![
        add_course_subject(ctx, course_id, subjects.lengua, None, 1).await?,
        add_course_subject(ctx, course_id, subjects.matematica, None, 2).await?,
        add_course_subject(ctx, course_id, subjects.ciencias, None, 3).await?,
        add_course_subject(ctx, course_id, subjects.sociales, None, 4).await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.ingles,
            Some(staff.primary_specialist),
            5,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.educacion_fisica,
            Some(staff.primary_specialist),
            6,
        )
        .await?,
    ];
    let enrollments = create_students_and_enrollments(
        ctx,
        course_id,
        &[
            ("PRI-001", "Valentina", "Rojas", "Marta", "Rojas"),
            ("PRI-002", "Santiago", "Silva", "Jorge", "Silva"),
            ("PRI-003", "Isabella", "Morales", "Elena", "Morales"),
        ],
    )
    .await?;
    Ok(CourseSeed {
        course_id,
        course_subjects,
        enrollments,
    })
}

async fn build_bachillerato(
    ctx: &AppContext,
    demo: &Demo,
    staff: &Staff,
    subjects: &Subjects,
) -> Result<CourseSeed> {
    let level = level_id(ctx, "high_school", 3).await?;
    let course_id = create_course(ctx, demo.year_id, level, Some(staff.history_teacher))
        .await?
        .id;
    let course_subjects = vec![
        add_course_subject(
            ctx,
            course_id,
            subjects.matematica,
            Some(staff.math_teacher),
            1,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.lengua,
            Some(staff.language_teacher),
            2,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.ciencias,
            Some(staff.science_teacher),
            3,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.historia,
            Some(staff.history_teacher),
            4,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.ingles,
            Some(staff.primary_specialist),
            5,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.fisica,
            Some(staff.science_teacher),
            6,
        )
        .await?,
        add_course_subject(
            ctx,
            course_id,
            subjects.quimica,
            Some(staff.science_teacher),
            7,
        )
        .await?,
    ];
    let enrollments = create_students_and_enrollments(
        ctx,
        course_id,
        &[
            ("BAC-001", "Andrés", "Castillo", "Patricia", "Castillo"),
            ("BAC-002", "Daniela", "Flores", "Miguel", "Flores"),
            ("BAC-003", "Gabriel", "Peña", "Lucía", "Peña"),
        ],
    )
    .await?;

    // Segunda sección del grado: nace como `B` (la primera pasa de `U` a `A`) y
    // hereda automáticamente el pensum de la sección hermana.
    let sibling = create_course(ctx, demo.year_id, level, Some(staff.language_teacher)).await?;
    tracing::info!(
        section = %sibling.section,
        copied = sibling.copied_course_subjects,
        "seed: segunda sección de 3.er Año con pensum heredado"
    );

    Ok(CourseSeed {
        course_id,
        course_subjects,
        enrollments,
    })
}

async fn level_id(ctx: &AppContext, stage: &str, level_number: i16) -> Result<Uuid> {
    levels::list(ctx)
        .await?
        .into_iter()
        .find(|level| level.stage == stage && level.level_number == level_number && level.is_active)
        .map(|level| level.id)
        .ok_or_else(|| {
            Error::Message(format!(
                "seed: active academic level {stage}/{level_number} was not found"
            ))
        })
}

async fn create_course(
    ctx: &AppContext,
    year_id: Uuid,
    level_id: Uuid,
    homeroom_teacher_id: Option<Uuid>,
) -> Result<CourseResponse> {
    courses::create(
        ctx,
        &CreateCourseRequest {
            school_year_id: year_id,
            academic_level_id: level_id,
            homeroom_teacher_id,
            max_capacity: 30,
        },
    )
    .await
}

async fn add_course_subject(
    ctx: &AppContext,
    course_id: Uuid,
    subject_id: Uuid,
    teacher_employee_id: Option<Uuid>,
    order: i32,
) -> Result<Uuid> {
    let course_subject = course_subjects::create(
        ctx,
        course_id,
        &CreateCourseSubjectRequest {
            subject_id,
            weekly_hours: 4,
            report_card_order: Some(order),
            teacher_employee_id,
            teacher_role: None,
            propagate_to_siblings: false,
        },
    )
    .await?;
    Ok(course_subject.id)
}

async fn create_students_and_enrollments(
    ctx: &AppContext,
    course_id: Uuid,
    rows: &[(&str, &str, &str, &str, &str)],
) -> Result<Vec<Uuid>> {
    let mut enrollments = Vec::with_capacity(rows.len());
    for (code, first_names, last_names, guardian_first, guardian_last) in rows {
        let student = students::create(
            ctx,
            &CreateStudentRequest {
                person_id: None,
                person: Some(PersonInput {
                    first_names: (*first_names).to_string(),
                    last_names: (*last_names).to_string(),
                    document_type: None,
                    document_number: None,
                    birth_date: None,
                    gender: None,
                    address: None,
                    phone: None,
                    email: None,
                }),
                student_code: Some((*code).to_string()),
                admission_date: None,
            },
        )
        .await?;
        let guardian = guardians::create(
            ctx,
            &CreateGuardianRequest {
                person_id: None,
                person: Some(PersonInput {
                    first_names: (*guardian_first).to_string(),
                    last_names: (*guardian_last).to_string(),
                    document_type: None,
                    document_number: None,
                    birth_date: None,
                    gender: None,
                    address: None,
                    phone: None,
                    email: None,
                }),
                occupation: None,
            },
        )
        .await?;
        links::link(
            ctx,
            student.id,
            &LinkGuardianRequest {
                guardian_id: guardian.id,
                relationship: "mother".to_string(),
                is_primary: true,
                can_pick_up: true,
                receives_notifications: true,
            },
        )
        .await?;
        let enrollment = enrollments::create(
            ctx,
            &CreateEnrollmentRequest {
                student_id: student.id,
                course_id,
                school_year_id: None,
                enrollment_date: None,
            },
        )
        .await?;
        enrollments.push(enrollment.id);
    }
    Ok(enrollments)
}

// ── Evaluaciones y notas por régimen ───────────────────────────────────────

async fn seed_preescolar_grading(
    ctx: &AppContext,
    demo: &Demo,
    course: &CourseSeed,
    access: &GradingAccess,
) -> Result<()> {
    let progress = ["consolidated", "in_progress", "initiated"];
    for course_subject_id in &course.course_subjects {
        for (term_index, term_id) in demo.term_ids.iter().enumerate() {
            let evaluation = create_evaluation(
                ctx,
                *course_subject_id,
                *term_id,
                &format!("Experiencia de aprendizaje {}", term_index + 1),
                None,
                access,
            )
            .await?;
            for (student_index, enrollment_id) in course.enrollments.iter().enumerate() {
                grades::upsert(
                    ctx,
                    evaluation,
                    *enrollment_id,
                    &GradeRequest {
                        quantitative_grade: None,
                        qualitative_ebra: None,
                        descriptive_progress: Some(progress[student_index].to_string()),
                        observation: None,
                        reason: None,
                    },
                    access,
                )
                .await?;
            }
            let results: Vec<TermResultEntry> = course
                .enrollments
                .iter()
                .enumerate()
                .map(|(index, enrollment_id)| TermResultEntry {
                    enrollment_id: *enrollment_id,
                    descriptive_summary: format!(
                        "El estudiante {} sus competencias durante el lapso {}.",
                        ["consolidó", "avanzó en", "inició"][index],
                        term_index + 1
                    ),
                })
                .collect();
            term_results::calculate(
                ctx,
                *course_subject_id,
                *term_id,
                &CalculateTermResultsRequest { results },
                access,
            )
            .await?;
        }
    }
    tracing::info!("seed: cierre descriptivo de Preescolar");
    Ok(())
}

async fn seed_primary_grading(
    ctx: &AppContext,
    demo: &Demo,
    course: &CourseSeed,
    access: &GradingAccess,
) -> Result<()> {
    let letters = ["E", "B", "R"];
    for course_subject_id in &course.course_subjects {
        for (term_index, term_id) in demo.term_ids.iter().enumerate() {
            let evaluation = create_evaluation(
                ctx,
                *course_subject_id,
                *term_id,
                &format!("Indicador de logro {}", term_index + 1),
                None,
                access,
            )
            .await?;
            for (student_index, enrollment_id) in course.enrollments.iter().enumerate() {
                grades::upsert(
                    ctx,
                    evaluation,
                    *enrollment_id,
                    &GradeRequest {
                        quantitative_grade: None,
                        qualitative_ebra: Some(letters[student_index].to_string()),
                        descriptive_progress: None,
                        observation: None,
                        reason: None,
                    },
                    access,
                )
                .await?;
            }
            term_results::calculate(
                ctx,
                *course_subject_id,
                *term_id,
                &CalculateTermResultsRequest::default(),
                access,
            )
            .await?;
        }
    }
    tracing::info!("seed: cierre EBRA de Primaria");
    Ok(())
}

async fn seed_bachillerato_grading(
    ctx: &AppContext,
    demo: &Demo,
    course: &CourseSeed,
    access: &GradingAccess,
) -> Result<()> {
    // Dos estudiantes aprueban y uno queda en reparación (8.00 en las 5 materias).
    let scores = [14.0_f64, 15.0, 8.0];
    for course_subject_id in &course.course_subjects {
        for (term_index, term_id) in demo.term_ids.iter().enumerate() {
            let evaluation = create_evaluation(
                ctx,
                *course_subject_id,
                *term_id,
                &format!("Evaluación integral {}", term_index + 1),
                Some(100.0),
                access,
            )
            .await?;
            for (student_index, enrollment_id) in course.enrollments.iter().enumerate() {
                grades::upsert(
                    ctx,
                    evaluation,
                    *enrollment_id,
                    &GradeRequest {
                        quantitative_grade: Some(scores[student_index]),
                        qualitative_ebra: None,
                        descriptive_progress: None,
                        observation: None,
                        reason: None,
                    },
                    access,
                )
                .await?;
            }
            term_results::calculate(
                ctx,
                *course_subject_id,
                *term_id,
                &CalculateTermResultsRequest::default(),
                access,
            )
            .await?;
        }
    }
    tracing::info!("seed: cierre cuantitativo de Bachillerato");
    Ok(())
}

async fn create_evaluation(
    ctx: &AppContext,
    course_subject_id: Uuid,
    term_id: Uuid,
    title: &str,
    weight: Option<f64>,
    access: &GradingAccess,
) -> Result<Uuid> {
    let evaluation = evaluations::create(
        ctx,
        course_subject_id,
        &CreateEvaluationRequest {
            term_id,
            teacher_assignment_id: None,
            title: title.to_string(),
            description: None,
            weight_percentage: weight,
            due_on: None,
        },
        access,
    )
    .await?;
    evaluations::update(
        ctx,
        evaluation.id,
        &UpdateEvaluationRequest {
            status: Some("published".to_string()),
            ..UpdateEvaluationRequest::default()
        },
        access,
    )
    .await?;
    Ok(evaluation.id)
}

// ── Cierres anuales ────────────────────────────────────────────────────────

async fn close_annual_results(
    ctx: &AppContext,
    courses: &[&CourseSeed],
    access: &GradingAccess,
) -> Result<()> {
    let mut closed = 0_u64;
    for course in courses {
        for course_subject_id in &course.course_subjects {
            let summary = annual::calculate(ctx, *course_subject_id, access).await?;
            closed += summary.calculated;
        }
    }
    tracing::info!(closed, "seed: cierres anuales calculados");
    Ok(())
}

async fn apply_demo_remediation(
    ctx: &AppContext,
    bachillerato: &CourseSeed,
    access: &GradingAccess,
) -> Result<()> {
    let failing = *bachillerato
        .enrollments
        .last()
        .ok_or_else(|| Error::Message("seed: missing bachillerato enrollment".to_string()))?;
    let results = annual_subject_results::Entity::find()
        .filter(annual_subject_results::Column::EnrollmentId.eq(failing))
        .all(&ctx.db)
        .await?;
    let mut remediated = 0_u64;
    for result in results {
        if result.status != AnnualResultStatus::InRemediation {
            continue;
        }
        remediation::apply(
            ctx,
            result.id,
            &RemediationRequest {
                remediation_grade: 12.5,
                remediation_date: Some(
                    NaiveDate::from_ymd_opt(YEAR_START + 1, 7, 20).expect("fecha"),
                ),
                remediation_notes: Some("Reparación de demostración aprobada".to_string()),
            },
            access,
        )
        .await?;
        remediated += 1;
    }
    tracing::info!(remediated, "seed: reparación anual aplicada");
    Ok(())
}

async fn create_schedule_slots(
    ctx: &AppContext,
    demo: &Demo,
    preescolar: &CourseSeed,
    primary: &CourseSeed,
    bachillerato: &CourseSeed,
    classrooms: &Classrooms,
) -> Result<()> {
    let term_id = demo
        .term_ids
        .first()
        .copied()
        .ok_or_else(|| Error::Message("seed: missing term".to_string()))?;

    let bach_subjects = &bachillerato.course_subjects;
    let first_assignment = active_assignment(ctx, bach_subjects[0]).await?;
    create_slot(
        ctx,
        term_id,
        bachillerato.course_id,
        bach_subjects[0],
        first_assignment,
        classrooms.bachillerato,
        1,
        (7, 0),
        (8, 30),
    )
    .await?;
    let second_assignment = active_assignment(ctx, bach_subjects[1]).await?;
    create_slot(
        ctx,
        term_id,
        bachillerato.course_id,
        bach_subjects[1],
        second_assignment,
        classrooms.bachillerato,
        1,
        (8, 45),
        (10, 15),
    )
    .await?;

    let primary_assignment = active_assignment(ctx, primary.course_subjects[0]).await?;
    create_slot(
        ctx,
        term_id,
        primary.course_id,
        primary.course_subjects[0],
        primary_assignment,
        classrooms.primaria,
        2,
        (7, 0),
        (8, 0),
    )
    .await?;

    let preescolar_assignment = active_assignment(ctx, preescolar.course_subjects[0]).await?;
    create_slot(
        ctx,
        term_id,
        preescolar.course_id,
        preescolar.course_subjects[0],
        preescolar_assignment,
        classrooms.preescolar,
        3,
        (7, 30),
        (8, 30),
    )
    .await?;

    tracing::info!("seed: bloques horarios creados");
    Ok(())
}

async fn active_assignment(ctx: &AppContext, course_subject_id: Uuid) -> Result<Uuid> {
    teacher_assignments::Entity::find()
        .filter(teacher_assignments::Column::CourseSubjectId.eq(course_subject_id))
        .filter(teacher_assignments::Column::Status.eq(TeacherAssignmentStatus::Active))
        .filter(teacher_assignments::Column::DeletedAt.is_null())
        .one(&ctx.db)
        .await?
        .map(|assignment| assignment.id)
        .ok_or_else(|| {
            Error::Message(format!(
                "seed: course subject {course_subject_id} has no active teacher assignment"
            ))
        })
}

#[allow(clippy::too_many_arguments)]
async fn create_slot(
    ctx: &AppContext,
    term_id: Uuid,
    course_id: Uuid,
    course_subject_id: Uuid,
    teacher_assignment_id: Uuid,
    classroom_id: Uuid,
    day_of_week: i16,
    starts_at: (u32, u32),
    ends_at: (u32, u32),
) -> Result<()> {
    slots::create(
        ctx,
        &CreateScheduleSlotRequest {
            term_id: Some(term_id),
            course_id,
            course_subject_id,
            teacher_assignment_id,
            classroom_id: Some(classroom_id),
            day_of_week,
            starts_at: time(starts_at),
            ends_at: time(ends_at),
        },
    )
    .await?;
    Ok(())
}

fn time((hour, minute): (u32, u32)) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).expect("hora de calendario válida")
}

async fn verify_report_cards(
    ctx: &AppContext,
    primary: &CourseSeed,
    bachillerato: &CourseSeed,
    access: &GradingAccess,
) -> Result<()> {
    let primary_card = report_card::get(ctx, primary.enrollments[0], access).await?;
    let bach_card = report_card::get(ctx, bachillerato.enrollments[0], access).await?;
    tracing::info!(
        integral_letter = ?primary_card.integral_letter,
        "seed: boletín de Primaria disponible"
    );
    tracing::info!(
        general_average = ?bach_card.general_average,
        "seed: boletín de Bachillerato disponible"
    );
    Ok(())
}

fn log_credentials() {
    tracing::info!(
        password = DEMO_PASSWORD,
        "seed: cuentas de demostración (usuario / email)"
    );
    for (username, email) in [
        (DIRECTOR_USERNAME, DIRECTOR_EMAIL),
        ("coordinador", "coordinador@stellaria.edu.ve"),
        ("administrativo", "administrativo@stellaria.edu.ve"),
        ("docente.preescolar", "preescolar@stellaria.edu.ve"),
        ("docente.primaria", "primaria@stellaria.edu.ve"),
        ("docente.ingles", "ingles@stellaria.edu.ve"),
        ("docente.matematica", "matematica@stellaria.edu.ve"),
        ("docente.lengua", "lengua@stellaria.edu.ve"),
        ("docente.ciencias", "ciencias@stellaria.edu.ve"),
        ("docente.historia", "historia@stellaria.edu.ve"),
    ] {
        tracing::info!(username, email, "seed: credencial");
    }
}
