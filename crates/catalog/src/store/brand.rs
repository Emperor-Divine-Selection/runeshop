use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Expr, ExprTrait, Func};
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, FromQueryResult,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::brands::{ActiveModel, Column, Model};
use crate::model::prelude::{Brands, Products};
use crate::model::products::Column as ProductColumn;
use crate::model::sea_orm_active_enums::BrandStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewBrand {
    pub id: Uuid,
    pub name: String,
    pub logo_key: Option<String>,
    pub sort_order: i32,
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Brands::find_by_id(id).one(db).await?)
}

pub async fn find_by_name<C: ConnectionTrait>(
    db: &C,
    name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Brands::find()
        .filter(Func::lower(Expr::col(Column::Name)).eq(name.to_lowercase()))
        .one(db)
        .await?)
}

pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    status: Option<BrandStatus>,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let mut query = Brands::find();

    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }

    let paginator = query
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Name)
        .paginate(db, page_size);

    let total = paginator.num_items().await?;
    let items = paginator.fetch_page(page.saturating_sub(1)).await?;

    Ok((items, total))
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewBrand) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        name: Set(data.name),
        logo_key: Set(data.logo_key),
        sort_order: Set(data.sort_order),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    name: &str,
    logo_key: Option<String>,
    sort_order: i32,
) -> Result<Option<Model>, StoreError> {
    let rows = Brands::update_many()
        .col_expr(Column::Name, Expr::value(name.to_owned()))
        .col_expr(Column::LogoKey, Expr::value(logo_key))
        .col_expr(Column::SortOrder, Expr::value(sort_order))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn set_status<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    status: BrandStatus,
) -> Result<Option<Model>, StoreError> {
    let rows = Brands::update_many()
        .col_expr(Column::Status, Expr::value(status.to_value()))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<bool, StoreError> {
    let result = Brands::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn count_products_for_brand<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<u64, StoreError> {
    Ok(Products::find()
        .filter(ProductColumn::BrandId.eq(id))
        .count(db)
        .await?)
}

#[derive(Debug, FromQueryResult)]
pub struct BrandProductCount {
    pub brand_id: Option<Uuid>,
    pub product_count: i64,
}

pub async fn count_products_by_brand_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[Uuid],
) -> Result<Vec<BrandProductCount>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Products::find()
        .select_only()
        .column(ProductColumn::BrandId)
        .column_as(ProductColumn::Id.count(), "product_count")
        .filter(ProductColumn::BrandId.is_in(ids.iter().copied()))
        .group_by(ProductColumn::BrandId)
        .into_model::<BrandProductCount>()
        .all(db)
        .await?)
}
