//! Ajustes propios de la aplicación, leídos del bloque `settings:` de Loco.
//!
//! No se lee `std::env::var` directamente: el valor se interpola en
//! `config/<env>.yaml` y Loco lo expone en `ctx.config.settings()`.

use loco_rs::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
struct AppSettings {
    #[serde(default)]
    bootstrap_enabled: Option<bool>,
}

/// Indica si el alta inicial (`POST /api/v1/auth/bootstrap`) está habilitada
/// en este despliegue.
///
/// Un bloque `settings:` ausente, un valor no booleano o una deserialización
/// fallida caen al default `true`: el primer arranque de una red LAN y los
/// tests siguen funcionando sin configuración adicional.
#[must_use]
pub fn bootstrap_enabled(ctx: &AppContext) -> bool {
    ctx.config
        .settings::<AppSettings>()
        .ok()
        .and_then(|settings| settings.bootstrap_enabled)
        .unwrap_or(true)
}
