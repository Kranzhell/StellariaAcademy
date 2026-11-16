use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

/// `m0004_course_team_and_subject_stages` — Etapa 8: etapas de materia en
/// columnas, equipo de aula por curso e integridad de la Regla A en PostgreSQL.
///
/// Contexto y decisiones (ver docs/decisions/0012-*.md):
///   * `subjects` deja de codificar el alcance en `code`: las etapas pasan a
///     `applies_to_preschool` / `applies_to_primary` y el código queda como
///     mnemónico limpio. El backfill deriva los flags de los sufijos `.PRE` /
///     `.PRI`, marca las materias globales sin token como `true/true` y las
///     exclusivas de Bachillerato (`BAC*`) como `false/false` (inertes hasta
///     que esa etapa se reactive).
///   * `academic_levels` apaga Bachillerato **en la base**, de modo que el
///     servicio deja de normalizar `is_active` en memoria.
///   * `courses` gana el equipo de aula (`assistant_teacher_id`,
///     `substitute_teacher_id`). Ninguno de los dos crea filas en
///     `teacher_assignments`: son roles de acompañamiento sin acceso a notas.
///   * La exclusividad docente por año se blinda con índices únicos parciales
///     por columna (guía, auxiliar, suplente). La exclusividad cruzada entre
///     roles y con especialista sigue siendo transaccional en el servicio.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ── subjects: etapas en columnas ──────────────────────────────────
        exec(
            manager,
            "ALTER TABLE public.subjects
                ADD COLUMN applies_to_preschool boolean NOT NULL DEFAULT false,
                ADD COLUMN applies_to_primary boolean NOT NULL DEFAULT true",
        )
        .await?;

        // Filas con tokens explícitos: el alcance sale del código.
        exec(
            manager,
            r"UPDATE public.subjects
            SET applies_to_preschool = code ~ '(^|\.)PRE(\.|$)',
                applies_to_primary   = code ~ '(^|\.)PRI(\.|$)'
            WHERE code IS NOT NULL
              AND (code ~ '(^|\.)PRE(\.|$)' OR code ~ '(^|\.)PRI(\.|$)')",
        )
        .await?;

        // Sin tokens PRE/PRI: un código limpio o ausente era global (ambas
        // etapas); un código solo BAC es inerte mientras Bachillerato siga
        // apagado.
        exec(
            manager,
            r"UPDATE public.subjects
            SET applies_to_preschool = (code IS NULL OR code !~ '(^|\.)BAC'),
                applies_to_primary   = (code IS NULL OR code !~ '(^|\.)BAC')
            WHERE code IS NULL
               OR NOT (code ~ '(^|\.)PRE(\.|$)' OR code ~ '(^|\.)PRI(\.|$)')",
        )
        .await?;

        // Limpia `code` a su mnemónico y resuelve colisiones con sufijo
        // numérico determinista (mismo criterio que `available_code`).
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
                    SELECT id, split_part(code, '.', 1) AS base
                    FROM public.subjects
                    WHERE deleted_at IS NULL AND code LIKE '%.%'
                    ORDER BY created_at, id
                LOOP
                    base := upper(trim(r.base));
                    IF base = '' THEN
                        base := 'SUB';
                    END IF;

                    candidate := base;
                    suffix := 2;

                    WHILE EXISTS (
                        SELECT 1
                        FROM public.subjects AS other
                        WHERE other.deleted_at IS NULL
                          AND other.id <> r.id
                          AND other.code = candidate
                    ) LOOP
                        candidate := base || suffix::text;
                        suffix := suffix + 1;
                    END LOOP;

                    UPDATE public.subjects SET code = candidate WHERE id = r.id;
                END LOOP;
            END $$;",
        )
        .await?;

        // ── academic_levels: Bachillerato apagado en la base ─────────────
        exec(
            manager,
            "UPDATE public.academic_levels
            SET is_active = false, updated_at = now()
            WHERE stage = 'high_school' AND is_active",
        )
        .await?;

        // ── courses: equipo de aula ───────────────────────────────────────
        exec(
            manager,
            "ALTER TABLE public.courses
                ADD COLUMN assistant_teacher_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT,
                ADD COLUMN substitute_teacher_id uuid
                    REFERENCES public.employees(id) ON DELETE RESTRICT",
        )
        .await?;

        // Los índices únicos fallarían si un docente ya repite rol en el año.
        // Se conserva la asignación más antigua y se libera el resto; el
        // servicio ya no habría permitido esos duplicados.
        for column in [
            "homeroom_teacher_id",
            "assistant_teacher_id",
            "substitute_teacher_id",
        ] {
            exec(
                manager,
                &format!(
                    "WITH ranked AS (
                        SELECT id, row_number() OVER (
                            PARTITION BY school_year_id, {column}
                            ORDER BY created_at, id
                        ) AS rn
                        FROM public.courses
                        WHERE deleted_at IS NULL AND {column} IS NOT NULL
                    )
                    UPDATE public.courses AS course
                    SET {column} = NULL, updated_at = now()
                    FROM ranked
                    WHERE course.id = ranked.id AND ranked.rn > 1"
                ),
            )
            .await?;
        }

        exec(
            manager,
            "CREATE UNIQUE INDEX ux_courses_one_homeroom_per_year
                ON public.courses (school_year_id, homeroom_teacher_id)
                WHERE deleted_at IS NULL AND homeroom_teacher_id IS NOT NULL",
        )
        .await?;
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_courses_one_assistant_per_year
                ON public.courses (school_year_id, assistant_teacher_id)
                WHERE deleted_at IS NULL AND assistant_teacher_id IS NOT NULL",
        )
        .await?;
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_courses_one_substitute_per_year
                ON public.courses (school_year_id, substitute_teacher_id)
                WHERE deleted_at IS NULL AND substitute_teacher_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX ix_courses_assistant_teacher
                ON public.courses (assistant_teacher_id)
                WHERE assistant_teacher_id IS NOT NULL AND deleted_at IS NULL",
        )
        .await?;
        exec(
            manager,
            "CREATE INDEX ix_courses_substitute_teacher
                ON public.courses (substitute_teacher_id)
                WHERE substitute_teacher_id IS NOT NULL AND deleted_at IS NULL",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_courses_one_substitute_per_year",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_courses_one_assistant_per_year",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_courses_one_homeroom_per_year",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_courses_substitute_teacher",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_courses_assistant_teacher",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.courses
                DROP COLUMN IF EXISTS substitute_teacher_id,
                DROP COLUMN IF EXISTS assistant_teacher_id",
        )
        .await?;

        // La limpieza de `code` no es reversible; el down solo retira las
        // columnas de etapa y restaura el estado previo de los niveles.
        exec(
            manager,
            "ALTER TABLE public.subjects
                DROP COLUMN IF EXISTS applies_to_primary,
                DROP COLUMN IF EXISTS applies_to_preschool",
        )
        .await?;
        exec(
            manager,
            "UPDATE public.academic_levels
            SET is_active = true, updated_at = now()
            WHERE stage = 'high_school'",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
