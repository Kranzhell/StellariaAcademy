//! Tarea `seed`: escenario de demostración E2E de un colegio venezolano.
//!
//! Puebla una base **limpia** usando los servicios de dominio (nunca HTTP), de
//! modo que la propia seed respete las invariantes pedagógicas y genere trazas
//! reales de auditoría. **Etapa 6:** el escenario cubre solo Preescolar y
//! Primaria (Bachillerato está apagado): año activo con tres lapsos abiertos,
//! personal con credenciales de acceso, aulas, bloques horarios, estudiantes
//! con representantes, matrículas, evaluaciones, notas, cierres de lapso,
//! cierres anuales y una segunda sección de Primaria con pensum heredado.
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
use chrono::NaiveTime;
use loco_rs::prelude::*;
use sea_orm::{ActiveModelTrait, ActiveValue, ColumnTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::{
    models::{
        _entities::sea_orm_active_enums::{AcademicStage, TeacherAssignmentStatus},
        academic_levels, course_subjects as course_subjects_model, teacher_assignments,
        users::{self, RegisterParams},
    },
    services::{
        academic_calendar::{levels, terms, years},
        audit::AuditActor,
        directory::{employees, guardians, links, students},
        enrollments::{courses, enrollments, specialists, subjects},
        grading::{access::GradingAccess, annual, evaluations, grades, report_card, term_results},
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
            CourseResponse, CreateCourseRequest, CreateEnrollmentRequest,
            CreateSpecialistAssignmentRequest, CreateSubjectRequest,
        },
        grading::{
            CalculateTermResultsRequest, CreateEvaluationRequest, GradeRequest, TermResultEntry,
            UpdateEvaluationRequest,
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
            detail: "Puebla una base limpia con el colegio de demostración (Preescolar y Primaria)"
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
    deactivate_high_school_levels(ctx).await?;
    let staff = create_staff(ctx).await?;
    let specialties = create_subjects(ctx).await?;

    let classrooms = create_classrooms(ctx).await?;
    let preescolar = build_preescolar(ctx, &demo, &staff).await?;
    let primary = build_primary(ctx, &demo, &staff).await?;
    assign_specialists(ctx, &demo, &staff, &specialties).await?;

    seed_preescolar_grading(ctx, &demo, &preescolar, &access).await?;
    seed_primary_grading(ctx, &demo, &primary, &access).await?;
    close_annual_results(ctx, &[&preescolar, &primary], &access).await?;
    create_schedule_slots(ctx, &demo, &preescolar, &primary, &classrooms).await?;
    verify_report_cards(ctx, &primary, &access).await?;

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

/// Apaga los niveles de Bachillerato en la base (Etapa 6).
///
/// `m0002` los sembró activos y las migraciones no se tocan; la seed escribe
/// `is_active = false` para que el catálogo quede coherente con el candado de
/// la API (los servicios además normalizan la etapa a inactiva).
async fn deactivate_high_school_levels(ctx: &AppContext) -> Result<()> {
    let levels = academic_levels::Entity::find()
        .filter(academic_levels::Column::Stage.eq(AcademicStage::HighSchool))
        .all(&ctx.db)
        .await?;
    let mut deactivated = 0_u64;
    for level in levels {
        if !level.is_active {
            continue;
        }
        let mut active: academic_levels::ActiveModel = level.into();
        active.is_active = ActiveValue::Set(false);
        active.update(&ctx.db).await?;
        deactivated += 1;
    }
    tracing::info!(
        deactivated,
        "seed: niveles de Bachillerato deshabilitados (Etapa 6)"
    );
    Ok(())
}

// ── Personal ───────────────────────────────────────────────────────────────

/// Empleados con acceso al sistema, indexados por clave legible.
struct Staff {
    preescolar_teacher: Uuid,
    primary_teacher: Uuid,
    primary_teacher_b: Uuid,
    primary_specialist: Uuid,
    ef_specialist: Uuid,
    primary_assistant: Uuid,
    primary_substitute: Uuid,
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
    let (primary_teacher_b, _) = create_staff_account(
        ctx,
        "DOC-004",
        "teacher",
        "Daniela",
        "Suárez",
        "docente.primaria2",
        "primaria2@stellaria.edu.ve",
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
    let (ef_specialist, _) = create_staff_account(
        ctx,
        "DOC-005",
        "teacher",
        "Carlos",
        "Mendoza",
        "docente.deportes",
        "deportes@stellaria.edu.ve",
    )
    .await?;
    let (primary_assistant, _) = create_staff_account(
        ctx,
        "DOC-006",
        "teacher",
        "María",
        "Gómez",
        "docente.auxiliar",
        "auxiliar@stellaria.edu.ve",
    )
    .await?;
    let (primary_substitute, _) = create_staff_account(
        ctx,
        "DOC-007",
        "teacher",
        "Pedro",
        "Rivas",
        "docente.suplente",
        "suplente@stellaria.edu.ve",
    )
    .await?;

    tracing::info!("seed: personal docente y administrativo creado");
    Ok(Staff {
        preescolar_teacher,
        primary_teacher,
        primary_teacher_b,
        primary_specialist,
        ef_specialist,
        primary_assistant,
        primary_substitute,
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

/// Materias de especialidad que la seed necesita para asignar especialistas.
struct Specialties {
    ingles: Uuid,
    educacion_fisica: Uuid,
}

/// El `code` de cada materia es un mnemónico limpio; las etapas viven en
/// `applies_to_preschool` / `applies_to_primary`. Etapa 6: Bachillerato
/// apagado, así que no se siembran materias `BAC*`. Las especialidades quedan
/// acotadas a Primaria para que el curso de Preescolar nazca con su pensum demo
/// (Lengua, Matemática y Ciencias) y el de Primaria con las seis materias.
async fn create_subjects(ctx: &AppContext) -> Result<Specialties> {
    create_subject(ctx, "LEN", "Lengua y Literatura", false, 1, true, true).await?;
    create_subject(ctx, "MAT", "Matemática", false, 2, true, true).await?;
    create_subject(ctx, "CNA", "Ciencias Naturales", false, 3, true, true).await?;
    create_subject(ctx, "CSO", "Ciencias Sociales", false, 4, false, true).await?;
    let ingles = create_subject(ctx, "ING", "Inglés", true, 5, false, true).await?;
    let educacion_fisica =
        create_subject(ctx, "EFI", "Educación Física", true, 6, false, true).await?;
    tracing::info!("seed: materias del pensum creadas");
    Ok(Specialties {
        ingles,
        educacion_fisica,
    })
}

#[allow(clippy::too_many_arguments)]
async fn create_subject(
    ctx: &AppContext,
    code: &str,
    name: &str,
    is_specialty: bool,
    order: i32,
    applies_to_preschool: bool,
    applies_to_primary: bool,
) -> Result<Uuid> {
    let subject = subjects::create(
        ctx,
        &CreateSubjectRequest {
            code: Some(code.to_string()),
            name: name.to_string(),
            is_specialty,
            report_card_order: Some(order),
            applies_to_preschool,
            applies_to_primary,
        },
    )
    .await?;
    Ok(subject.id)
}

// ── Aulas ──────────────────────────────────────────────────────────────────

struct Classrooms {
    preescolar: Uuid,
    primaria: Uuid,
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
    tracing::info!("seed: aulas creadas");
    Ok(Classrooms {
        preescolar: preescolar.id,
        primaria: primaria.id,
    })
}

// ── Cursos, materias y matrículas ──────────────────────────────────────────

/// Curso sembrado con sus materias de curso y matrículas.
struct CourseSeed {
    course_id: Uuid,
    course_subjects: Vec<Uuid>,
    enrollments: Vec<Uuid>,
}

async fn build_preescolar(ctx: &AppContext, demo: &Demo, staff: &Staff) -> Result<CourseSeed> {
    let level = level_id(ctx, "preschool", 3).await?;
    let course_id = create_course(
        ctx,
        demo.year_id,
        level,
        Some(staff.preescolar_teacher),
        None,
        None,
    )
    .await?
    .id;
    // El curso nace con el pensum de su etapa (Lengua, Matemática y Ciencias).
    let course_subjects = course_subject_ids(ctx, course_id).await?;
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
    tracing::info!(
        subjects = course_subjects.len(),
        "seed: pensum de Preescolar auto-poblado"
    );
    Ok(CourseSeed {
        course_id,
        course_subjects,
        enrollments,
    })
}

async fn build_primary(ctx: &AppContext, demo: &Demo, staff: &Staff) -> Result<CourseSeed> {
    let level = level_id(ctx, "primary", 4).await?;
    let course_id = create_course(
        ctx,
        demo.year_id,
        level,
        Some(staff.primary_teacher),
        Some(staff.primary_assistant),
        Some(staff.primary_substitute),
    )
    .await?
    .id;
    // El curso nace con las seis materias de Primaria.
    let course_subjects = course_subject_ids(ctx, course_id).await?;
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

    // Segunda sección del grado: nace como `B` (la primera pasa de `U` a `A`) con
    // su propio Docente Guía y hereda automáticamente el pensum de la hermana.
    let sibling = create_course(
        ctx,
        demo.year_id,
        level,
        Some(staff.primary_teacher_b),
        None,
        None,
    )
    .await?;
    tracing::info!(
        section = %sibling.section,
        copied = sibling.copied_course_subjects,
        "seed: segunda sección de 4.º Grado con pensum heredado"
    );

    Ok(CourseSeed {
        course_id,
        course_subjects,
        enrollments,
    })
}

/// Asigna los especialistas del año (Inglés y Educación Física) con el modelo
/// SAGAC: un docente por materia, replicado en todas las secciones del año.
async fn assign_specialists(
    ctx: &AppContext,
    demo: &Demo,
    staff: &Staff,
    specialties: &Specialties,
) -> Result<()> {
    let rows = [
        (specialties.ingles, staff.primary_specialist),
        (specialties.educacion_fisica, staff.ef_specialist),
    ];
    for (subject_id, employee_id) in rows {
        let assignment = specialists::create_specialist_assignment(
            ctx,
            &CreateSpecialistAssignmentRequest {
                school_year_id: demo.year_id,
                subject_id,
                employee_id,
            },
            &AuditActor::system(),
        )
        .await?;
        tracing::info!(
            subject = %assignment.subject.name,
            courses = assignment.course_subjects,
            "seed: especialista del año asignado"
        );
    }
    Ok(())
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
    assistant_teacher_id: Option<Uuid>,
    substitute_teacher_id: Option<Uuid>,
) -> Result<CourseResponse> {
    courses::create(
        ctx,
        &CreateCourseRequest {
            school_year_id: year_id,
            academic_level_id: level_id,
            homeroom_teacher_id,
            assistant_teacher_id,
            substitute_teacher_id,
            max_capacity: 30,
        },
    )
    .await
}

/// Ids de las materias activas del curso, en el orden del boletín.
async fn course_subject_ids(ctx: &AppContext, course_id: Uuid) -> Result<Vec<Uuid>> {
    let mut rows = course_subjects_model::Model::list_active_for_course(&ctx.db, course_id).await?;
    rows.sort_by_key(|(course_subject, _subject)| {
        (
            course_subject.report_card_order.unwrap_or(i32::MAX),
            course_subject.id,
        )
    });
    Ok(rows
        .into_iter()
        .map(|(course_subject, _subject)| course_subject.id)
        .collect())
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

async fn create_schedule_slots(
    ctx: &AppContext,
    demo: &Demo,
    preescolar: &CourseSeed,
    primary: &CourseSeed,
    classrooms: &Classrooms,
) -> Result<()> {
    let term_id = demo
        .term_ids
        .first()
        .copied()
        .ok_or_else(|| Error::Message("seed: missing term".to_string()))?;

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
    access: &GradingAccess,
) -> Result<()> {
    let primary_card = report_card::get(ctx, primary.enrollments[0], access).await?;
    tracing::info!(
        integral_letter = ?primary_card.integral_letter,
        "seed: boletín de Primaria disponible"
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
    ] {
        tracing::info!(username, email, "seed: credencial");
    }
}
