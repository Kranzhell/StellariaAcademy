//! Ajustes propios de la aplicación, leídos del bloque `settings:` de Loco.
//!
//! No se lee `std::env::var` directamente: el valor se interpola en
//! `config/<env>.yaml` y Loco lo expone en `ctx.config.settings()`.

use std::time::Duration;

use loco_rs::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
struct AppSettings {
    #[serde(default)]
    bootstrap_enabled: Option<bool>,
    #[serde(default)]
    login_attempt_limit: Option<usize>,
    #[serde(default)]
    login_ip_attempt_limit: Option<usize>,
    #[serde(default)]
    login_window_secs: Option<u64>,
}

/// Ventanas y topes del limitador de login. `0` desactiva ese contador.
#[derive(Debug, Clone, Copy)]
pub struct LoginLimitConfig {
    pub account_attempts: usize,
    pub ip_attempts: usize,
    pub window: Duration,
}

impl Default for LoginLimitConfig {
    fn default() -> Self {
        Self {
            account_attempts: 10,
            ip_attempts: 100,
            window: Duration::from_secs(15 * 60),
        }
    }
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

/// Topes del limitador de intentos fallidos de login.
#[must_use]
pub fn login_limit(ctx: &AppContext) -> LoginLimitConfig {
    let defaults = LoginLimitConfig::default();
    let Ok(settings) = ctx.config.settings::<AppSettings>() else {
        return defaults;
    };
    LoginLimitConfig {
        account_attempts: settings
            .login_attempt_limit
            .unwrap_or(defaults.account_attempts),
        ip_attempts: settings
            .login_ip_attempt_limit
            .unwrap_or(defaults.ip_attempts),
        window: settings
            .login_window_secs
            .map(Duration::from_secs)
            .unwrap_or(defaults.window),
    }
}
