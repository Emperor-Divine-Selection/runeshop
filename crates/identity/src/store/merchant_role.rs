use sea_orm::{ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::model::merchant_roles::{Column, Model};
use crate::model::prelude::MerchantRoles;
use crate::store::error::StoreError;

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(MerchantRoles::find_by_id(id).one(db).await?)
}

pub async fn find_builtin_by_code<C: ConnectionTrait>(
    db: &C,
    code: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(MerchantRoles::find()
        .filter(Column::ShopId.is_null())
        .filter(Column::Code.eq(code))
        .one(db)
        .await?)
}

/// 本店可用角色：内置 owner + 本店自建组。
pub async fn list_for_shop<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
) -> Result<Vec<Model>, StoreError> {
    Ok(MerchantRoles::find()
        .filter(
            Condition::any()
                .add(Column::ShopId.eq(shop_id))
                .add(Column::ShopId.is_null()),
        )
        .order_by_desc(Column::IsProtected)
        .order_by_asc(Column::Name)
        .all(db)
        .await?)
}

/// 一次查出多个角色，给商户列表拼 role 字符串用。
pub async fn find_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(MerchantRoles::find()
        .filter(Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}
