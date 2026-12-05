use sea_orm::ActiveValue::Set;
use sea_orm::{ActiveModelTrait, ConnectionTrait};
use uuid::Uuid;

use crate::model::products::{ActiveModel, Model};
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewProduct {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub category_id: Uuid,
    pub brand_id: Option<Uuid>,
    pub name: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub status: ProductStatus,
}

/// 插入一行商品；时间字段交给数据库默认值。
pub async fn create<C: ConnectionTrait>(db: &C, data: NewProduct) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        shop_id: Set(data.shop_id),
        category_id: Set(data.category_id),
        brand_id: Set(data.brand_id),
        name: Set(data.name),
        subtitle: Set(data.subtitle),
        description: Set(data.description),
        status: Set(data.status),
        ..Default::default()
    }
    .insert(db)
    .await?)
}
