use std::env;

use crate::core::errors::AppError;

pub const JWT_SECRET_MIN_LENGTH: usize = 32;
const PLACEHOLDER_SECRETS: &[&str] = &[
    "replace-this-with-a-random-secret-of-at-least-32-chars",
    "changeme",
    "secret",
    "supersecret",
    "",
];

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_expiration_hours: i64,
    pub server_host: String,
    pub server_port: u16,
    pub db_max_connections: u32,
    pub db_min_connections: u32,
    pub db_connect_timeout_secs: u64,
    pub db_idle_timeout_secs: u64,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, AppError> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| AppError::Config("DATABASE_URL must be set".into()))?;
        if database_url.trim().is_empty() {
            return Err(AppError::Config("DATABASE_URL is empty".into()));
        }

        let jwt_secret = env::var("JWT_SECRET")
            .map_err(|_| AppError::Config("JWT_SECRET must be set".into()))?;
        if jwt_secret.len() < JWT_SECRET_MIN_LENGTH {
            return Err(AppError::Config(format!(
                "JWT_SECRET must be at least {JWT_SECRET_MIN_LENGTH} characters (got {})",
                jwt_secret.len()
            )));
        }
        let normalized = jwt_secret.to_ascii_lowercase();
        if PLACEHOLDER_SECRETS
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&normalized))
        {
            return Err(AppError::Config(
                "JWT_SECRET is a known placeholder value; generate a real secret".into(),
            ));
        }

        let jwt_expiration_hours = parse_env_or("JWT_EXPIRATION_HOURS", 24i64)?;
        if !(1..=24 * 30).contains(&jwt_expiration_hours) {
            return Err(AppError::Config(
                "JWT_EXPIRATION_HOURS must be between 1 and 720 (30 days)".into(),
            ));
        }

        let server_host = env::var("SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".into());
        let server_port = parse_env_or("SERVER_PORT", 3000u16)?;
        let db_max_connections = parse_env_or("DB_MAX_CONNECTIONS", 20u32)?;
        let db_min_connections = parse_env_or("DB_MIN_CONNECTIONS", 2u32)?;
        let db_connect_timeout_secs = parse_env_or("DB_CONNECT_TIMEOUT_SECS", 10u64)?;
        let db_idle_timeout_secs = parse_env_or("DB_IDLE_TIMEOUT_SECS", 600u64)?;

        if db_min_connections > db_max_connections {
            return Err(AppError::Config(
                "DB_MIN_CONNECTIONS cannot exceed DB_MAX_CONNECTIONS".into(),
            ));
        }

        Ok(Self {
            database_url,
            jwt_secret,
            jwt_expiration_hours,
            server_host,
            server_port,
            db_max_connections,
            db_min_connections,
            db_connect_timeout_secs,
            db_idle_timeout_secs,
        })
    }
}

fn parse_env_or<T>(key: &str, default: T) -> Result<T, AppError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(key) {
        Ok(value) => value
            .parse::<T>()
            .map_err(|e| AppError::Config(format!("invalid {key}: {e}"))),
        Err(_) => Ok(default),
    }
}
