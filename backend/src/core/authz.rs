use axum::{extract::FromRequestParts, http::request::Parts};

use crate::core::errors::AppError;
use crate::core::extraction::AuthUser;
use crate::core::state::AppState;

/// Rol derivado de `employees.employee_type` e incrustado en el JWT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Director,
    Coordinator,
    Administrative,
    Teacher,
}

impl Role {
    /// Convierte el claim `role` del JWT en un `Role` conocido.
    pub fn from_claim(claim: &str) -> Result<Self, AppError> {
        match claim {
            "director" => Ok(Self::Director),
            "coordinator" => Ok(Self::Coordinator),
            "administrative" => Ok(Self::Administrative),
            "teacher" => Ok(Self::Teacher),
            _ => Err(AppError::Forbidden),
        }
    }

    /// Devuelve el texto del claim que se incrusta en el JWT.
    pub fn as_claim(&self) -> &'static str {
        match self {
            Self::Director => "director",
            Self::Coordinator => "coordinator",
            Self::Administrative => "administrative",
            Self::Teacher => "teacher",
        }
    }

    /// Indica si el rol dispone de un permiso dado.
    pub fn has_permission(&self, perm: Permission) -> bool {
        match self {
            Self::Director | Self::Coordinator => matches!(
                perm,
                Permission::AcademicCalendarManage | Permission::AcademicCalendarRead
            ),
            Self::Administrative | Self::Teacher => {
                matches!(perm, Permission::AcademicCalendarRead)
            }
        }
    }
}

/// Permisos aplicados por los extractores `RequirePermission`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    AcademicCalendarManage,
    AcademicCalendarRead,
}

/// Trait marcador para un permiso concreto, usado por `RequirePermission`.
pub trait PermissionMarker: Send + Sync + 'static {
    const PERMISSION: Permission;
}

pub struct AcademicCalendarManage;
impl PermissionMarker for AcademicCalendarManage {
    const PERMISSION: Permission = Permission::AcademicCalendarManage;
}

pub struct AcademicCalendarRead;
impl PermissionMarker for AcademicCalendarRead {
    const PERMISSION: Permission = Permission::AcademicCalendarRead;
}

/// Extractor que exige que el usuario autenticado disponga de un permiso.
///
/// Se usa como parámetro de handler con un tipo marcador:
///
/// ```ignore
/// async fn handler(
///     _: RequirePermission<AcademicCalendarManage>,
/// ) -> Result<Json<...>, AppError> { ... }
/// ```
pub struct RequirePermission<P: PermissionMarker>(pub std::marker::PhantomData<P>);

impl<P: PermissionMarker> FromRequestParts<AppState> for RequirePermission<P> {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_user = AuthUser::from_request_parts(parts, state).await?;
        let role = Role::from_claim(&auth_user.role)?;
        if role.has_permission(P::PERMISSION) {
            Ok(Self(std::marker::PhantomData))
        } else {
            Err(AppError::Forbidden)
        }
    }
}
