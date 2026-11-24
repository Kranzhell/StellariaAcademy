//! Escenarios de integración de la auditoría académica (Fase 7).
//!
//! Verifica que cada mutación crítica escriba su traza en
//! `academic_audit_logs` con `actor_user_id` / `actor_employee_id` y con los
//! snapshots `before_data` / `after_data` esperados.

use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use serde_json::json;
use stellaria_core::models::_entities::academic_audit_logs::{Column, Entity, Model};
use stellaria_core::models::_entities::student_evaluation_grades as grade_entity;
use uuid::Uuid;

use crate::common::TestApp;

use super::grading::{
    add_course_subject, annual_results, apply_remediation, body_json, calculate, calculate_annual,
    create_course, create_employee, create_enrollment, create_evaluation, create_student,
    create_subject, create_year, header, id_of, level_by_number, open_term, patch_term,
    patch_year_status, publish, put_ebra, put_quantitative, teacher_session_with_id, terms_of_year,
};
use super::prepare_data;

// ── Utilidades ─────────────────────────────────────────────────────────────

async fn rows_for(app: &TestApp, audit_action: &str) -> Vec<Model> {
    Entity::find()
        .filter(Column::Action.eq(audit_action))
        .order_by_asc(Column::OccurredAt)
        .all(&app.app_context.db)
        .await
        .expect("audit rows should be readable")
}

fn assert_actor(row: &Model, user_id: Uuid, employee_id: Uuid) {
    assert_eq!(row.actor_user_id, Some(user_id), "actor_user_id");
    assert_eq!(
        row.actor_employee_id,
        Some(employee_id),
        "actor_employee_id"
    );
}

fn before(row: &Model) -> &serde_json::Value {
    row.before_data.as_ref().expect("before_data snapshot")
}

fn after(row: &Model) -> &serde_json::Value {
    row.after_data.as_ref().expect("after_data snapshot")
}

async fn create_assignment(
    app: &TestApp,
    token: &str,
    course_subject_id: &str,
    employee_id: &str,
    role: &str,
) -> String {
    let (key, value) = header(token);
    let response = app
        .server
        .post("/api/v1/teacher-assignments")
        .add_header(key, value)
        .json(&json!({
            "course_subject_id": course_subject_id,
            "employee_id": employee_id,
            "role": role,
        }))
        .await;
    let status = response.status_code();
    let body = response.text();
    assert_eq!(status, 201, "create assignment failed ({status}): {body}");
    id_of(&body_json(&body))
}

// ── 1. Calendario: transiciones de año y force_open ───────────────────────

