//! Lógica de negocio por dominio.
//!
//! Los servicios contienen orquestación, transacciones e invariantes. Reciben
//! `AppContext` (DB, config, mailer) y datos planos, pero **nunca** extractores
//! HTTP ni códigos de estado: esa capa vive en `controllers/`.

pub mod academic_calendar;
pub mod audit;
pub mod directory;
pub mod enrollments;
pub mod grading;
pub mod identity;
pub mod scheduling;
pub mod school_profile;
pub mod teaching;
