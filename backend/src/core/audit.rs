use sea_orm::ConnectionTrait;
use sea_orm::sea_query::{Alias, IntoTableRef, Query, TableRef};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::entities::academic_audit_logs;

/// Entrada para insertar en `academic_audit_logs` desde cualquier
/// servicio. Permite extender la tabla con nuevos `entity_table` sin
/// acoplar los módulos entre sí.
#[derive(Debug)]
pub struct AuditEntry<'a> {
    pub actor_user_id: Option<Uuid>,
    pub actor_employee_id: Option<Uuid>,
    pub entity_table: &'a str,
    pub entity_id: Uuid,
    pub action: &'a str,
    pub before_data: Option<serde_json::Value>,
    pub after_data: Option<serde_json::Value>,
    pub reason: Option<&'a str>,
}

/// Inserta una fila en `academic_audit_logs`. Pensado para uso interno
/// desde los servicios que emiten auditoría transaccional. Acepta
/// cualquier conexión (transacción o conexión directa).
pub async fn insert_audit_log<C: ConnectionTrait>(
    db: &C,
    entry: &AuditEntry<'_>,
) -> Result<(), AppError> {
    let now: sea_orm::entity::prelude::DateTimeWithTimeZone = chrono::Utc::now().into();
    let table: TableRef =
        (Alias::new("public"), Alias::new("academic_audit_logs")).into_table_ref();

    let stmt = Query::insert()
        .into_table(table)
        .columns([
            Alias::new("id"),
            Alias::new("actor_user_id"),
            Alias::new("actor_employee_id"),
            Alias::new("entity_table"),
            Alias::new("entity_id"),
            Alias::new("action"),
            Alias::new("before_data"),
            Alias::new("after_data"),
            Alias::new("reason"),
            Alias::new("occurred_at"),
        ])
        .values_panic([
            Uuid::new_v4().into(),
            entry.actor_user_id.into(),
            entry.actor_employee_id.into(),
            entry.entity_table.to_string().into(),
            entry.entity_id.into(),
            entry.action.to_string().into(),
            entry.before_data.clone().into(),
            entry.after_data.clone().into(),
            entry.reason.map(|s| s.to_string()).into(),
            now.into(),
        ])
        .to_owned();

    let result = db.execute(&stmt).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::Internal(
            "academic_audit_logs insert affected 0 rows".into(),
        ));
    }
    Ok(())
}

/// Helper: re-export del ActiveModel generado para que los servicios
/// que necesiten emitir auditoría no dependan del módulo `grading`.
pub use academic_audit_logs::ActiveModel as AcademicAuditLogActiveModel;
