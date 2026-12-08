pub use sea_orm_migration::prelude::*;

pub struct Migrator;

mod m20261204_160000_create_updated_at_function;
mod m20261204_160100_create_categories;
mod m20261204_160200_create_brands;
mod m20261204_160300_create_products;
mod m20261204_160400_create_product_images;
mod m20261204_160500_create_spec_groups;
mod m20261204_160600_create_spec_values;
mod m20261204_160700_create_product_skus;
mod m20261204_160800_create_sku_spec_values;
mod m20261204_160900_create_attribute_definitions;
mod m20261204_161000_create_attribute_options;
mod m20261204_161100_create_product_attribute_values;
mod m20261206_090000_create_shop_visibility;
mod m20261206_100000_categories_name_ci;
mod m20261206_110000_add_archived_at_to_products;
mod m20261206_130000_rename_spec_value_group;
mod m20261206_140000_add_product_list_indexes;
mod m20261206_190000_add_product_moderation;
mod m20261206_210000_create_catalog_audit_logs;
mod m20261208_090000_create_media_uploads;
mod m20261208_110000_add_product_image_size;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261204_160000_create_updated_at_function::Migration),
            Box::new(m20261204_160100_create_categories::Migration),
            Box::new(m20261204_160200_create_brands::Migration),
            Box::new(m20261204_160300_create_products::Migration),
            Box::new(m20261204_160400_create_product_images::Migration),
            Box::new(m20261204_160500_create_spec_groups::Migration),
            Box::new(m20261204_160600_create_spec_values::Migration),
            Box::new(m20261204_160700_create_product_skus::Migration),
            Box::new(m20261204_160800_create_sku_spec_values::Migration),
            Box::new(m20261204_160900_create_attribute_definitions::Migration),
            Box::new(m20261204_161000_create_attribute_options::Migration),
            Box::new(m20261204_161100_create_product_attribute_values::Migration),
            Box::new(m20261206_090000_create_shop_visibility::Migration),
            Box::new(m20261206_100000_categories_name_ci::Migration),
            Box::new(m20261206_110000_add_archived_at_to_products::Migration),
            Box::new(m20261206_130000_rename_spec_value_group::Migration),
            Box::new(m20261206_140000_add_product_list_indexes::Migration),
            Box::new(m20261206_190000_add_product_moderation::Migration),
            Box::new(m20261206_210000_create_catalog_audit_logs::Migration),
            Box::new(m20261208_090000_create_media_uploads::Migration),
            Box::new(m20261208_110000_add_product_image_size::Migration),
        ]
    }
}
