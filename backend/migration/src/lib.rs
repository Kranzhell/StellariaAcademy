#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
mod m0001_baseline_schema;
mod m0002_seed_academic_levels;
mod m0003_users_username;
mod m0004_course_team_and_subject_stages;
mod m0005_school_profile;
mod m0006_users_must_change_password;
mod m0007_subject_name_snapshot;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m0001_baseline_schema::Migration),
            Box::new(m0002_seed_academic_levels::Migration),
            Box::new(m0003_users_username::Migration),
            Box::new(m0004_course_team_and_subject_stages::Migration),
            Box::new(m0005_school_profile::Migration),
            Box::new(m0006_users_must_change_password::Migration),
            Box::new(m0007_subject_name_snapshot::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
