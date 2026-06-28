pub use sea_orm_migration::prelude::*;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260531_220000_create_schema::Migration),
            Box::new(m20260628_100000_add_integrity_and_index_constraints::Migration),
        ]
    }
}

mod m20260531_220000_create_schema;
mod m20260628_100000_add_integrity_and_index_constraints;
