//! Casos de uso de matrículas: materias.
//!
//! El `code` no se escribe a mano en la UI: se deriva del nombre como mnemónico
//! limpio y se mantiene único con sufijos numéricos. Las etapas viven en
//! `applies_to_preschool` / `applies_to_primary`. Cada alta o cambio de alcance
//! propaga la materia al pensum de los cursos activos de los años abiertos que
//! correspondan a su etapa, con la auto-asignación del Docente de Aula
//! (regular) o del especialista del año (especialidad).

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder, entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{AcademicStage, SchoolYearStatus},
        annual_subject_results, course_subjects, courses as courses_model, evaluations,
        school_years, student_evaluation_grades,
        subjects::{ActiveModel, Column, Entity, Model, StageFlags, SubjectStage},
        teacher_assignments, term_subject_results,
    },
    services::directory::{trimmed_text, unique_violation_constraint},
    services::enrollments::{
        begin_txn, course_subjects as course_subjects_service, ensure_course_subject,
        insert_primary_assignment, lock_school_year,
        specialists::{
            ensure_year_specialist_assignment, year_course_subjects, year_courses_with_stage,
        },
        stage_uses_homeroom,
    },
    views::{
        common::Page,
        enrollments::{
            CreateSubjectRequest, ListSubjectsQuery, SubjectResponse, UpdateSubjectRequest,
        },
    },
};

/// Número máximo de sufijos probados al generar un código de materia.
const MAX_CODE_ATTEMPTS: u32 = 100;
/// Mnemónico de reserva cuando el nombre no aporta caracteres alfanuméricos.
const FALLBACK_MNEMONIC: &str = "SUB";

/// Crea una materia.
///
/// Si el payload no trae `code`, el servicio compone un mnemónico limpio con
/// las iniciales del nombre; si lo trae, se respeta (compatibilidad con la seed
/// y clientes legacy). La escala de calificación no se persiste: se deriva de
/// la etapa del nivel del curso.
///
/// # Errors
///
/// `400 validation_error` si no se elige etapa;
/// `409 subject_code_taken` / `409 subject_name_taken` si hay duplicados
/// activos.
pub async fn create(ctx: &AppContext, req: &CreateSubjectRequest) -> Result<SubjectResponse> {
    if !req.applies_to_preschool && !req.applies_to_primary {
        return Err(errors::validation_error(
            "select at least one stage (preschool or primary)",
        ));
    }
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let code = match req.code.as_deref().and_then(trimmed_text) {
        Some(code) => code,
        None => {
            let base = subject_mnemonic(&req.name);
            available_code(
                &ctx.db,
                if base.is_empty() {
                    FALLBACK_MNEMONIC
                } else {
                    &base
                },
            )
            .await?
        }
    };

    let txn = begin_txn(ctx).await?;
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        code: ActiveValue::Set(Some(code)),
        name: ActiveValue::Set(req.name.trim().to_string()),
        is_specialty: ActiveValue::Set(req.is_specialty),
        report_card_order: ActiveValue::Set(req.report_card_order),
        applies_to_preschool: ActiveValue::Set(req.applies_to_preschool),
        applies_to_primary: ActiveValue::Set(req.applies_to_primary),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        deleted_at: ActiveValue::Set(None),
    }
    .insert(&txn)
    .await
    .map_err(map_subject_unique)?;
    propagate(&txn, &model, None, now).await?;
    txn.commit().await?;
    Ok(SubjectResponse::from(&model))
}

/// Lista materias activas paginadas (`page`/`page_size`).
///
/// Con `stage`, el filtro se resuelve en SQL sobre `applies_to_preschool` /
/// `applies_to_primary`. Solo se aceptan `preschool` y `primary`.
///
/// # Errors
///
/// `400 validation_error` si la etapa no es oficial o si `level_number` llega
/// sin `stage`.
pub async fn list(ctx: &AppContext, query: &ListSubjectsQuery) -> Result<Page<SubjectResponse>> {
    let stage = query
        .stage
        .as_deref()
        .map(parse_subject_stage)
        .transpose()
        .map_err(errors::validation_error)?;
    let page = Model::paginate_active(
        &ctx.db,
        &query.pagination,
        query.is_specialty,
        stage,
        query.q.as_deref(),
    )
    .await?;
    Ok(Page::from_query(page))
}

