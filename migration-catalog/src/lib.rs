pub use sea_orm_migration::prelude::*;

pub struct Migrator;

mod m20261204_150000_create_table_products;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(m20261204_150000_create_table_products::Migration)]
    }
}
