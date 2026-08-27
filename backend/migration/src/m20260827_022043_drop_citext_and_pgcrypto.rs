use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &str {
        "m20260827_022043_drop_citext_and_pgcrypto"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 1. Change people.email from citext to text
        exec(
            manager,
            "ALTER TABLE public.people ALTER COLUMN email TYPE text USING email::text",
        )
        .await?;

        // 2. Change users.email from citext to text (keeps NOT NULL; UNIQUE moved to functional index)
        exec(
            manager,
            "ALTER TABLE public.users ALTER COLUMN email TYPE text USING email::text",
        )
        .await?;

        // 3. Functional unique index for case-insensitive email uniqueness (safety net;
        //    app normalizes to lowercase on all writes)
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_users_email_lower ON public.users (LOWER(email))",
        )
        .await?;

        // 4. pgcrypto is no longer referenced — gen_random_uuid() is built-in since PG 13.
        //    We keep it installed so existing DBs are unaffected; citext is kept for
        //    the same reason (DOWN migration is reversible).

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 1. Drop functional unique index
        exec(manager, "DROP INDEX IF EXISTS public.ux_users_email_lower").await?;

        // 2. Restore users.email to citext
        exec(
            manager,
            "ALTER TABLE public.users ALTER COLUMN email TYPE citext USING email::citext",
        )
        .await?;

        // 3. Restore people.email to citext
        exec(
            manager,
            "ALTER TABLE public.people ALTER COLUMN email TYPE citext USING email::citext",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
