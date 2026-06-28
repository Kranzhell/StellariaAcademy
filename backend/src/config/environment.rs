use std::env;

use crate::core::errors::AppError;

pub const JWT_SECRET_MIN_LENGTH: usize = 32;
pub const DEFAULT_JWT_EXPIRATION_HOURS: i64 = 8;
pub const MAX_JWT_EXPIRATION_HOURS: i64 = 24;
const PLACEHOLDER_SECRETS: &[&str] = &[
    "replace-this-with-a-random-secret-of-at-least-32-chars",
    "changeme",
    "secret",
    "supersecret",
    "",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

impl AppEnv {
    pub fn is_production(&self) -> bool {
        matches!(self, Self::Production)
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub jwt_expiration_hours: i64,
    pub bootstrap_token: Option<String>,
    pub server_host: String,
    pub server_port: u16,
    pub db_max_connections: u32,
    pub db_min_connections: u32,
    pub db_connect_timeout_secs: u64,
    pub db_idle_timeout_secs: u64,
    pub cors_allowed_origins: Vec<String>,
    pub app_env: AppEnv,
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

        let jwt_issuer = env::var("JWT_ISSUER")
            .map_err(|_| AppError::Config("JWT_ISSUER must be set".into()))?;
        if jwt_issuer.trim().is_empty() {
            return Err(AppError::Config("JWT_ISSUER is empty".into()));
        }

        let jwt_audience = env::var("JWT_AUDIENCE")
            .map_err(|_| AppError::Config("JWT_AUDIENCE must be set".into()))?;
        if jwt_audience.trim().is_empty() {
            return Err(AppError::Config("JWT_AUDIENCE is empty".into()));
        }

        let jwt_expiration_hours =
            parse_env_or("JWT_EXPIRATION_HOURS", DEFAULT_JWT_EXPIRATION_HOURS)?;
        if !(1..=MAX_JWT_EXPIRATION_HOURS).contains(&jwt_expiration_hours) {
            return Err(AppError::Config(format!(
                "JWT_EXPIRATION_HOURS must be between 1 and {MAX_JWT_EXPIRATION_HOURS}"
            )));
        }

        let bootstrap_token = env::var("BOOTSTRAP_TOKEN").ok().filter(|s| !s.is_empty());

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

        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:4200".into())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();

        let app_env = match env::var("APP_ENV")
            .unwrap_or_else(|_| "development".into())
            .trim()
        {
            "production" => AppEnv::Production,
            _ => AppEnv::Development,
        };

        if app_env.is_production() && cors_allowed_origins.iter().any(|o| o == "*") {
            return Err(AppError::Config(
                "CORS_ALLOWED_ORIGINS cannot contain '*' in production".into(),
            ));
        }

        Ok(Self {
            database_url,
            jwt_secret,
            jwt_issuer,
            jwt_audience,
            jwt_expiration_hours,
            bootstrap_token,
            server_host,
            server_port,
            db_max_connections,
            db_min_connections,
            db_connect_timeout_secs,
            db_idle_timeout_secs,
            cors_allowed_origins,
            app_env,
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
