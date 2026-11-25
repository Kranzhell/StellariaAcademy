//! Servicios de horarios.
//!
//! El caso de uso `slots` recibe `AppContext`; no conoce extractores HTTP ni
//! `StatusCode`. La anti-solape transaccional y el alcance docente viven aquí,
//! no en los controladores. Aulas retiradas en ADR-0022.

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
