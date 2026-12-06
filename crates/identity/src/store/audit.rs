use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::Json;
use sea_orm::{ActiveModelTrait, ConnectionTrait};
use uuid::Uuid;

use crate::model::audit_logs::ActiveModel;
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
