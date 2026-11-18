//! Identidad del plantel: membrete y logo configurables por la Dirección.
//!
//! `cache` mantiene la fila singleton en memoria, dentro de `shared_store`, de
//! modo que ni los boletines Typst ni los endpoints HTTP repiten la consulta a
//! PostgreSQL. Las mutaciones transaccionales viven en este módulo.

pub mod cache;

pub use cache::{CachedSchoolProfile, LogoAsset, SchoolProfileCache};