/// Interpreta el `stage` recibido por la API.
fn parse_subject_stage(raw: &str) -> Result<SubjectStage, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "preschool" => Ok(SubjectStage::Preschool),
        "primary" => Ok(SubjectStage::Primary),
        other => Err(format!("invalid stage '{other}'")),
    }
}

/// Devuelve una materia activa por id.
///
/// # Errors
///
/// `404` si no existe o está borrada.
pub async fn get(ctx: &AppContext, id: Uuid) -> Result<SubjectResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    Ok(SubjectResponse::from(&model))
}

/// Edita una materia activa. `code: Some("")` limpia el código.
///
/// Las etapas se actualizan en sus columnas y, si el alcance se expande, la
/// materia se enlaza a los cursos que pasan a matchear. Si `is_specialty`
/// cambia, se inactivan las asignaciones del régimen anterior dentro de la
/// misma transacción.
///
/// # Errors
///
/// `404` si no existe; `400 validation_error` si no queda ninguna etapa;
/// `409 subject_code_taken` / `409 subject_name_taken`.
pub async fn update(
    ctx: &AppContext,
    id: Uuid,
    req: &UpdateSubjectRequest,
) -> Result<SubjectResponse> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let previous_flags = model.stage_flags();
    let previous_specialty = model.is_specialty;
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();

    let txn = begin_txn(ctx).await?;
    let mut active: ActiveModel = model.into();
    if let Some(code) = req.code.as_deref() {
        active.code = ActiveValue::Set(trimmed_text(code));
    }
    if let Some(name) = req.name.as_deref() {
        active.name = ActiveValue::Set(name.trim().to_string());
    }
    if let Some(is_specialty) = req.is_specialty {
        active.is_specialty = ActiveValue::Set(is_specialty);
    }
    if let Some(report_card_order) = req.report_card_order {
        active.report_card_order = ActiveValue::Set(Some(report_card_order));
    }
    if req.applies_to_preschool.is_some() || req.applies_to_primary.is_some() {
        let preschool = req.applies_to_preschool.unwrap_or(previous_flags.preschool);
        let primary = req.applies_to_primary.unwrap_or(previous_flags.primary);
        if !preschool && !primary {
            return Err(errors::validation_error(
                "select at least one stage (preschool or primary)",
            ));
        }
        active.applies_to_preschool = ActiveValue::Set(preschool);
        active.applies_to_primary = ActiveValue::Set(primary);
    }
    let updated = active.update(&txn).await.map_err(map_subject_unique)?;

    if previous_specialty != updated.is_specialty {
        handle_specialty_flip(&txn, &updated, previous_specialty, now).await?;
    }
    propagate(&txn, &updated, Some(previous_flags), now).await?;
    txn.commit().await?;
    Ok(SubjectResponse::from(&updated))
}

/// Aplica soft-delete a una materia activa saneando su pensum en años abiertos.
///
/// Los `course_subjects` de años `closed` son historia inmutable y no se
/// tocan: sus nombres quedaron congelados en `subject_name_snapshot`. En años
/// abiertos, una materia con evaluaciones, notas o resultados no se puede
/// borrar (`409 subject_in_use_in_open_year`); sin uso académico, se retiran
/// en la misma transacción sus `course_subjects` vacíos, asignaciones y
/// horarios.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrada; `409 subject_in_use_in_open_year`
/// si hay uso académico en un año abierto; error de BD si falla la transacción.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let txn = begin_txn(ctx).await?;
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let today = chrono::Local::now().date_naive();

    let mut to_remove: Vec<course_subjects::Model> = Vec::new();
    for year in open_years(&txn).await? {
        lock_school_year(&txn, year.id).await?;
        for pair in year_course_subjects(&txn, year.id).await? {
            if pair.course_subject.subject_id != id {
                continue;
            }
            if has_academic_usage(&txn, pair.course_subject.id).await? {
                return Err(errors::business_conflict(
                    "subject_in_use_in_open_year",
                    "Subject has evaluations, grades or results in an open school year",
                ));
            }
            to_remove.push(pair.course_subject);
        }
    }

    for course_subject in to_remove {
        course_subjects_service::soft_delete(&txn, course_subject, today, now).await?;
    }

    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(now));
    active.update(&txn).await?;
    txn.commit().await?;
    Ok(())
}

