use sea_orm_migration::{prelude::*, sea_orm::ConnectionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ─────────────────────────────────────────────────────────────────
        // D12 — enrollments: withdrawn ⇒ withdrawal_date
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF NOT EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'chk_enrollments_withdrawal_date'
                      AND conrelid = 'public.enrollments'::regclass
                ) THEN
                    ALTER TABLE public.enrollments
                        ADD CONSTRAINT chk_enrollments_withdrawal_date
                        CHECK (status <> 'withdrawn' OR withdrawal_date IS NOT NULL);
                END IF;
            END $$;
            "#,
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // D13 — school_years: exclusión mutua is_current / is_archived
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF NOT EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'chk_school_years_not_current_and_archived'
                      AND conrelid = 'public.school_years'::regclass
                ) THEN
                    ALTER TABLE public.school_years
                        ADD CONSTRAINT chk_school_years_not_current_and_archived
                        CHECK (NOT (is_current AND is_archived));
                END IF;
            END $$;
            "#,
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // D7 — FK compuesta evaluations → teacher_assignments(id, course_subject_id)
        // Requiere UNIQUE base en teacher_assignments.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF NOT EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'ux_teacher_assignments_id_course_subject'
                      AND conrelid = 'public.teacher_assignments'::regclass
                ) THEN
                    ALTER TABLE public.teacher_assignments
                        ADD CONSTRAINT ux_teacher_assignments_id_course_subject
                        UNIQUE (id, course_subject_id);
                END IF;
            END $$;
            "#,
        )
        .await?;

        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF NOT EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'fk_evaluations_teacher_assignment_course_subject'
                      AND conrelid = 'public.evaluations'::regclass
                ) THEN
                    ALTER TABLE public.evaluations
                        ADD CONSTRAINT fk_evaluations_teacher_assignment_course_subject
                        FOREIGN KEY (teacher_assignment_id, course_subject_id)
                        REFERENCES public.teacher_assignments(id, course_subject_id)
                        ON DELETE RESTRICT;
                END IF;
            END $$;
            "#,
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // D8 — FK compuesta schedule_slots(term_id, school_year_id)
        //      → academic_terms(id, school_year_id). Requiere UNIQUE base.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF NOT EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'ux_academic_terms_id_school_year'
                      AND conrelid = 'public.academic_terms'::regclass
                ) THEN
                    ALTER TABLE public.academic_terms
                        ADD CONSTRAINT ux_academic_terms_id_school_year
                        UNIQUE (id, school_year_id);
                END IF;
            END $$;
            "#,
        )
        .await?;

        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF NOT EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'fk_schedule_term_school_year'
                      AND conrelid = 'public.schedule_slots'::regclass
                ) THEN
                    ALTER TABLE public.schedule_slots
                        ADD CONSTRAINT fk_schedule_term_school_year
                        FOREIGN KEY (term_id, school_year_id)
                        REFERENCES public.academic_terms(id, school_year_id)
                        ON DELETE RESTRICT;
                END IF;
            END $$;
            "#,
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // N2 — Índices en columnas FK sin indexar
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_student_guardians_guardian
                ON public.student_guardians (guardian_id)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_evaluations_teacher_assignment
                ON public.evaluations (teacher_assignment_id)
                WHERE deleted_at IS NULL AND teacher_assignment_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_evaluations_created_by
                ON public.evaluations (created_by_employee_id)
                WHERE deleted_at IS NULL AND created_by_employee_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_grades_course_subject
                ON public.student_evaluation_grades (course_subject_id)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_grades_graded_by
                ON public.student_evaluation_grades (graded_by_employee_id)",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_grades_voided_by
                ON public.student_evaluation_grades (voided_by_employee_id)
                WHERE voided_by_employee_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_term_subject_results_closed_by
                ON public.term_subject_results (closed_by_employee_id)
                WHERE closed_by_employee_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_schedule_term
                ON public.schedule_slots (term_id)
                WHERE deleted_at IS NULL AND term_id IS NOT NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_schedule_course_subject
                ON public.schedule_slots (course_subject_id)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_schedule_teacher_assignment
                ON public.schedule_slots (teacher_assignment_id)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // N3 — Covering indexes (INCLUDE) en caminos calientes.
        // DROP + CREATE porque Postgres no permite añadir INCLUDE a un
        // índice existente. Las uniqueness se preserva.
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_grades_current_per_enrollment_evaluation",
        )
        .await?;
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_grades_current_per_enrollment_evaluation
                ON public.student_evaluation_grades (enrollment_id, evaluation_id)
                INCLUDE (quantitative_grade, qualitative_grade, graded_at)
                WHERE voided_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_enrollments_one_current_per_student_year",
        )
        .await?;
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_enrollments_one_current_per_student_year
                ON public.enrollments (student_id, school_year_id)
                INCLUDE (course_id, enrollment_date)
                WHERE deleted_at IS NULL AND status IN ('active', 'promoted')",
        )
        .await?;

        exec(manager, "DROP INDEX IF EXISTS public.ix_people_name_active").await?;
        exec(
            manager,
            "CREATE INDEX ix_people_name_active
                ON public.people (last_names, first_names)
                INCLUDE (document_number, email)
                WHERE deleted_at IS NULL",
        )
        .await?;

        // ─────────────────────────────────────────────────────────────────
        // N7 — GIN simétrico en academic_audit_logs.before_data
        // ─────────────────────────────────────────────────────────────────
        exec(
            manager,
            "CREATE INDEX IF NOT EXISTS ix_audit_before_data_gin
                ON public.academic_audit_logs USING gin (before_data)",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // N7
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_audit_before_data_gin",
        )
        .await?;

        // N3 — restaurar índices sin INCLUDE
        exec(manager, "DROP INDEX IF EXISTS public.ix_people_name_active").await?;
        exec(
            manager,
            "CREATE INDEX ix_people_name_active
                ON public.people (last_names, first_names)
                WHERE deleted_at IS NULL",
        )
        .await?;

        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_enrollments_one_current_per_student_year",
        )
        .await?;
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_enrollments_one_current_per_student_year
                ON public.enrollments (student_id, school_year_id)
                WHERE deleted_at IS NULL AND status IN ('active', 'promoted')",
        )
        .await?;

        exec(
            manager,
            "DROP INDEX IF EXISTS public.ux_grades_current_per_enrollment_evaluation",
        )
        .await?;
        exec(
            manager,
            "CREATE UNIQUE INDEX ux_grades_current_per_enrollment_evaluation
                ON public.student_evaluation_grades (enrollment_id, evaluation_id)
                WHERE voided_at IS NULL",
        )
        .await?;

        // N2
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_schedule_teacher_assignment",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_schedule_course_subject",
        )
        .await?;
        exec(manager, "DROP INDEX IF EXISTS public.ix_schedule_term").await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_term_subject_results_closed_by",
        )
        .await?;
        exec(manager, "DROP INDEX IF EXISTS public.ix_grades_voided_by").await?;
        exec(manager, "DROP INDEX IF EXISTS public.ix_grades_graded_by").await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_grades_course_subject",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_evaluations_created_by",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_evaluations_teacher_assignment",
        )
        .await?;
        exec(
            manager,
            "DROP INDEX IF EXISTS public.ix_student_guardians_guardian",
        )
        .await?;

        // D8
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'fk_schedule_term_school_year'
                      AND conrelid = 'public.schedule_slots'::regclass
                ) THEN
                    ALTER TABLE public.schedule_slots
                        DROP CONSTRAINT fk_schedule_term_school_year;
                END IF;
            END $$;
            "#,
        )
        .await?;
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'ux_academic_terms_id_school_year'
                      AND conrelid = 'public.academic_terms'::regclass
                ) THEN
                    ALTER TABLE public.academic_terms
                        DROP CONSTRAINT ux_academic_terms_id_school_year;
                END IF;
            END $$;
            "#,
        )
        .await?;

        // D7
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'fk_evaluations_teacher_assignment_course_subject'
                      AND conrelid = 'public.evaluations'::regclass
                ) THEN
                    ALTER TABLE public.evaluations
                        DROP CONSTRAINT fk_evaluations_teacher_assignment_course_subject;
                END IF;
            END $$;
            "#,
        )
        .await?;
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'ux_teacher_assignments_id_course_subject'
                      AND conrelid = 'public.teacher_assignments'::regclass
                ) THEN
                    ALTER TABLE public.teacher_assignments
                        DROP CONSTRAINT ux_teacher_assignments_id_course_subject;
                END IF;
            END $$;
            "#,
        )
        .await?;

        // D13
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'chk_school_years_not_current_and_archived'
                      AND conrelid = 'public.school_years'::regclass
                ) THEN
                    ALTER TABLE public.school_years
                        DROP CONSTRAINT chk_school_years_not_current_and_archived;
                END IF;
            END $$;
            "#,
        )
        .await?;

        // D12
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'chk_enrollments_withdrawal_date'
                      AND conrelid = 'public.enrollments'::regclass
                ) THEN
                    ALTER TABLE public.enrollments
                        DROP CONSTRAINT chk_enrollments_withdrawal_date;
                END IF;
            END $$;
            "#,
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
