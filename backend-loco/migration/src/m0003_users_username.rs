use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

// `m0003_users_username` — separa el alias de acceso (`username`) del nombre
// de la persona (`people.first_names` / `people.last_names`).
//
// Contexto y decisiones (ver docs/decisions/0001-users-username-login-identifier.md):
//   * `users.name` era un nombre libre sin unicidad ni formato. Se renombra a
//     `username` y pasa a ser el identificador público de la cuenta.
//   * Regla canónica: minúsculas ASCII, longitud 3–32, empieza por letra y
//     solo admite `[a-z0-9._]`; sin puntos consecutivos ni punto final.
//   * La normalización (trim + lower) vive en Rust; la base solo protege la
//     forma ya normalizada con un `CHECK` y un índice único funcional.
//   * Backfill determinista desde la parte local del email para las cuentas
//     existentes (la migración nunca queda bloqueada por datos previos).
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "ALTER TABLE public.users RENAME COLUMN name TO username",
        )
        .await?;

        // Deriva un alias válido de la parte local del email, colapsa puntos
        // repetidos y resuelve colisiones con un sufijo determinista.
        exec(
            manager,
            r"WITH derived AS (
                SELECT id, lower(split_part(email, '@', 1)) AS local_part
                FROM public.users
            ), sanitized AS (
                SELECT id,
                       regexp_replace(local_part, '[^a-z0-9._]', '', 'g') AS candidate
                FROM derived
            ), normalized AS (
                SELECT id,
                       trim(both '.' from regexp_replace(candidate, '\.{2,}', '.', 'g')) AS candidate
                FROM sanitized
            ), prefixed AS (
                SELECT id,
                       trim(both '.' from left(
                           trim(both '.' from CASE
                               WHEN candidate ~ '^[a-z]' AND length(candidate) >= 3 THEN candidate
                               WHEN length(candidate) >= 3 THEN 'u' || candidate
                               ELSE 'user' || candidate
                           END),
                           26
                       )) AS prefix
                FROM normalized
            ), numbered AS (
                SELECT id,
                       CASE WHEN prefix = '' THEN 'user' ELSE prefix END AS prefix,
                       row_number() OVER (PARTITION BY prefix ORDER BY id) AS rn
                FROM prefixed
            )
            UPDATE public.users AS u
            SET username = CASE
                WHEN n.rn = 1 THEN n.prefix
                ELSE left(n.prefix, 26) || '_' || n.rn::text
            END
            FROM numbered AS n
            WHERE u.id = n.id",
        )
        .await?;

        exec(
            manager,
            "ALTER TABLE public.users ALTER COLUMN username TYPE varchar(32)",
        )
        .await?;

        exec(
            manager,
            "ALTER TABLE public.users
                ADD CONSTRAINT chk_users_username_format
                CHECK (
                    username ~ '^[a-z][a-z0-9._]{2,31}$'
                    AND username NOT LIKE '%..%'
                    AND username NOT LIKE '%.'
                )",
        )
        .await?;

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_users_username_lower
                ON public.users (LOWER(username))",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_users_username_lower",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.users DROP CONSTRAINT IF EXISTS chk_users_username_format",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.users ALTER COLUMN username TYPE varchar(100)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.users RENAME COLUMN username TO name",
        )
        .await?;
        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
