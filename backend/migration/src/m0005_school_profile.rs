use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

/// `m0005_school_profile` — Etapa 12: identidad del plantel configurable.
///
/// Una única fila (`id = 1`) con el membrete y el logo del colegio. La semilla
/// reproduce el encabezado neutral que usaban los boletines antes de esta
/// etapa; cualquier personalización posterior la hace la Dirección desde la
/// API. El logo se guarda como `bytea` para que la caché en memoria y el motor
/// Typst compartan el mismo buffer sin copias.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "CREATE TABLE public.school_profile (
                id smallint PRIMARY KEY CHECK (id = 1),
                country_header varchar(160) NOT NULL,
                school_name varchar(200),
                ministry_header varchar(200) NOT NULL,
                tax_id varchar(40),
                dea_code varchar(40),
                location varchar(120),
                logo_bytes bytea,
                logo_mime_type varchar(32),
                updated_at timestamptz NOT NULL DEFAULT now(),
                CONSTRAINT school_profile_logo_pair CHECK (
                    (logo_bytes IS NULL AND logo_mime_type IS NULL)
                    OR (logo_bytes IS NOT NULL AND logo_mime_type IS NOT NULL)
                )
            )",
        )
        .await?;

        exec(
            manager,
            "INSERT INTO public.school_profile (id, country_header, ministry_header)
             VALUES (1, 'República Bolivariana de Venezuela',
                        'Inscrita en el Ministerio del Poder Popular para la Educación')
             ON CONFLICT (id) DO NOTHING",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(manager, "DROP TABLE IF EXISTS public.school_profile").await?;
        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
