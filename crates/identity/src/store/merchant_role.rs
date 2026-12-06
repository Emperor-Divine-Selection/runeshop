use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
};
use uuid::Uuid;

use crate::model::merchant_roles::{ActiveModel, Column, Model};
use crate::model::prelude::MerchantRoles;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewMerchantRole {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub code: String,
    pub name: String,
}

pub async fn create<C: ConnectionTrait>(
    db: &C,
    data: NewMerchantRole,
) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        shop_id: Set(Some(data.shop_id)),
        code: Set(data.code),
        name: Set(data.name),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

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

pub async fn find_builtin_by_name<C: ConnectionTrait>(
    db: &C,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(MerchantRoles::find()
        .filter(Column::ShopId.is_null())
        .filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn find_by_name_for_shop<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(MerchantRoles::find()
        .filter(Column::ShopId.eq(shop_id))
        .filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()))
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

pub async fn update_name<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    name: String,
) -> Result<Option<Model>, StoreError> {
    let rows = MerchantRoles::update_many()
        .col_expr(Column::Name, Expr::value(name))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = MerchantRoles::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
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
