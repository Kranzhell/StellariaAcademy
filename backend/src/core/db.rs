use loco_rs::prelude::*;
use sea_orm::{DbErr, RuntimeErr};

use crate::errors;

#[must_use]
pub fn unique_violation_constraint(err: &DbErr) -> Option<&str> {
    let runtime = match err {
        DbErr::Exec(runtime) | DbErr::Query(runtime) | DbErr::Conn(runtime) => runtime,
        _ => return None,
    };
    let RuntimeErr::SqlxError(sqlx_error) = runtime else {
        return None;
    };
    match sqlx_error.as_ref() {
        sea_orm::sqlx::Error::Database(database_error) => database_error.constraint(),
        _ => None,
    }
}

#[must_use]
pub fn map_unique_violation(
    err: DbErr,
    constraint: &str,
    code: &str,
    message: impl Into<String>,
) -> Error {
    if unique_violation_constraint(&err) == Some(constraint) {
        errors::business_conflict(code, message)
    } else {
        err.into()
    }
}
