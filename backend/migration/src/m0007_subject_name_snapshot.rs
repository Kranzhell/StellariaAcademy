use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

/// `m0007_subject_name_snapshot` — Opción B (ADR-0026): congela el nombre de
/// la materia en cada `course_subject` de los años ya cerrados, de modo que un
/// renombrado posterior del catálogo no reescriba la historia de boletines,
/// planillas y auditoría.
///
/// La columna queda nullable: mientras el año está `planned` o `active` se lee
/// `subjects.name`; el cierre del año la fija en la misma transacción. Los
/// cursos clonados a un año `planned` nacen con `NULL` y toman el catálogo
/// vigente hasta que ese año se cierre.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "ALTER TABLE public.course_subjects
                ADD COLUMN subject_name_snapshot TEXT NULL",
        )
        .await?;

        // Backfill de los años ya cerrados: se toma el nombre actual del
        // catálogo, que es el último conocido antes de este despliegue.
        exec(
            manager,
            "UPDATE public.course_subjects
                SET subject_name_snapshot = s.name
                FROM public.courses c,
                     public.school_years sy,
                     public.subjects s
                WHERE public.course_subjects.course_id = c.id
                  AND c.school_year_id = sy.id
                  AND public.course_subjects.subject_id = s.id
                  AND sy.status = 'closed'
                  AND public.course_subjects.subject_name_snapshot IS NULL",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "ALTER TABLE public.course_subjects DROP COLUMN subject_name_snapshot",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
