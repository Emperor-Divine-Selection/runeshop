pub use sea_orm_migration::prelude::*;

pub struct Migrator;

mod m20261113_140503_create_table_customers;
mod m20261121_130000_create_table_merchant_applications;
mod m20261122_045003_create_table_shops;
mod m20261122_090000_add_uq_pending_shop_name;
mod m20261122_100000_create_table_merchant_roles;
mod m20261122_110000_create_table_merchants;
mod m20261126_120000_create_table_operator_auth;
mod m20261202_090000_add_nickname_to_accounts;
mod m20261202_100000_create_table_login_audits;
mod m20261203_090000_add_avatar_key_to_accounts;
mod m20261205_120000_create_updated_at_function;
mod m20261205_130000_create_customers_updated_at_trigger;
mod m20261205_140000_create_remaining_updated_at_triggers;
mod m20261205_150000_create_outbox_events;
mod m20261206_120000_add_profile_to_shops;
mod m20261206_130000_rename_role_code_and_reviewer;
mod m20261206_150000_create_permissions;
mod m20261206_160000_add_shop_roles;
mod m20261206_170000_create_audit_logs;
mod m20261206_180000_add_must_change_password;
mod m20261206_190000_add_operator_product_permissions;
mod m20261206_200000_add_operator_merchant_status_permissions;
mod m20261208_100000_add_login_audit_outcome;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261113_140503_create_table_customers::Migration),
            Box::new(m20261121_130000_create_table_merchant_applications::Migration),
            Box::new(m20261122_090000_add_uq_pending_shop_name::Migration),
            Box::new(m20261122_045003_create_table_shops::Migration),
            Box::new(m20261122_100000_create_table_merchant_roles::Migration),
            Box::new(m20261122_110000_create_table_merchants::Migration),
            Box::new(m20261126_120000_create_table_operator_auth::Migration),
            Box::new(m20261202_090000_add_nickname_to_accounts::Migration),
            Box::new(m20261202_100000_create_table_login_audits::Migration),
            Box::new(m20261203_090000_add_avatar_key_to_accounts::Migration),
            Box::new(m20261205_120000_create_updated_at_function::Migration),
            Box::new(m20261205_130000_create_customers_updated_at_trigger::Migration),
            Box::new(m20261205_140000_create_remaining_updated_at_triggers::Migration),
            Box::new(m20261205_150000_create_outbox_events::Migration),
            Box::new(m20261206_120000_add_profile_to_shops::Migration),
            Box::new(m20261206_130000_rename_role_code_and_reviewer::Migration),
            Box::new(m20261206_150000_create_permissions::Migration),
            Box::new(m20261206_160000_add_shop_roles::Migration),
            Box::new(m20261206_170000_create_audit_logs::Migration),
            Box::new(m20261206_180000_add_must_change_password::Migration),
            Box::new(m20261206_190000_add_operator_product_permissions::Migration),
            Box::new(m20261206_200000_add_operator_merchant_status_permissions::Migration),
            Box::new(m20261208_100000_add_login_audit_outcome::Migration),
        ]
    }
}
