//! Casos de uso de matrículas: materias.
//!
//! El `code` no se escribe a mano en la UI: se deriva del nombre y de las
//! etapas elegidas (`MNE.PRE`, `MNE.PRI`) y se mantiene único con sufijos
//! numéricos. Cada alta o cambio de alcance propaga la materia al pensum de los
//! cursos activos de los años abiertos que correspondan a su etapa, con la
//! auto-asignación del Docente de Aula (regular) o del especialista del año
//! (especialidad).

use chrono::NaiveDate;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    entity::prelude::DateTimeWithTimeZone,
};
use uuid::Uuid;

use crate::{
    errors,
    models::{
        _entities::sea_orm_active_enums::{AcademicStage, SchoolYearStatus},
        courses as courses_model, school_years,
        subjects::{ActiveModel, Column, Entity, Model},
        teacher_assignments,
    },
    services::directory::{trimmed_text, unique_violation_constraint},
    services::enrollments::{
        begin_txn, ensure_course_subject, insert_primary_assignment, lock_school_year,
        specialists::{
            ensure_year_specialist_assignment, year_course_subjects, year_courses_with_stage,
        },
        stage_uses_homeroom,
        subject_scope::SubjectScope,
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
/// Si el payload no trae `code`, el servicio lo compone con las iniciales del
/// nombre y las etapas (`Preescolar`/`Primaria`); si lo trae, se respeta
/// (compatibilidad con la API anterior y la seed). La escala de calificación no
/// se persiste: se deriva de la etapa del nivel del curso.
///
/// # Errors
///
/// `400 validation_error` si no se elige etapa (sin `code`);
/// `409 subject_code_taken` / `409 subject_name_taken` si hay duplicados
/// activos.
pub async fn create(ctx: &AppContext, req: &CreateSubjectRequest) -> Result<SubjectResponse> {
    let now: DateTimeWithTimeZone = chrono::Utc::now().into();
    let explicit_code = req.code.as_deref().and_then(trimmed_text);
    let base_code = match &explicit_code {
        Some(code) => code.clone(),
        None => compose_subject_code(
            &req.name,
            req.preschool.unwrap_or(false),
            req.primary.unwrap_or(true),
        ),
    };
    let code = match &explicit_code {
        Some(code) => code.clone(),
        None => available_code(&ctx.db, &base_code).await?,
    };

    let txn = begin_txn(ctx).await?;
    let model = ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        code: ActiveValue::Set(Some(code)),
        name: ActiveValue::Set(req.name.trim().to_string()),
        is_specialty: ActiveValue::Set(req.is_specialty),
        report_card_order: ActiveValue::Set(req.report_card_order),
        applies_to_preschool: ActiveValue::Set(req.preschool.unwrap_or(false)),
        applies_to_primary: ActiveValue::Set(req.primary.unwrap_or(true)),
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
/// Con `stage` (y opcionalmente `level_number`) filtra por el alcance que
/// codifica `subjects.code`. El filtro se resuelve en Rust sobre el catálogo
/// activo —es pequeño y el alcance no es una columna— y luego se repagina el
/// vector para conservar el contrato de `Page`.
///
/// # Errors
///
/// `400 validation_error` si la etapa no es oficial o si `level_number` llega
/// sin `stage`.
pub async fn list(ctx: &AppContext, query: &ListSubjectsQuery) -> Result<Page<SubjectResponse>> {
    if query.stage.is_none() && query.level_number.is_none() {
        let page = Model::paginate_active(&ctx.db, &query.pagination, query.is_specialty).await?;
        return Ok(Page::from_query(page));
    }

    let stage = query
        .stage
        .as_deref()
        .map(parse_stage)
        .transpose()
        .map_err(errors::validation_error)?;
    if stage.is_none() && query.level_number.is_some() {
        return Err(errors::validation_error(
            "stage is required when level_number is provided",
        ));
    }

    let subjects: Vec<SubjectResponse> = Model::list_active(&ctx.db, query.is_specialty)
        .await?
        .into_iter()
        .filter(|subject| {
            let scope = SubjectScope::parse(subject.code.as_deref()).unwrap_or_default();
            match (stage, query.level_number) {
                (Some(stage), Some(level_number)) => scope.matches_level(stage, level_number),
                (Some(stage), None) => scope.matches_stage(stage),
                (None, _) => true,
            }
        })
        .map(SubjectResponse::from)
        .collect();

    Ok(paginate_items(subjects, &query.pagination))
}

/// Interpreta el `stage` recibido por la API.
fn parse_stage(raw: &str) -> Result<AcademicStage, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "preschool" => Ok(AcademicStage::Preschool),
        "primary" => Ok(AcademicStage::Primary),
        "high_school" => Ok(AcademicStage::HighSchool),
        other => Err(format!("invalid stage '{other}'")),
    }
}

/// Pagina en memoria un vector ya filtrado, conservando la metadata de Loco.
fn paginate_items<T>(items: Vec<T>, query: &loco_rs::model::query::PaginationQuery) -> Page<T> {
    let page = query.page.max(1);
    let page_size = query.page_size.max(1);
    let total_items = items.len() as u64;
    let total_pages = total_items.div_ceil(page_size);
    let start = (page - 1).saturating_mul(page_size).min(total_items) as usize;
    let items = items
        .into_iter()
        .skip(start)
        .take(page_size as usize)
        .collect();
    Page {
        items,
        page,
        page_size,
        total_pages,
        total_items,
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
/// Las etapas (`preschool`/`primary`) recomponen el código desde el mnemónico
/// actual. Si el alcance se expande, la materia se enlaza a los cursos que
/// pasan a matchear; si `is_specialty` cambia, se inactivan las asignaciones
/// del régimen anterior dentro de la misma transacción.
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
    let previous_scope = SubjectScope::parse(model.code.as_deref()).unwrap_or_default();
    let previous_specialty = model.is_specialty;
    let current_code = model.code.clone();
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
    if req.preschool.is_some() || req.primary.is_some() {
        let preschool = req
            .preschool
            .unwrap_or(previous_scope.matches_stage(AcademicStage::Preschool));
        let primary = req
            .primary
            .unwrap_or(previous_scope.matches_stage(AcademicStage::Primary));
        if !preschool && !primary {
            return Err(errors::validation_error(
                "select at least one stage (preschool or primary)",
            ));
        }
        let mnemonic = current_code
            .as_deref()
            .and_then(|code| code.split('.').next())
            .map(str::trim)
            .filter(|mnemonic| !mnemonic.is_empty())
            .unwrap_or(FALLBACK_MNEMONIC);
        active.code = ActiveValue::Set(Some(compose_subject_code_from_mnemonic(
            mnemonic, preschool, primary,
        )));
    }
    let updated = active.update(&txn).await.map_err(map_subject_unique)?;

    if previous_specialty != updated.is_specialty {
        handle_specialty_flip(&txn, &updated, previous_specialty, now).await?;
    }
    propagate(&txn, &updated, Some(&previous_scope), now).await?;
    txn.commit().await?;
    Ok(SubjectResponse::from(&updated))
}

/// Aplica soft-delete a una materia activa.
///
/// # Errors
///
/// `404` si no existe o ya estaba borrada.
pub async fn delete(ctx: &AppContext, id: Uuid) -> Result<()> {
    let model = Model::find_active_by_id(&ctx.db, id).await?;
    let mut active: ActiveModel = model.into();
    active.deleted_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
    active.update(&ctx.db).await?;
    Ok(())
}

/// Enlaza la materia al pensum de los cursos de los años abiertos cuyo nivel
/// matchee el alcance.
///
/// Con `previous_scope`, solo se enlazan los cursos que **no** matcheaban el
/// alcance anterior (expansión de etapa); así una edición no re-agrega materias
/// que el usuario quitó a mano de un curso.
///
/// # Errors
///
/// Cuando falla alguna consulta o inserción.
async fn propagate(
    txn: &sea_orm::DatabaseTransaction,
    subject: &Model,
    previous_scope: Option<&SubjectScope>,
    now: DateTimeWithTimeZone,
) -> Result<usize> {
    let scope = SubjectScope::parse(subject.code.as_deref()).unwrap_or_default();
    let today = chrono::Local::now().date_naive();
    let mut linked = 0;
    for year in open_years(txn).await? {
        lock_school_year(txn, year.id).await?;
        for (course, stage) in year_courses_with_stage(txn, year.id).await? {
            let matches_now = scope.matches_stage(stage);
            let matched_before =
                previous_scope.is_some_and(|previous| previous.matches_stage(stage));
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

/// Compone el código interno de la materia desde su nombre y etapas.
fn compose_subject_code(name: &str, preschool: bool, primary: bool) -> String {
    compose_subject_code_from_mnemonic(&subject_mnemonic(name), preschool, primary)
}

/// Compone el código a partir de un mnemónico ya resuelto.
fn compose_subject_code_from_mnemonic(mnemonic: &str, preschool: bool, primary: bool) -> String {
    let mnemonic = mnemonic.trim().to_ascii_uppercase();
    let mut parts = vec![if mnemonic.is_empty() {
        FALLBACK_MNEMONIC.to_string()
    } else {
        mnemonic
    }];
    if preschool {
        parts.push("PRE".to_string());
    }
    if primary {
        parts.push("PRI".to_string());
    }
    parts.join(".")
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
    use super::{compose_subject_code, subject_mnemonic};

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

    #[test]
    fn code_includes_the_selected_stages() {
        assert_eq!(compose_subject_code("Ciencias", false, true), "CIE.PRI");
        assert_eq!(compose_subject_code("Lengua", true, true), "LEN.PRE.PRI");
        assert_eq!(compose_subject_code("Arte", true, false), "ART.PRE");
    }
}
