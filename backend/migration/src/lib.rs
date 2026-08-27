pub use sea_orm_migration::prelude::*;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260531_220000_create_schema::Migration),
            Box::new(m20260628_100000_add_integrity_and_index_constraints::Migration),
            Box::new(m20260630_120000_relax_grades_void_constraint::Migration),
            Box::new(m20260808_120000_venezuelan_academic_calendar::Migration),
            Box::new(m20260812_032213_add_created_at_pagination_indexes::Migration),
            Box::new(m20260827_022043_drop_citext_and_pgcrypto::Migration),
        ]
    }
}

mod m20260531_220000_create_schema;
mod m20260628_100000_add_integrity_and_index_constraints;
mod m20260630_120000_relax_grades_void_constraint;
mod m20260808_120000_venezuelan_academic_calendar;
mod m20260812_032213_add_created_at_pagination_indexes;
mod m20260827_022043_drop_citext_and_pgcrypto;
