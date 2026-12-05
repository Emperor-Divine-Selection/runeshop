use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::Json;
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use uuid::Uuid;

use crate::model::outbox_events::{ActiveModel, Column, Model};
use crate::model::prelude::OutboxEvents;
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

pub async fn list_unpublished<C: ConnectionTrait>(
    db: &C,
    limit: u64,
) -> Result<Vec<Model>, StoreError> {
    Ok(OutboxEvents::find()
        .filter(Column::PublishedAt.is_null())
        .order_by_asc(Column::Id)
        .limit(limit)
        .all(db)
        .await?)
}

pub async fn mark_published<C: ConnectionTrait>(db: &C, ids: &[i64]) -> Result<(), StoreError> {
    if ids.is_empty() {
        return Ok(());
    }

    OutboxEvents::update_many()
        .col_expr(Column::PublishedAt, Expr::current_timestamp())
        .filter(Column::Id.is_in(ids.iter().copied()))
        .exec(db)
        .await?;

    Ok(())
}
