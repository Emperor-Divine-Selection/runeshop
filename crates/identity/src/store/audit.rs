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
    pub action: Option<String>,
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
    if let Some(action) = filter.action.filter(|value| !value.is_empty()) {
        query = query.filter(Column::Action.eq(action));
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
