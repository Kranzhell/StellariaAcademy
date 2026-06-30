use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ─────────────────────────────────────────────────────────────────
        // D15 — grades: chk_grades_void_data permite voided_by_employee_id NULL
        // ─────────────────────────────────────────────────────────────────
        // La versión original exigía que las tres columnas voided_* fueran
        // NOT NULL simultáneamente, lo que bloqueaba la anulación via DELETE
        // (que no recibe graded_by_employee_id del cliente). Se relaja para
        // exigir solo voided_at y void_reason; voided_by_employee_id queda
        // opcional y se completa con el actor del JWT en una fase posterior.
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'chk_grades_void_data'
                      AND conrelid = 'public.student_evaluation_grades'::regclass
                ) THEN
                    ALTER TABLE public.student_evaluation_grades
                        DROP CONSTRAINT chk_grades_void_data;
                END IF;

                ALTER TABLE public.student_evaluation_grades
                    ADD CONSTRAINT chk_grades_void_data CHECK (
                        (voided_at IS NULL AND void_reason IS NULL)
                        OR
                        (voided_at IS NOT NULL AND void_reason IS NOT NULL)
                    );
            END $$;
            "#,
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            r#"
            DO $$
            BEGIN
                IF EXISTS (
                    SELECT 1 FROM pg_constraint
                    WHERE conname = 'chk_grades_void_data'
                      AND conrelid = 'public.student_evaluation_grades'::regclass
                ) THEN
                    ALTER TABLE public.student_evaluation_grades
                        DROP CONSTRAINT chk_grades_void_data;
                END IF;

                ALTER TABLE public.student_evaluation_grades
                    ADD CONSTRAINT chk_grades_void_data CHECK (
                        (
                            voided_at IS NULL
                            AND voided_by_employee_id IS NULL
                            AND void_reason IS NULL
                        )
                        OR
                        (
                            voided_at IS NOT NULL
                            AND voided_by_employee_id IS NOT NULL
                            AND void_reason IS NOT NULL
                        )
                    );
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