#[tokio::test]
async fn school_year_status_and_force_open_changes_are_audited() {
    let app = TestApp::spawn().await;
    let director = prepare_data::init_user_login(&app).await;
    let token = director.token.clone();
    let user_id = director.user.id;
    let employee_id = director.user.employee_id.expect("director employee");

    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    patch_year_status(&app, &token, &year_id, "active").await;
    patch_year_status(&app, &token, &year_id, "closed").await;

    let transitions = rows_for(&app, "school_year.status_changed").await;
    assert_eq!(transitions.len(), 2, "planned→active y active→closed");
    for row in &transitions {
        assert_actor(row, user_id, employee_id);
        assert_eq!(row.entity_table, "school_years");
        assert_eq!(row.entity_id.to_string(), year_id);
    }
    assert_eq!(before(&transitions[0])["status"], "planned");
    assert_eq!(after(&transitions[0])["status"], "active");
    assert_eq!(before(&transitions[1])["status"], "active");
    assert_eq!(after(&transitions[1])["status"], "closed");

    // Un segundo año sigue abierto para alternar `force_open`.
    let second = create_year(&app, &token, 2027).await;
    let second_id = id_of(&second);
    let terms = terms_of_year(&app, &token, &second_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id").to_string();
    patch_term(
        &app,
        &token,
        &second_id,
        &term_id,
        json!({ "force_open": true }),
    )
    .await;
    patch_term(
        &app,
        &token,
        &second_id,
        &term_id,
        json!({ "force_open": false }),
    )
    .await;

    let forced = rows_for(&app, "academic_term.force_open_changed").await;
    assert_eq!(forced.len(), 2, "activación y desactivación de force_open");
    for row in &forced {
        assert_actor(row, user_id, employee_id);
        assert_eq!(row.entity_table, "academic_terms");
        assert_eq!(row.entity_id.to_string(), term_id);
    }
    assert_eq!(before(&forced[0])["force_open"], false);
    assert_eq!(after(&forced[0])["force_open"], true);
    assert_eq!(before(&forced[1])["force_open"], true);
    assert_eq!(after(&forced[1])["force_open"], false);
}

// ── 2. Matrículas: guía de curso y asignaciones docentes ───────────────────

#[tokio::test]
async fn homeroom_and_teacher_assignment_changes_are_audited() {
    let app = TestApp::spawn().await;
    let director = prepare_data::init_user_login(&app).await;
    let token = director.token.clone();
    let user_id = director.user.id;
    let employee_id = director.user.employee_id.expect("director employee");

    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let primary = level_by_number(&app, &token, "primary", 3).await;
    let teacher_a = create_employee(&app, &token, "DOC-AUDIT-A", "teacher").await;
    let teacher_b = create_employee(&app, &token, "DOC-AUDIT-B", "teacher").await;
    let subject = create_subject(&app, &token, "Matemática Auditoría", false).await;
    let course_id = create_course(&app, &token, &year_id, &primary, Some(&teacher_a)).await;
    let course_subject = add_course_subject(&app, &token, &course_id, &subject, None).await;

    // Reemplazo del Docente de Aula.
    let (key, value) = header(&token);
    let response = app
        .server
        .patch(&format!("/api/v1/courses/{course_id}"))
        .add_header(key, value)
        .json(&json!({ "homeroom_teacher_id": teacher_b }))
        .await;
    assert_eq!(
        response.status_code(),
        200,
        "patch homeroom failed: {}",
        response.text()
    );

    let homeroom = rows_for(&app, "course.homeroom_changed").await;
    assert_eq!(homeroom.len(), 1);
    assert_actor(&homeroom[0], user_id, employee_id);
    assert_eq!(homeroom[0].entity_table, "courses");
    assert_eq!(homeroom[0].entity_id.to_string(), course_id);
    assert_eq!(
        before(&homeroom[0])["homeroom_teacher_id"].as_str(),
        Some(teacher_a.as_str())
    );
    assert_eq!(
        after(&homeroom[0])["homeroom_teacher_id"].as_str(),
        Some(teacher_b.as_str())
    );

    // Alta, edición y baja de una asignación explícita.
    let assignment_id =
        create_assignment(&app, &token, &course_subject.id, &teacher_a, "assistant").await;

    let (key, value) = header(&token);
    let response = app
        .server
        .patch(&format!("/api/v1/teacher-assignments/{assignment_id}"))
        .add_header(key, value)
        .json(&json!({ "workload_percentage": 50.0 }))
        .await;
    assert_eq!(
        response.status_code(),
        200,
        "patch assignment failed: {}",
        response.text()
    );

    let (key, value) = header(&token);
    let response = app
        .server
        .delete(&format!("/api/v1/teacher-assignments/{assignment_id}"))
        .add_header(key, value)
        .await;
    assert_eq!(response.status_code(), 204);

    let created = rows_for(&app, "teacher_assignment.created").await;
    assert_eq!(created.len(), 1);
    assert_actor(&created[0], user_id, employee_id);
    assert_eq!(created[0].entity_table, "teacher_assignments");
    assert_eq!(created[0].entity_id.to_string(), assignment_id);
    assert_eq!(created[0].before_data, None);
    assert_eq!(after(&created[0])["role"], "assistant");
    assert_eq!(after(&created[0])["status"], "active");

    let updated = rows_for(&app, "teacher_assignment.updated").await;
    assert_eq!(updated.len(), 1);
    assert_actor(&updated[0], user_id, employee_id);
    assert_eq!(updated[0].entity_id.to_string(), assignment_id);
    assert_ne!(updated[0].before_data, updated[0].after_data);

    let deleted = rows_for(&app, "teacher_assignment.deleted").await;
    assert_eq!(deleted.len(), 1);
    assert_actor(&deleted[0], user_id, employee_id);
    assert_eq!(deleted[0].entity_id.to_string(), assignment_id);
    assert!(before(&deleted[0])["deleted_at"].is_null());
    assert!(!after(&deleted[0])["deleted_at"].is_null());
}

// ── 3. Grading: anulación, cierre anual y reparación ──────────────────────

#[tokio::test]
#[ignore = "TODO: high_school_stage_disabled"]
async fn grade_void_remediation_and_annual_closure_are_audited() {
    let app = TestApp::spawn().await;
    let director = prepare_data::init_user_login(&app).await;
    let token = director.token.clone();
    let user_id = director.user.id;
    let employee_id = director.user.employee_id.expect("director employee");

    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &token, &year_id).await;
    let term_ids: Vec<String> = terms
        .iter()
        .map(|term| term["id"].as_str().expect("term id").to_string())
        .collect();
    for term_id in &term_ids {
        open_term(&app, &token, &year_id, term_id).await;
    }

    let third = level_by_number(&app, &token, "high_school", 3).await;
    let teacher = create_employee(&app, &token, "DOC-AUDIT-G", "teacher").await;
    let math = create_subject(&app, &token, "Matemática Auditoría G", false).await;
    let course_id = create_course(&app, &token, &year_id, &third, Some(&teacher)).await;
    let course_subject = add_course_subject(&app, &token, &course_id, &math, Some(&teacher)).await;

    let student = create_student(&app, &token, "EST-AUDIT-G").await;
    let enrollment = create_enrollment(&app, &token, &student, &course_id).await;

    let mut first_evaluation = String::new();
    for (index, term_id) in term_ids.iter().enumerate() {
        let evaluation = create_evaluation(
            &app,
            &token,
            &course_subject.id,
            term_id,
            &format!("Examen {}", index + 1),
            Some(100.0),
        )
        .await;
        let evaluation_id = id_of(&evaluation);
        if index == 0 {
            first_evaluation = evaluation_id.clone();
        }
        publish(&app, &token, &evaluation_id).await;
        let (status, body) = put_quantitative(&app, &token, &evaluation_id, &enrollment, 8.0).await;
        assert_eq!(status, 200, "carga de nota falló: {body}");
        let (status, body) = calculate(&app, &token, &course_subject.id, term_id, json!({})).await;
        assert_eq!(status, 200, "cierre de lapso falló: {body}");
    }

    // Anulación con motivo: el resultado ya calculado del lapso se conserva.
    let (key, value) = header(&token);
    let response = app
        .server
        .post(&format!(
            "/api/v1/evaluations/{first_evaluation}/grades/{enrollment}/void"
        ))
        .add_header(key, value)
        .json(&json!({ "void_reason": "Error de digitación" }))
        .await;
    assert_eq!(
        response.status_code(),
        200,
        "void falló: {}",
        response.text()
    );

    let voided = rows_for(&app, "grade.voided").await;
    assert_eq!(voided.len(), 1);
    assert_actor(&voided[0], user_id, employee_id);
    assert_eq!(voided[0].entity_table, "student_evaluation_grades");
    assert_eq!(voided[0].reason.as_deref(), Some("Error de digitación"));
    assert!(before(&voided[0])["voided_at"].is_null());
    assert!(!after(&voided[0])["voided_at"].is_null());

    // Cierre anual: media 8.00 → in_remediation.
    let (status, body) = calculate_annual(&app, &token, &course_subject.id).await;
    assert_eq!(status, 200, "cierre anual falló: {body}");
    assert_eq!(body["calculated"], 1);
    let annuals = annual_results(&app, &token, &course_subject.id).await;
    let annual = &annuals["items"][0];
    let annual_id = annual["id"].as_str().expect("annual id").to_string();
    assert_eq!(annual["status"], "in_remediation");

    let closures = rows_for(&app, "annual_result.calculated").await;
    assert_eq!(closures.len(), 1);
    assert_actor(&closures[0], user_id, employee_id);
    assert_eq!(closures[0].entity_table, "course_subjects");
    assert_eq!(closures[0].entity_id.to_string(), course_subject.id);
    assert_eq!(after(&closures[0])["calculated"], 1);

    // Reparación aprobada con nota y motivo.
    let (status, body) = apply_remediation(
        &app,
        &token,
        &annual_id,
        json!({ "remediation_grade": 12.5, "remediation_notes": "Evaluación de revisión" }),
    )
    .await;
    assert_eq!(status, 200, "reparación falló: {body}");
    assert_eq!(body["status"], "passed_remediation");

    let remediations = rows_for(&app, "annual_result.remediation_applied").await;
    assert_eq!(remediations.len(), 1);
    assert_actor(&remediations[0], user_id, employee_id);
    assert_eq!(remediations[0].entity_table, "annual_subject_results");
    assert_eq!(remediations[0].entity_id.to_string(), annual_id);
    assert_eq!(
        remediations[0].reason.as_deref(),
        Some("Evaluación de revisión")
    );
    assert_eq!(after(&remediations[0])["status"], "passed_remediation");
    assert_eq!(before(&remediations[0])["status"], "in_remediation");
}

