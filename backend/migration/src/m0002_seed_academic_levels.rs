use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

// `m0002_seed_academic_levels` — catálogo cerrado de los 15 niveles del
// sistema educativo venezolano (ver docs/reglas_de_negocio_...md §2.3).
//
//   * Preescolar:  3 niveles (1.er/2.do/3.er Nivel)  — régimen descriptivo.
//   * Primaria:    6 grados (1.er–6.to Grado)        — régimen cualitativo EBRA.
//   * Bachillerato: 6 años (1.er–6.to Año)           — régimen 1.00–20.00.
//     El 6.to Año (Media Técnica) se siembra con `is_active = false`; el
//     colegio lo activa solo si imparte ese nivel.
//
// Los UUIDs son deterministas para que las referencias en tests y seeds sean
// estables.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "INSERT INTO public.academic_levels
                (id, level_number, name, stage, grading_regime, is_active, stage_order)
            VALUES
                -- Preescolar
                ('10000000-0000-0000-0000-000000000001', 1, '1.er Nivel',
                 'preschool', 'descriptive', true, 1),
                ('10000000-0000-0000-0000-000000000002', 2, '2.do Nivel',
                 'preschool', 'descriptive', true, 1),
                ('10000000-0000-0000-0000-000000000003', 3, '3.er Nivel',
                 'preschool', 'descriptive', true, 1),
                -- Primaria
                ('10000000-0000-0000-0000-000000000101', 1, '1.er Grado',
                 'primary', 'qualitative_primary', true, 2),
                ('10000000-0000-0000-0000-000000000102', 2, '2.do Grado',
                 'primary', 'qualitative_primary', true, 2),
                ('10000000-0000-0000-0000-000000000103', 3, '3.er Grado',
                 'primary', 'qualitative_primary', true, 2),
                ('10000000-0000-0000-0000-000000000104', 4, '4.to Grado',
                 'primary', 'qualitative_primary', true, 2),
                ('10000000-0000-0000-0000-000000000105', 5, '5.to Grado',
                 'primary', 'qualitative_primary', true, 2),
                ('10000000-0000-0000-0000-000000000106', 6, '6.to Grado',
                 'primary', 'qualitative_primary', true, 2),
                -- Bachillerato (Media General / Media Técnica)
                ('10000000-0000-0000-0000-000000000201', 1, '1.er Año',
                 'high_school', 'quantitative_1_20', true, 3),
                ('10000000-0000-0000-0000-000000000202', 2, '2.do Año',
                 'high_school', 'quantitative_1_20', true, 3),
                ('10000000-0000-0000-0000-000000000203', 3, '3.er Año',
                 'high_school', 'quantitative_1_20', true, 3),
                ('10000000-0000-0000-0000-000000000204', 4, '4.to Año',
                 'high_school', 'quantitative_1_20', true, 3),
                ('10000000-0000-0000-0000-000000000205', 5, '5.to Año',
                 'high_school', 'quantitative_1_20', true, 3),
                ('10000000-0000-0000-0000-000000000206', 6, '6.to Año',
                 'high_school', 'quantitative_1_20', false, 3)",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        exec(
            manager,
            "DELETE FROM public.academic_levels
                WHERE id IN (
                    '10000000-0000-0000-0000-000000000001',
                    '10000000-0000-0000-0000-000000000002',
                    '10000000-0000-0000-0000-000000000003',
                    '10000000-0000-0000-0000-000000000101',
                    '10000000-0000-0000-0000-000000000102',
                    '10000000-0000-0000-0000-000000000103',
                    '10000000-0000-0000-0000-000000000104',
                    '10000000-0000-0000-0000-000000000105',
                    '10000000-0000-0000-0000-000000000106',
                    '10000000-0000-0000-0000-000000000201',
                    '10000000-0000-0000-0000-000000000202',
                    '10000000-0000-0000-0000-000000000203',
                    '10000000-0000-0000-0000-000000000204',
                    '10000000-0000-0000-0000-000000000205',
                    '10000000-0000-0000-0000-000000000206'
                )",
        )
        .await?;

        Ok(())
    }
}

async fn exec(manager: &SchemaManager<'_>, sql: &str) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(sql).await?;
    Ok(())
}
