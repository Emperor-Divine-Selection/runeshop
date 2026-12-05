use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::Json;
use sea_orm::{ActiveModelTrait, ConnectionTrait};
use uuid::Uuid;

use crate::model::outbox_events::ActiveModel;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewEvent {
    pub event_id: Uuid,
    pub event_type: String,
    pub aggregate_id: Uuid,
    pub payload: Json,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewEvent) -> Result<(), StoreError> {
    ActiveModel {
        event_id: Set(data.event_id),
        event_type: Set(data.event_type),
        aggregate_id: Set(data.aggregate_id),
        payload: Set(data.payload),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(())
}
