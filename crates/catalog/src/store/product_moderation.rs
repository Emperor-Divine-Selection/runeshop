use sea_orm::ActiveValue::Set;
use sea_orm::{ActiveModelTrait, ConnectionTrait};
use uuid::Uuid;

use crate::model::product_moderation_logs::ActiveModel;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewModerationLog {
    pub id: Uuid,
    pub product_id: Uuid,
    pub shop_id: Uuid,
    pub operator_id: Uuid,
    pub action: String,
    pub reason: Option<String>,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewModerationLog) -> Result<(), StoreError> {
    ActiveModel {
        id: Set(data.id),
        product_id: Set(data.product_id),
        shop_id: Set(data.shop_id),
        operator_id: Set(data.operator_id),
        action: Set(data.action),
        reason: Set(data.reason),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(())
}
