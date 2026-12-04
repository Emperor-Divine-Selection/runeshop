use sea_orm::ActiveValue::Set;
use sea_orm::{ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::prelude::Products;
use crate::model::products::{ActiveModel, Column, Model};
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewProduct {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub cover_image_key: Option<String>,
    pub status: ProductStatus,
}

/// 插入一行商品；时间字段交给数据库默认值。
pub async fn create<C: ConnectionTrait>(db: &C, data: NewProduct) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        shop_id: Set(data.shop_id),
        name: Set(data.name),
        description: Set(data.description),
        cover_image_key: Set(data.cover_image_key),
        status: Set(data.status),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// 同一个店铺里按名字查商品，用来给用户友好提示。
pub async fn find_by_shop_and_name<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Products::find()
        .filter(Column::ShopId.eq(shop_id))
        .filter(Column::Name.eq(name))
        .one(db)
        .await?)
}
