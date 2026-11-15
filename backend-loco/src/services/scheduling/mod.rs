//! Servicios de horarios.
//!
//! Cada submódulo cubre un caso de uso (`classrooms`, `slots`) y recibe
//! `AppContext`; no conocen extractores HTTP ni `StatusCode`. La anti-solape
//! transaccional y el alcance docente viven aquí, no en los controladores.

pub mod classrooms;
pub mod slots;

use loco_rs::prelude::*;

/// Abre una transacción de escritura del dominio.
///
/// # Errors
///
/// Cuando el pool no puede entregar una conexión.
pub(crate) async fn begin_txn(ctx: &AppContext) -> Result<sea_orm::DatabaseTransaction> {
    Ok(ctx.db.begin().await?)
}
