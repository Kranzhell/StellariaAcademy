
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

#[must_use]
pub fn bootstrap_enabled(ctx: &AppContext) -> bool {
    ctx.config
        .settings::<AppSettings>()
        .ok()
        .and_then(|settings| settings.bootstrap_enabled)
        .unwrap_or(false)
}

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
