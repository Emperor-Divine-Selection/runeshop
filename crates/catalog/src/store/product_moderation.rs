use sea_orm::ActiveValue::Set;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::product_moderation_logs::{ActiveModel, Column, Entity, Model};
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

pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    product_id: Uuid,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let query = Entity::find()
        .filter(Column::ProductId.eq(product_id))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id);

    let total = query.clone().count(db).await?;
    let items = query
        .offset((page - 1) * page_size)
        .limit(page_size)
        .all(db)
        .await?;

    Ok((items, total))
}
