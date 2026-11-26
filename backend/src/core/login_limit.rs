//! Limitador de intentos de login, en memoria y por instancia de aplicación.
//!
//! Dos contadores independientes con ventana temporal:
//!
//! - `(ip, identifier)` — protege cada cuenta concreta.
//! - `ip` — protege contra pulverización de varias cuentas desde un mismo host.
//!
//! Se guarda en `AppContext::shared_store`, así que cada `App`/`TestApp` tiene
//! su propio estado y no hay variables globales compartidas entre tests.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use loco_rs::prelude::*;

/// Máximo de claves rastreadas antes de podar/evictar las más antiguas. Evita
/// que un atacante crezca el mapa sin límite usando identificadores aleatorios.
const MAX_TRACKED_KEYS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Account(IpAddr, String),
    Ip(IpAddr),
}

impl Key {
    fn account(ip: IpAddr, identifier: &str) -> Self {
        Self::Account(ip, identifier.trim().to_lowercase())
    }

    fn ip(ip: IpAddr) -> Self {
        Self::Ip(ip)
    }
}

#[derive(Debug, Clone, Copy)]
struct Attempt {
    count: usize,
    first: Instant,
}

/// Estado compartido del limitador.
#[derive(Clone, Default)]
pub struct LoginLimiter {
    state: Arc<Mutex<HashMap<Key, Attempt>>>,
}

impl LoginLimiter {
    /// `true` cuando alguna de las dos ventanas ya alcanzó su tope. Solo se
    /// llama antes de intentar la verificación de credenciales.
    #[must_use]
    pub fn is_blocked(
        &self,
        ip: IpAddr,
        identifier: &str,
        cfg: crate::app_settings::LoginLimitConfig,
    ) -> bool {
        let mut state = self.lock();
        let now = Instant::now();
        Self::prune(&mut state, now, cfg.window);

        (cfg.account_attempts > 0
            && Self::count(&state, &Key::account(ip, identifier), now, cfg.window)
                >= cfg.account_attempts)
            || (cfg.ip_attempts > 0
                && Self::count(&state, &Key::ip(ip), now, cfg.window) >= cfg.ip_attempts)
    }

    /// Contabiliza un intento fallido en ambos contadores activos.
    pub fn register_failure(
        &self,
        ip: IpAddr,
        identifier: &str,
        cfg: crate::app_settings::LoginLimitConfig,
    ) {
        let mut state = self.lock();
        let now = Instant::now();
        Self::prune(&mut state, now, cfg.window);
        if cfg.account_attempts > 0 {
            Self::bump(&mut state, Key::account(ip, identifier), now, cfg.window);
        }
        if cfg.ip_attempts > 0 {
            Self::bump(&mut state, Key::ip(ip), now, cfg.window);
        }
    }

    /// Un login correcto limpia únicamente la cuenta implicada: el contador
    /// global por IP conserva los fallos de las demás cuentas del mismo host.
    pub fn clear_account(&self, ip: IpAddr, identifier: &str) {
        self.lock().remove(&Key::account(ip, identifier));
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Key, Attempt>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn count(state: &HashMap<Key, Attempt>, key: &Key, now: Instant, window: Duration) -> usize {
        state
            .get(key)
            .filter(|attempt| now.duration_since(attempt.first) < window)
            .map_or(0, |attempt| attempt.count)
    }

    fn bump(state: &mut HashMap<Key, Attempt>, key: Key, now: Instant, window: Duration) {
        let entry = state.entry(key).or_insert(Attempt {
            count: 0,
            first: now,
        });
        if now.duration_since(entry.first) >= window {
            entry.count = 0;
            entry.first = now;
        }
        entry.count = entry.count.saturating_add(1);
    }

    fn prune(state: &mut HashMap<Key, Attempt>, now: Instant, window: Duration) {
        if state.len() <= MAX_TRACKED_KEYS {
            return;
        }
        state.retain(|_, attempt| now.duration_since(attempt.first) < window);
        if state.len() <= MAX_TRACKED_KEYS {
            return;
        }
        let mut oldest: Vec<(Key, Instant)> = state
            .iter()
            .map(|(key, attempt)| (key.clone(), attempt.first))
            .collect();
        oldest.sort_by_key(|(_, first)| *first);
        let excess = oldest.len() - MAX_TRACKED_KEYS;
        for (key, _) in oldest.into_iter().take(excess) {
            state.remove(&key);
        }
    }
}

/// Obtiene el limitador del `shared_store`, creándolo si el contexto no pasó
/// por `Hooks::after_context` (tests unitarios con contextos construidos a mano).
#[must_use]
pub fn handle(ctx: &AppContext) -> LoginLimiter {
    if let Some(limiter) = ctx.shared_store.get::<LoginLimiter>() {
        return limiter;
    }
    let limiter = LoginLimiter::default();
    ctx.shared_store.insert(limiter.clone());
    limiter
}

#[cfg(test)]
mod tests {
    use std::{net::IpAddr, thread, time::Duration};

    use super::*;
    use crate::app_settings::LoginLimitConfig;

    fn ip() -> IpAddr {
        "127.0.0.1".parse().expect("IP de prueba")
    }

    fn cfg(account: usize, ip_limit: usize, window: Duration) -> LoginLimitConfig {
        LoginLimitConfig {
            account_attempts: account,
            ip_attempts: ip_limit,
            window,
        }
    }

    #[test]
    fn blocks_after_the_configured_number_of_failures() {
        let limiter = LoginLimiter::default();
        let cfg = cfg(2, 0, Duration::from_secs(60));
        assert!(!limiter.is_blocked(ip(), "ana", cfg));
        limiter.register_failure(ip(), "ana", cfg);
        limiter.register_failure(ip(), "ana", cfg);
        assert!(limiter.is_blocked(ip(), "ana", cfg));
    }

    #[test]
    fn a_successful_login_clears_only_that_account() {
        let limiter = LoginLimiter::default();
        let cfg = cfg(2, 0, Duration::from_secs(60));
        limiter.register_failure(ip(), "ana", cfg);
        limiter.clear_account(ip(), "ana");
        assert!(!limiter.is_blocked(ip(), "ana", cfg));
    }

    #[test]
    fn the_global_ip_counter_is_independent_from_the_account_one() {
        let limiter = LoginLimiter::default();
        let cfg = cfg(0, 1, Duration::from_secs(60));
        limiter.register_failure(ip(), "ana", cfg);
        assert!(limiter.is_blocked(ip(), "otra-cuenta", cfg));
        limiter.clear_account(ip(), "otra-cuenta");
        assert!(limiter.is_blocked(ip(), "otra-cuenta", cfg));
    }

    #[test]
    fn the_window_expires_and_allows_retry() {
        let limiter = LoginLimiter::default();
        let cfg = cfg(1, 0, Duration::from_millis(30));
        limiter.register_failure(ip(), "ana", cfg);
        assert!(limiter.is_blocked(ip(), "ana", cfg));
        thread::sleep(Duration::from_millis(40));
        assert!(!limiter.is_blocked(ip(), "ana", cfg));
    }
}
