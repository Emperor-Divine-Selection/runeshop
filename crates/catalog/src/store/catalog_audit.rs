use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::Json;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::catalog_audit_logs::{ActiveModel, Column, Entity, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewCatalogAuditLog {
    pub id: Uuid,
    pub actor_id: Uuid,
    pub action: String,
    pub target_type: String,
    pub target_id: Uuid,
    pub detail: Json,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

pub async fn create<C: ConnectionTrait>(
    db: &C,
    data: NewCatalogAuditLog,
) -> Result<(), StoreError> {
    ActiveModel {
        id: Set(data.id),
        actor_id: Set(data.actor_id),
        action: Set(data.action),
        target_type: Set(data.target_type),
        target_id: Set(data.target_id),
        detail: Set(data.detail),
        ip: Set(data.ip),
        user_agent: Set(data.user_agent),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(())
}

pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    action: Option<String>,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let mut query = Entity::find();
    if let Some(action) = action.filter(|value| !value.is_empty()) {
        query = query.filter(Column::Action.eq(action));
    }

    let total = query.clone().count(db).await?;
    let items = query
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .offset((page - 1) * page_size)
        .limit(page_size)
        .all(db)
        .await?;

    Ok((items, total))
}
