use std::collections::HashMap;

use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use uuid::Uuid;

use crate::model::media_uploads::{ActiveModel, Column, Entity, Model};
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewMediaUpload {
    pub id: Uuid,
    pub object_key: String,
    pub shop_id: Uuid,
    pub merchant_id: Uuid,
    pub size_bytes: i64,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewMediaUpload) -> Result<(), StoreError> {
    ActiveModel {
        id: Set(data.id),
        object_key: Set(data.object_key),
        shop_id: Set(data.shop_id),
        merchant_id: Set(data.merchant_id),
        size_bytes: Set(data.size_bytes),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(())
}

/// 某个店铺在时间窗口内已经申请过的上传字节数。
pub async fn bytes_since<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    since: DateTimeWithTimeZone,
) -> Result<i64, StoreError> {
    let total = Entity::find()
        .filter(Column::ShopId.eq(shop_id))
        .filter(Column::CreatedAt.gte(since))
        .select_only()
        .column_as(Expr::cust("COALESCE(SUM(size_bytes), 0)::bigint"), "total")
        .into_tuple::<i64>()
        .one(db)
        .await?;

    Ok(total.unwrap_or(0))
}

/// 未消费上传的字节数：配额计算时和已落库商品图相加。
pub async fn pending_bytes<C: ConnectionTrait>(db: &C, shop_id: Uuid) -> Result<i64, StoreError> {
    let total = Entity::find()
        .filter(Column::ShopId.eq(shop_id))
        .filter(Column::ConsumedAt.is_null())
        .select_only()
        .column_as(Expr::cust("COALESCE(SUM(size_bytes), 0)::bigint"), "total")
        .into_tuple::<i64>()
        .one(db)
        .await?;

    Ok(total.unwrap_or(0))
}

/// 按 object key 批量取上传大小；没查到的 key 由调用方按 0 处理。
pub async fn sizes_for_keys<C: ConnectionTrait>(
    db: &C,
    object_keys: &[String],
) -> Result<HashMap<String, i64>, StoreError> {
    if object_keys.is_empty() {
        return Ok(HashMap::new());
    }

    let rows = Entity::find()
        .filter(Column::ObjectKey.is_in(object_keys.iter().cloned()))
        .all(db)
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| (row.object_key, row.size_bytes))
        .collect())
}

/// 商品创建 / 换图成功后，把用到的 key 标记为已消费。
pub async fn consume_keys<C: ConnectionTrait>(
    db: &C,
    object_keys: &[String],
) -> Result<u64, StoreError> {
    if object_keys.is_empty() {
        return Ok(0);
    }

    let result = Entity::update_many()
        .col_expr(Column::ConsumedAt, Expr::current_timestamp())
        .filter(Column::ObjectKey.is_in(object_keys.iter().cloned()))
        .filter(Column::ConsumedAt.is_null())
        .exec(db)
        .await?;

    Ok(result.rows_affected)
}

pub async fn list_expired_unconsumed<C: ConnectionTrait>(
    db: &C,
    cutoff: DateTimeWithTimeZone,
    limit: u64,
) -> Result<Vec<Model>, StoreError> {
    Ok(Entity::find()
        .filter(Column::ConsumedAt.is_null())
        .filter(Column::CreatedAt.lt(cutoff))
        .order_by_asc(Column::CreatedAt)
        .limit(limit)
        .all(db)
        .await?)
}

pub async fn delete_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<(), StoreError> {
    Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

pub async fn delete_consumed_before<C: ConnectionTrait>(
    db: &C,
    cutoff: DateTimeWithTimeZone,
) -> Result<u64, StoreError> {
    let result = Entity::delete_many()
        .filter(Column::ConsumedAt.is_not_null())
        .filter(Column::CreatedAt.lt(cutoff))
        .exec(db)
        .await?;

    Ok(result.rows_affected)
}
