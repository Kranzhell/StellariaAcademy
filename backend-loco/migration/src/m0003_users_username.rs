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
        // repetidos y resuelve colisiones consultando los valores ya asignados
        // (incluye las filas aún no procesadas para no chocar con su nombre
        // anterior). El resultado es determinista y único.
        exec(
            manager,
            r"DO $$
            DECLARE
                r RECORD;
                base text;
                candidate text;
                suffix integer;
            BEGIN
                FOR r IN
                    SELECT id, lower(split_part(email, '@', 1)) AS local_part
                    FROM public.users
                    ORDER BY id
                LOOP
                    base := regexp_replace(r.local_part, '[^a-z0-9._]', '', 'g');
                    base := regexp_replace(base, '\.{2,}', '.', 'g');
                    base := trim(both '.' from base);

                    IF base !~ '^[a-z]' OR length(base) < 3 THEN
                        base := 'user' || base;
                    END IF;

                    base := trim(both '.' from left(base, 26));
                    IF length(base) < 3 THEN
                        base := 'user';
                    END IF;

                    candidate := base;
                    suffix := 2;

                    WHILE EXISTS (
                        SELECT 1
                        FROM public.users AS other
                        WHERE other.id <> r.id
                          AND lower(other.username) = lower(candidate)
                    ) LOOP
                        candidate := left(base, 30 - length(suffix::text)) || '_' || suffix::text;
                        suffix := suffix + 1;
                    END LOOP;

                    UPDATE public.users SET username = candidate WHERE id = r.id;
                END LOOP;
            END $$;",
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
