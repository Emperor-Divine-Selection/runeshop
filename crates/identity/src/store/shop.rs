use crate::model::prelude::Shops;
use crate::model::sea_orm_active_enums::ShopStatus;
use crate::model::shops::{ActiveModel, Column, Model};
use crate::store::error::StoreError;
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder,
};
use uuid::Uuid;

#[derive(Debug)]
pub struct NewShop {
    pub id: Uuid,
    pub name: String,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewShop) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        name: Set(data.name),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Shops::find_by_id(id).one(db).await?)
}

pub async fn find_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<Model>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Shops::find()
        .filter(Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?)
}

/// 店名唯一索引是 `lower(name)`，所以查重也必须大小写不敏感。
pub async fn find_by_name<C: ConnectionTrait>(
    db: &C,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Shops::find()
        .filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn update_description<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    description: Option<String>,
) -> Result<Option<Model>, StoreError> {
    let rows = Shops::update_many()
        .col_expr(Column::Description, Expr::value(description))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn update_logo_key<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    logo_key: Option<String>,
) -> Result<bool, StoreError> {
    let result = Shops::update_many()
        .col_expr(Column::LogoKey, Expr::value(logo_key))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

/// 分页 + 可选状态筛选。排序带 `id` 做 tiebreaker（踩坑 101）。
pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    status: Option<ShopStatus>,
    keyword: Option<String>,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let mut query = Shops::find();

    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        let pattern = format!("%{keyword}%");
        query = query.filter(
            Condition::any()
                .add(Column::Name.ilike(pattern.clone()))
                .add(Column::Description.ilike(pattern)),
        );
    }

    let paginator = query
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .paginate(db, page_size);

    let total = paginator.num_items().await?;
    let items = paginator.fetch_page(page.saturating_sub(1)).await?;

    Ok((items, total))
}

/// 改店铺状态；返回更新后的行，不存在返回 `None`。
pub async fn update_status<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    status: ShopStatus,
) -> Result<Option<Model>, StoreError> {
    let rows = Shops::update_many()
        .col_expr(Column::Status, Expr::value(status.to_value()))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}
