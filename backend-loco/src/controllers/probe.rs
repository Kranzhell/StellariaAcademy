//! Sondas de RBAC para los tests de integración.
//!
//! Solo se registran cuando el entorno es `Test` (ver `app.rs`); en desarrollo
//! y producción estas rutas no existen.

use crate::core::authz::{AcademicCalendarManage, RequirePermission};
use loco_rs::prelude::*;

async fn require_calendar_manage(_: RequirePermission<AcademicCalendarManage>) -> Result<Response> {
    format::empty_json()
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/_test")
        .add("/require-permission", get(require_calendar_manage))
}
