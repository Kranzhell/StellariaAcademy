//! Lookups legibles compartidos por las respuestas de grading.
//!
//! Las respuestas de notas y de resultados embeben al estudiante (con
//! `first_names`/`last_names`/`student_code`) y el contexto de la materia
//! (nombre, régimen y curso). Este módulo precarga esas relaciones **en lote**
//! por página, reutilizando los helpers de `services/enrollments`, para no
//! introducir consultas por fila ni depender de permisos de directorio.

use std::collections::{HashMap, HashSet};

use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::{
    models::{academic_levels, academic_terms, course_subjects, enrollments, students, subjects},
    services::enrollments::{CourseLookup, PersonLookup},
    views::{
        academic_calendar::regime_to_str, enrollments::EnrollmentStudentSummary,
        grading::GradingContextIdentity,
    },
};

/// Identidad legible de una nota o resultado: estudiante por matrícula más el
/// contexto constante de la materia de curso.
pub(crate) struct GradingIdentityLoader {
    enrollments: HashMap<Uuid, enrollments::Model>,
    students: HashMap<Uuid, students::Model>,
    people: PersonLookup,
    context: GradingContextIdentity,
}

impl GradingIdentityLoader {
    /// Precarga matrículas, estudiantes, personas, materia y curso.
    ///
    /// # Errors
    ///
    /// Cuando falla alguna de las consultas de precarga.
    pub(crate) async fn load(
        db: &impl ConnectionTrait,
        course_subject: &course_subjects::Model,
        level: &academic_levels::Model,
        enrollment_ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<Self> {
        let enrollment_ids: Vec<Uuid> = enrollment_ids
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let enrollment_rows = if enrollment_ids.is_empty() {
            Vec::new()
        } else {
            enrollments::Entity::find()
                .filter(enrollments::Column::Id.is_in(enrollment_ids))
                .filter(enrollments::Column::DeletedAt.is_null())
                .all(db)
                .await?
        };
        let enrollments: HashMap<Uuid, enrollments::Model> = enrollment_rows
            .into_iter()
            .map(|enrollment| (enrollment.id, enrollment))
            .collect();

        let student_ids: Vec<Uuid> = enrollments
            .values()
            .map(|enrollment| enrollment.student_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let student_rows = if student_ids.is_empty() {
            Vec::new()
        } else {
            students::Entity::find()
                .filter(students::Column::Id.is_in(student_ids))
                .filter(students::Column::DeletedAt.is_null())
                .all(db)
                .await?
        };
        let students: HashMap<Uuid, students::Model> = student_rows
            .into_iter()
            .map(|student| (student.id, student))
            .collect();
        let people =
            PersonLookup::load(db, students.values().map(|student| student.person_id)).await?;

        // La identidad histórica se conserva aunque la materia se haya retirado
        // del catálogo; `display_name` prefiere el snapshot congelado.
        let subject = subjects::Entity::find_by_id(course_subject.subject_id)
            .one(db)
            .await?;
        let course = CourseLookup::load(db, [course_subject.course_id]).await?;

        Ok(Self {
            enrollments,
            students,
            people,
            context: GradingContextIdentity::new(
                subject.map(|subject| course_subject.display_name(&subject)),
                Some(regime_to_str(level.grading_regime).to_string()),
                course.summary(course_subject.course_id),
            ),
        })
    }

    /// Summary legible del estudiante dueño de la matrícula.
    #[must_use]
    pub(crate) fn student(&self, enrollment_id: Uuid) -> Option<EnrollmentStudentSummary> {
        let enrollment = self.enrollments.get(&enrollment_id)?;
        let student = self.students.get(&enrollment.student_id)?;
        Some(EnrollmentStudentSummary::from_parts(
            student,
            self.people.get(student.person_id),
        ))
    }

    /// Contexto constante de la materia de curso.
    #[must_use]
    pub(crate) fn context(&self) -> &GradingContextIdentity {
        &self.context
    }
}

/// Precarga los lapsos por id para las respuestas que los embeben.
///
/// # Errors
///
/// Cuando falla la consulta de lapsos.
pub(crate) async fn load_terms(
    db: &impl ConnectionTrait,
    term_ids: impl IntoIterator<Item = Uuid>,
) -> Result<HashMap<Uuid, academic_terms::Model>> {
    let term_ids: Vec<Uuid> = term_ids
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if term_ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(academic_terms::Entity::find()
        .filter(academic_terms::Column::Id.is_in(term_ids))
        .all(db)
        .await?
        .into_iter()
        .map(|term| (term.id, term))
        .collect())
}
