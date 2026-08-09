use sea_orm_migration::{prelude::*, sea_orm::ConnectionTrait};

// Reglas del sistema educativo venezolano aplicadas al calendario académico.
// Rationale: docs/decisions/0007-academic-calendar-venezuelan-rules.md.
//
// Cambios:
//   * Enum `academic_stage` se reduce a los valores oficiales VE:
//     preschool (Preescolar), primary (Primaria), high_school (Bachillerato).
//   * Enum `grading_scale_type` se renombra:
//       quantitative_0_20      -> quantitative_1_20          (escala oficial 1-20)
//       qualitative_letters    -> qualitative_letters_a_e    (escala oficial A-E)
//     y se añade:
//       qualitative_descriptive_ebra                         (práctica E/B/R/A)
//   * `academic_terms.term_number` se restringe a 1..=3 (siempre 3 lapsos).
//   * `academic_terms.is_default` distingue los 3 lapsos auto-creados de los
//     creados por override manual.
//   * `academic_levels` se reescala: unique pasa de (level_number) a
//     (stage, level_number); se añaden `is_active` (para override institucional)
//     y `stage_order` (orden pedagógico de las etapas).
//   * TRUNCATE CASCADE de las tablas `academic_calendar` y dependientes — la app
//     está en desarrollo y la migración inicial se acepta destructiva
//     (ver ADR-0007).
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ─────────────────────────────────────────────────────────────────
        // 1. Vaciar las tablas del feature y sus dependientes. La app está
        //    en desarrollo y la decisión documentada (ADR-0007) acepta el
        //    wipe como punto de partida limpio para las reglas VE.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "TRUNCATE TABLE
                student_evaluation_grades,
                term_subject_results,
                evaluations,
                schedule_slots,
                courses,
                academic_terms,
                school_years,
                academic_levels
            CASCADE",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // 2. Recrear el enum `academic_stage` con los 3 valores oficiales VE.
        //    PostgreSQL no permite DROP VALUE; renombramos y recreamos.
        //    El DEFAULT de la columna se elimina temporalmente porque el cast
        //    del DEFAULT al nuevo tipo falla cuando los labels cambian.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "ALTER TYPE public.academic_stage RENAME TO academic_stage_old",
        )
        .await?;
        exec(
            manager,
            "CREATE TYPE public.academic_stage AS ENUM (
                'preschool', 'primary', 'high_school'
            )",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels ALTER COLUMN stage DROP DEFAULT",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ALTER COLUMN stage TYPE public.academic_stage
                USING (stage::text::public.academic_stage)",
        )
        .await?;
        exec(manager, "DROP TYPE public.academic_stage_old").await?;

        // ─────────────────────────────────────────────────────────────────
        // 3. Recrear el enum `grading_scale_type` con los 3 valores
        //    canónicos (2 oficiales + 1 práctica). Mismo cuidado con los
        //    DEFAULT de `academic_levels.default_grading_scale` y
        //    `subjects.default_grading_scale`.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "ALTER TYPE public.grading_scale_type RENAME TO grading_scale_type_old",
        )
        .await?;
        exec(
            manager,
            "CREATE TYPE public.grading_scale_type AS ENUM (
                'quantitative_1_20',
                'qualitative_letters_a_e',
                'qualitative_descriptive_ebra'
            )",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ALTER COLUMN default_grading_scale DROP DEFAULT",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ALTER COLUMN default_grading_scale TYPE public.grading_scale_type
                USING (default_grading_scale::text::public.grading_scale_type)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.subjects
                ALTER COLUMN default_grading_scale DROP DEFAULT",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.subjects
                ALTER COLUMN default_grading_scale TYPE public.grading_scale_type
                USING (default_grading_scale::text::public.grading_scale_type)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.course_subjects
                ALTER COLUMN grading_scale DROP DEFAULT",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.course_subjects
                ALTER COLUMN grading_scale TYPE public.grading_scale_type
                USING (grading_scale::text::public.grading_scale_type)",
        )
        .await?;
        exec(manager, "DROP TYPE public.grading_scale_type_old").await?;

        // ─────────────────────────────────────────────────────────────────
        // 4. Restructurar `academic_levels`:
        //    * UNIQUE pasa a (stage, level_number) — permite tener 3 niveles
        //      con `level_number = 1`, uno por etapa.
        //    * Nuevas columnas `is_active` (override institucional) y
        //      `stage_order` (orden pedagógico: 1 Preescolar, 2 Primaria,
        //      3 Bachillerato).
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                DROP CONSTRAINT academic_levels_level_number_key",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ADD CONSTRAINT ux_academic_levels_stage_level
                UNIQUE (stage, level_number)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ADD COLUMN is_active boolean NOT NULL DEFAULT true",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ADD COLUMN stage_order smallint NOT NULL DEFAULT 1",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // 5. Restringir `academic_terms.term_number` a 1..=3 (siempre 3
        //    lapsos oficiales VE) y marcar la columna nueva `is_default`.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "ALTER TABLE public.academic_terms
                DROP CONSTRAINT chk_academic_terms_number",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_terms
                ADD CONSTRAINT chk_academic_terms_number
                CHECK (term_number BETWEEN 1 AND 3)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_terms
                ADD COLUMN is_default boolean NOT NULL DEFAULT false",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // 6. Seed canónico de niveles académicos — 14 filas:
        //    3 Preescolar (I/II/III), 6 Primaria (1°-6°), 5 Bachillerato (1°-5°).
        //    IDs UUID deterministas para que tests y referencias sean estables.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "INSERT INTO public.academic_levels
                (id, level_number, name, stage, default_grading_scale, stage_order, is_active)
            VALUES
                -- Preescolar
                ('10000000-0000-0000-0000-000000000001', 1, 'Preescolar I',
                 'preschool', 'qualitative_letters_a_e', 1, true),
                ('10000000-0000-0000-0000-000000000002', 2, 'Preescolar II',
                 'preschool', 'qualitative_letters_a_e', 1, true),
                ('10000000-0000-0000-0000-000000000003', 3, 'Preescolar III',
                 'preschool', 'qualitative_letters_a_e', 1, true),
                -- Primaria
                ('10000000-0000-0000-0000-000000000101', 1, '1° grado',
                 'primary', 'qualitative_letters_a_e', 2, true),
                ('10000000-0000-0000-0000-000000000102', 2, '2° grado',
                 'primary', 'qualitative_letters_a_e', 2, true),
                ('10000000-0000-0000-0000-000000000103', 3, '3° grado',
                 'primary', 'qualitative_letters_a_e', 2, true),
                ('10000000-0000-0000-0000-000000000104', 4, '4° grado',
                 'primary', 'qualitative_letters_a_e', 2, true),
                ('10000000-0000-0000-0000-000000000105', 5, '5° grado',
                 'primary', 'qualitative_letters_a_e', 2, true),
                ('10000000-0000-0000-0000-000000000106', 6, '6° grado',
                 'primary', 'qualitative_letters_a_e', 2, true),
                -- Bachillerato (5 años por defecto — Media General)
                ('10000000-0000-0000-0000-000000000201', 1, '1° año',
                 'high_school', 'quantitative_1_20', 3, true),
                ('10000000-0000-0000-0000-000000000202', 2, '2° año',
                 'high_school', 'quantitative_1_20', 3, true),
                ('10000000-0000-0000-0000-000000000203', 3, '3° año',
                 'high_school', 'quantitative_1_20', 3, true),
                ('10000000-0000-0000-0000-000000000204', 4, '4° año',
                 'high_school', 'quantitative_1_20', 3, true),
                ('10000000-0000-0000-0000-000000000205', 5, '5° año',
                 'high_school', 'quantitative_1_20', 3, true)",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // El downgrade revierte a los enums originales y restaura los
        // constraints previos; los datos insertados por el seed se eliminan
        // porque academic_levels queda vacía tras el truncate.

        // Quitar columnas nuevas y restaurar unique original
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                DROP COLUMN is_active",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                DROP COLUMN stage_order",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                DROP CONSTRAINT ux_academic_levels_stage_level",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ADD CONSTRAINT academic_levels_level_number_key UNIQUE (level_number)",
        )
        .await?;

        // Quitar is_default y restaurar check 1..=6
        exec(
            manager,
            "ALTER TABLE public.academic_terms
                DROP COLUMN is_default",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_terms
                DROP CONSTRAINT chk_academic_terms_number",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_terms
                ADD CONSTRAINT chk_academic_terms_number
                CHECK (term_number BETWEEN 1 AND 6)",
        )
        .await?;

        // Restaurar enum grading_scale_type
        exec(
            manager,
            "ALTER TYPE public.grading_scale_type RENAME TO grading_scale_type_new",
        )
        .await?;
        exec(
            manager,
            "CREATE TYPE public.grading_scale_type AS ENUM (
                'quantitative_0_20', 'qualitative_letters'
            )",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ALTER COLUMN default_grading_scale TYPE public.grading_scale_type
                USING (default_grading_scale::text::public.grading_scale_type)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.subjects
                ALTER COLUMN default_grading_scale TYPE public.grading_scale_type
                USING (default_grading_scale::text::public.grading_scale_type)",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.course_subjects
                ALTER COLUMN grading_scale TYPE public.grading_scale_type
                USING (grading_scale::text::public.grading_scale_type)",
        )
        .await?;
        exec(
            manager,
            "DROP TYPE public.grading_scale_type_new",
        )
        .await?;

        // Restaurar enum academic_stage
        exec(
            manager,
            "ALTER TYPE public.academic_stage RENAME TO academic_stage_new",
        )
        .await?;
        exec(
            manager,
            "CREATE TYPE public.academic_stage AS ENUM (
                'primary', 'middle_general', 'high_school', 'other'
            )",
        )
        .await?;
        exec(
            manager,
            "ALTER TABLE public.academic_levels
                ALTER COLUMN stage TYPE public.academic_stage
                USING (stage::text::public.academic_stage)",
        )
        .await?;
        exec(
            manager,
            "DROP TYPE public.academic_stage_new",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
