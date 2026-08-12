use sea_orm_migration::{prelude::*, sea_orm::ConnectionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ─────────────────────────────────────────────────────────────────
        // Índices de paginación por created_at / graded_at / calculated_at
        // ─────────────────────────────────────────────────────────────────
        // Cierra el riesgo de sqlx::query::slow statement que se disparó
        // con la query sin filtros de GET /api/v1/enrollments (Seq Scan +
        // Sort explícito sobre la tabla completa, 1.5 s con 0 filas).
        //
        // Los repositorios ya emiten el cursor (created_at, id) < ($1, $2)
        // y el ordenamiento DESC; ningún índice existente cubría la columna
        // izquierda del ORDER BY. Cada índice es parcial sobre el predicado
        // canónico de la tabla (deleted_at IS NULL o equivalente) para
        // coincidir con el patrón del schema base y mantener el índice
        // estrecho.
        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_enrollments_active_created_at_id
                ON public.enrollments (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_people_created_at_active
                ON public.people (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_employees_created_at_active
                ON public.employees (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_students_created_at_active
                ON public.students (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_guardians_created_at_active
                ON public.guardians (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_subjects_created_at_active
                ON public.subjects (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_courses_created_at_active
                ON public.courses (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_course_subjects_created_at_active
                ON public.course_subjects (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_teacher_assignments_created_at_active
                ON public.teacher_assignments (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_classrooms_created_at_active
                ON public.classrooms (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // users: no tiene deleted_at (usa status); índice pleno.
        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_users_created_at
                ON public.users (created_at DESC, id DESC)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_evaluations_created_at_active
                ON public.evaluations (created_at DESC, id DESC)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // student_evaluation_grades: la lista ordena por graded_at (no created_at).
        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_grades_graded_at_current
                ON public.student_evaluation_grades (graded_at DESC, id DESC)
                WHERE voided_at IS NULL",
        )
        .await?;

        // term_subject_results: la lista ordena por calculated_at (no created_at)
        // y filtra por cerrados nulos (resultados aún abiertos).
        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_term_subject_results_calculated_at_open
                ON public.term_subject_results (calculated_at DESC, id DESC)
                WHERE closed_at IS NULL",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_term_subject_results_calculated_at_open",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_grades_graded_at_current",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_evaluations_created_at_active",
        )
        .await?;
        exec(manager, "DROP INDEX IF EXISTS public.ix_users_created_at").await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_classrooms_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_teacher_assignments_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_course_subjects_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_courses_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_subjects_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_guardians_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_students_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_employees_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_people_created_at_active",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_enrollments_active_created_at_id",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