// ── 4. Grading: corrección con motivo ─────────────────────────────────────

#[tokio::test]
async fn grade_replacement_persists_reason_in_audit_and_superseded_row() {
    let app = TestApp::spawn().await;
    let director = prepare_data::init_user_login(&app).await;
    let token = director.token.clone();
    let _director_actor = (director.user.id, director.user.employee_id);

    let year = create_year(&app, &token, 2026).await;
    let year_id = id_of(&year);
    let terms = terms_of_year(&app, &token, &year_id).await;
    let term_id = terms[0]["id"].as_str().expect("term id").to_string();
    open_term(&app, &token, &year_id, &term_id).await;

    let third = level_by_number(&app, &token, "primary", 3).await;
    let teacher = create_employee(&app, &token, "DOC-AUDIT-R", "teacher").await;
    let (writer, writer_user_id) =
        teacher_session_with_id(&app, &teacher, "doc-audit-r@test.edu").await;
    let math = create_subject(&app, &token, "Matemática Auditoría R", false).await;
    let course_id = create_course(&app, &token, &year_id, &third, Some(&teacher)).await;
    let course_subject = add_course_subject(&app, &token, &course_id, &math, Some(&teacher)).await;
    let student = create_student(&app, &token, "EST-AUDIT-R").await;
    let enrollment = create_enrollment(&app, &token, &student, &course_id).await;

    let evaluation =
        create_evaluation(&app, &writer, &course_subject.id, &term_id, "Examen", None).await;
    let evaluation_id = id_of(&evaluation);
    publish(&app, &writer, &evaluation_id).await;

    let (status, body) = put_ebra(&app, &writer, &evaluation_id, &enrollment, "E").await;
    assert_eq!(status, 200, "carga inicial falló: {body}");

    let reason = "Corrección solicitada por el docente";
    let (key, value) = header(&writer);
    let response = app
        .server
        .put(&format!(
            "/api/v1/evaluations/{evaluation_id}/grades/{enrollment}"
        ))
        .add_header(key, value)
        .json(&json!({ "qualitative_ebra": "B", "reason": reason }))
        .await;
    assert_eq!(
        response.status_code(),
        200,
        "corrección falló: {}",
        response.text()
    );

    let created = rows_for(&app, "grade.created").await;
    assert_eq!(created.len(), 1);
    assert_actor(
        &created[0],
        writer_user_id,
        Uuid::parse_str(&teacher).expect("teacher uuid"),
    );
    assert_eq!(created[0].entity_table, "student_evaluation_grades");
    assert_eq!(created[0].reason, None);

    let replaced = rows_for(&app, "grade.replaced").await;
    assert_eq!(replaced.len(), 1);
    assert_actor(
        &replaced[0],
        writer_user_id,
        Uuid::parse_str(&teacher).expect("teacher uuid"),
    );
    assert_eq!(replaced[0].entity_table, "student_evaluation_grades");
    assert_eq!(replaced[0].reason.as_deref(), Some(reason));
    let superseded_id = after(&replaced[0])["supersedes_grade_id"]
        .as_str()
        .expect("supersedes snapshot")
        .to_string();
    assert_eq!(
        before(&replaced[0])["supersedes_grade_id"].as_str(),
        Some(superseded_id.as_str())
    );

    let superseded =
        grade_entity::Entity::find_by_id(Uuid::parse_str(&superseded_id).expect("uuid"))
            .one(&app.app_context.db)
            .await
            .expect("grade row readable")
            .expect("superseded grade exists");
    assert_eq!(superseded.void_reason.as_deref(), Some(reason));
    assert!(superseded.voided_at.is_some());
}
