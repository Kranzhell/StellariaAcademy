//! Servicios de horarios.
//!
//! Cada submódulo cubre un caso de uso (`classrooms`, `slots`) y recibe
//! `AppContext`; no conocen extractores HTTP ni `StatusCode`.

pub mod classrooms;
