use chrono::{DateTime, FixedOffset};
use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::Json;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::audit_logs::{ActiveModel, Column, Entity, Model};
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewAuditLog {
    pub id: Uuid,
    pub scope: PermissionScope,
    pub shop_id: Option<Uuid>,
    pub actor_id: Uuid,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<Uuid>,
    pub detail: Json,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewAuditLog) -> Result<(), StoreError> {
    ActiveModel {
        id: Set(data.id),
        scope: Set(data.scope),
        shop_id: Set(data.shop_id),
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

#[derive(Debug)]
pub struct AuditFilter {
    pub scope: PermissionScope,
    pub shop_id: Option<Uuid>,
    pub actor_id: Option<Uuid>,
    pub action: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<Uuid>,
    pub from: Option<DateTime<FixedOffset>>,
    pub to: Option<DateTime<FixedOffset>>,
    pub page: u64,
    pub page_size: u64,
}

pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    filter: AuditFilter,
) -> Result<(Vec<Model>, u64), StoreError> {
    let mut query = Entity::find().filter(Column::Scope.eq(filter.scope));

    if let Some(shop_id) = filter.shop_id {
        query = query.filter(Column::ShopId.eq(shop_id));
    }
    if let Some(actor_id) = filter.actor_id {
        query = query.filter(Column::ActorId.eq(actor_id));
    }
    if let Some(action) = filter.action.filter(|value| !value.is_empty()) {
        query = query.filter(Column::Action.eq(action));
    }
    if let Some(target_type) = filter.target_type.filter(|value| !value.is_empty()) {
        query = query.filter(Column::TargetType.eq(target_type));
    }
    if let Some(target_id) = filter.target_id {
        query = query.filter(Column::TargetId.eq(target_id));
    }
    if let Some(from) = filter.from {
        query = query.filter(Column::CreatedAt.gte(from));
    }
    if let Some(to) = filter.to {
        query = query.filter(Column::CreatedAt.lte(to));
    }

    let total = query.clone().count(db).await?;
    let items = query
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .offset((filter.page - 1) * filter.page_size)
        .limit(filter.page_size)
        .all(db)
        .await?;

    Ok((items, total))
}
