use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

/// `m0006_users_must_change_password` — Etapa 14: clave temporal generada por
/// el sistema y cambio obligatorio en el primer acceso o tras un reset
/// administrativo.
///
/// El default `false` preserva el comportamiento de las cuentas existentes y
/// del bootstrap del Director: solo las altas/resets gestionados por
/// Dirección/Coordinación (y el alta completa de empleado con cuenta) nacen con
/// el flag en `true`.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "ALTER TABLE public.users
                ADD COLUMN must_change_password boolean NOT NULL DEFAULT false",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "ALTER TABLE public.users DROP COLUMN must_change_password",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
