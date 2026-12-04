use sea_orm::DatabaseConnection;

/// catalog 的共享状态。
pub struct CatalogState {
    pub db: DatabaseConnection,
}