/// Comprueba si una materia de curso tiene uso académico (evaluaciones vivas,
/// notas, resultados de lapso o definitivas anuales).
async fn has_academic_usage(db: &impl ConnectionTrait, course_subject_id: Uuid) -> Result<bool> {
    let live_evaluations = evaluations::Entity::find()
        .filter(evaluations::Column::CourseSubjectId.eq(course_subject_id))
        .filter(evaluations::Column::DeletedAt.is_null())
        .count(db)
        .await?;
    if live_evaluations > 0 {
        return Ok(true);
    }
    let grades = student_evaluation_grades::Entity::find()
        .filter(student_evaluation_grades::Column::CourseSubjectId.eq(course_subject_id))
        .count(db)
        .await?;
    if grades > 0 {
        return Ok(true);
    }
    let term_results = term_subject_results::Entity::find()
        .filter(term_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .count(db)
        .await?;
    if term_results > 0 {
        return Ok(true);
    }
    let annual_results = annual_subject_results::Entity::find()
        .filter(annual_subject_results::Column::CourseSubjectId.eq(course_subject_id))
        .count(db)
        .await?;
    Ok(annual_results > 0)
}

/// Enlaza la materia al pensum de los cursos de los años abiertos cuyo nivel
/// matchee sus etapas.
///
/// Con `previous_flags`, solo se enlazan los cursos que **no** matcheaban el
/// alcance anterior (expansión de etapa); así una edición no re-agrega materias
/// que el usuario quitó a mano de un curso.
///
/// # Errors
///
/// Cuando falla alguna consulta o inserción.
async fn propagate(
    txn: &sea_orm::DatabaseTransaction,
    subject: &Model,
    previous_flags: Option<StageFlags>,
    now: DateTimeWithTimeZone,
) -> Result<usize> {
    let flags = subject.stage_flags();
    let today = chrono::Local::now().date_naive();
    let mut linked = 0;
    for year in open_years(txn).await? {
        lock_school_year(txn, year.id).await?;
        for (course, stage) in year_courses_with_stage(txn, year.id).await? {
            let matches_now = flags.applies_to(stage);
            let matched_before = previous_flags.is_some_and(|previous| previous.applies_to(stage));
            if !matches_now || matched_before {
                continue;
            }
            let course_subject =
                ensure_course_subject(txn, course.id, subject.id, subject.report_card_order, now)
                    .await?;
            auto_assign(
                txn,
                &course,
                stage,
                subject,
                course_subject.id,
                year.id,
                today,
                now,
            )
            .await?;
            linked += 1;
        }
    }
    Ok(linked)
}

/// Auto-asigna la materia recién enlazada: Docente de Aula si es regular,
/// especialista vigente del año si es especialidad.
#[allow(clippy::too_many_arguments)]
async fn auto_assign(
    txn: &sea_orm::DatabaseTransaction,
    course: &courses_model::Model,
    stage: AcademicStage,
    subject: &Model,
    course_subject_id: Uuid,
    school_year_id: Uuid,
    today: NaiveDate,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    if subject.is_specialty {
        return ensure_year_specialist_assignment(
            txn,
            course_subject_id,
            subject,
            school_year_id,
            today,
            now,
        )
        .await;
    }
    if stage_uses_homeroom(stage)
        && let Some(homeroom_teacher_id) = course.homeroom_teacher_id
        && !teacher_assignments::Model::has_active_primary(txn, course_subject_id).await?
    {
        insert_primary_assignment(txn, course_subject_id, homeroom_teacher_id, today, now).await?;
    }
    Ok(())
}

/// Ajusta las asignaciones vigentes cuando una materia cambia de régimen.
///
/// Regular → especialidad: se retiran las asignaciones del Docente de Aula
/// (la materia pasa a esperar especialista). Especialidad → regular: se retiran
/// las del especialista y el Docente de Aula vuelve a cubrirla.
async fn handle_specialty_flip(
    txn: &sea_orm::DatabaseTransaction,
    subject: &Model,
    was_specialty: bool,
    now: DateTimeWithTimeZone,
) -> Result<()> {
    let today = chrono::Local::now().date_naive();
    for year in open_years(txn).await? {
        lock_school_year(txn, year.id).await?;
        for row in year_course_subjects(txn, year.id).await? {
            if row.subject.id != subject.id {
                continue;
            }
            teacher_assignments::Model::inactivate_active_for_course_subject(
                txn,
                row.course_subject.id,
                today,
                now,
            )
            .await?;
            if was_specialty
                && stage_uses_homeroom(row.stage)
                && let Some(homeroom_teacher_id) = row.course.homeroom_teacher_id
            {
                insert_primary_assignment(
                    txn,
                    row.course_subject.id,
                    homeroom_teacher_id,
                    today,
                    now,
                )
                .await?;
            }
        }
    }
    Ok(())
}

/// Años escolares no cerrados, en orden ascendente de id (orden de lock).
async fn open_years(db: &impl ConnectionTrait) -> Result<Vec<school_years::Model>> {
    Ok(school_years::Entity::find()
        .filter(school_years::Column::Status.ne(SchoolYearStatus::Closed))
        .order_by_asc(school_years::Column::Id)
        .all(db)
        .await?)
}

/// Busca el primer código libre partiendo del mnemónico base.
///
/// La comprobación previa evita abortar la transacción del alta si el código
/// ya existe; una carrera residual se resuelve con el índice único
/// (`409 subject_code_taken`).
async fn available_code(db: &impl ConnectionTrait, base: &str) -> Result<String> {
    for attempt in 1..=MAX_CODE_ATTEMPTS {
        let candidate = if attempt == 1 {
            base.to_string()
        } else {
            format!("{base}{attempt}")
        };
        let exists = Entity::find()
            .filter(Column::Code.eq(&candidate))
            .filter(Column::DeletedAt.is_null())
            .one(db)
            .await?
            .is_some();
        if !exists {
            return Ok(candidate);
        }
    }
    Err(errors::business_conflict(
        "subject_code_taken",
        "Could not generate a unique subject code",
    ))
}

/// Deriva un mnemónico legible del nombre: tres letras de una palabra única o
/// la inicial de hasta tres palabras.
fn subject_mnemonic(name: &str) -> String {
    let normalized = normalize_ascii(name);
    let words: Vec<&str> = normalized
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mnemonic: String = match words.as_slice() {
        [] => String::new(),
        [word] => word.chars().take(3).collect(),
        words => words
            .iter()
            .filter_map(|word| word.chars().next())
            .take(3)
            .collect(),
    };
    mnemonic.to_ascii_uppercase()
}

/// Quita los diacríticos frecuentes del español para construir mnemónicos.
fn normalize_ascii(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Traduce las violaciones de los índices únicos de `subjects`.
fn map_subject_unique(err: sea_orm::DbErr) -> Error {
    match unique_violation_constraint(&err) {
        Some("ux_subjects_code_active") => errors::business_conflict(
            "subject_code_taken",
            "A subject with this code already exists",
        ),
        Some("ux_subjects_name_active") => errors::business_conflict(
            "subject_name_taken",
            "A subject with this name already exists",
        ),
        _ => err.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::subject_mnemonic;

    #[test]
    fn mnemonic_uses_initials_of_multiple_words() {
        assert_eq!(subject_mnemonic("Ciencias Naturales"), "CN");
        assert_eq!(subject_mnemonic("Educación Física"), "EF");
        assert_eq!(subject_mnemonic("Lengua y Literatura"), "LYL");
    }

    #[test]
    fn mnemonic_uses_three_letters_for_a_single_word() {
        assert_eq!(subject_mnemonic("Matemática"), "MAT");
        assert_eq!(subject_mnemonic("Inglés"), "ING");
        assert_eq!(subject_mnemonic("  "), "");
    }
}
