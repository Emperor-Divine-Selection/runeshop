use std::sync::Arc;

use media::MediaStore;
use sea_orm::DatabaseConnection;

/// catalog 的共享状态。
pub struct CatalogState {
    pub db: DatabaseConnection,
    pub media: Arc<MediaStore>,
}
