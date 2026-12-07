use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait, JoinType,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait,
};
use uuid::Uuid;

use crate::model::prelude::{ProductSkus, Products};
use crate::model::products::{ActiveModel, Column, Model, Relation};
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::model::shop_visibility::Column as ShopVisibilityColumn;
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

/// 商品关键词：商品名 / 副标题 / SKU 编码，大小写不敏感。
async fn keyword_condition<C: ConnectionTrait>(
    db: &C,
    keyword: &str,
) -> Result<Condition, StoreError> {
    let pattern = format!("%{keyword}%");
    let sku_product_ids = ProductSkus::find()
        .select_only()
        .column(crate::model::product_skus::Column::ProductId)
        .filter(crate::model::product_skus::Column::SkuCode.ilike(pattern.clone()))
        .into_tuple::<Uuid>()
        .all(db)
        .await?;

    Ok(Condition::any()
        .add(Column::Name.ilike(pattern.clone()))
        .add(Column::Subtitle.ilike(pattern))
        .add(Column::Id.is_in(sku_product_ids)))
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

/// 按 id + 店铺查商品，并锁住这一行；必须在一个事务里调用。
pub async fn find_by_id_and_shop_for_update<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    shop_id: Uuid,
) -> Result<Option<Model>, StoreError> {
    Ok(Products::find()
        .filter(Column::Id.eq(id))
        .filter(Column::ShopId.eq(shop_id))
        .lock_exclusive()
        .one(db)
        .await?)
}

pub async fn update_status<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    status: ProductStatus,
) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(id),
        status: Set(status),
        ..Default::default()
    }
    .update(db)
    .await?)
}

pub async fn update_fields<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    name: &str,
    subtitle: Option<String>,
    description: Option<String>,
    brand_id: Option<Uuid>,
) -> Result<Option<Model>, StoreError> {
    let rows = Products::update_many()
        .col_expr(Column::Name, Expr::value(name.to_owned()))
        .col_expr(Column::Subtitle, Expr::value(subtitle))
        .col_expr(Column::Description, Expr::value(description))
        .col_expr(Column::BrandId, Expr::value(brand_id))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn find_by_id_and_shop<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    shop_id: Uuid,
) -> Result<Option<Model>, StoreError> {
    Ok(Products::find()
        .filter(Column::Id.eq(id))
        .filter(Column::ShopId.eq(shop_id))
        .one(db)
        .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Products::find_by_id(id).one(db).await?)
}

pub async fn list_operator<C: ConnectionTrait>(
    db: &C,
    status: Option<ProductStatus>,
    shop_id: Option<Uuid>,
    archived: bool,
    keyword: Option<String>,
    page: u64,
    page_size: u64,
) -> Result<Vec<Model>, StoreError> {
    let mut query = Products::find();
    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    if let Some(shop_id) = shop_id {
        query = query.filter(Column::ShopId.eq(shop_id));
    }
    query = if archived {
        query.filter(Column::ArchivedAt.is_not_null())
    } else {
        query.filter(Column::ArchivedAt.is_null())
    };
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        query = query.filter(keyword_condition(db, &keyword).await?);
    }

    let offset = (page - 1) * page_size;
    Ok(query
        .order_by_desc(Column::UpdatedAt)
        .order_by_desc(Column::Id)
        .offset(offset)
        .limit(page_size)
        .all(db)
        .await?)
}

pub async fn count_operator<C: ConnectionTrait>(
    db: &C,
    status: Option<ProductStatus>,
    shop_id: Option<Uuid>,
    archived: bool,
    keyword: Option<String>,
) -> Result<u64, StoreError> {
    let mut query = Products::find();
    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    if let Some(shop_id) = shop_id {
        query = query.filter(Column::ShopId.eq(shop_id));
    }
    query = if archived {
        query.filter(Column::ArchivedAt.is_not_null())
    } else {
        query.filter(Column::ArchivedAt.is_null())
    };
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        query = query.filter(keyword_condition(db, &keyword).await?);
    }
    Ok(query.count(db).await?)
}

pub async fn force_off_shelf<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    operator_id: Uuid,
    reason: String,
) -> Result<Option<Model>, StoreError> {
    let rows = Products::update_many()
        .col_expr(
            Column::Status,
            Expr::value(ProductStatus::OffShelf.to_value()),
        )
        .col_expr(Column::ForcedOffShelfAt, Expr::current_timestamp())
        .col_expr(Column::ForcedOffShelfBy, Expr::value(operator_id))
        .col_expr(Column::ForcedOffShelfReason, Expr::value(reason))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn allow_publish<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<Model>, StoreError> {
    let rows = Products::update_many()
        .col_expr(
            Column::ForcedOffShelfAt,
            Expr::value(None::<DateTimeWithTimeZone>),
        )
        .col_expr(Column::ForcedOffShelfBy, Expr::value(None::<Uuid>))
        .col_expr(Column::ForcedOffShelfReason, Expr::value(None::<String>))
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn list<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    status: Option<ProductStatus>,
    archived: bool,
    keyword: Option<String>,
    page: u64,
    page_size: u64,
) -> Result<Vec<Model>, StoreError> {
    let mut query = Products::find().filter(Column::ShopId.eq(shop_id));
    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    query = if archived {
        query.filter(Column::ArchivedAt.is_not_null())
    } else {
        query.filter(Column::ArchivedAt.is_null())
    };
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        query = query.filter(keyword_condition(db, &keyword).await?);
    }

    let offset = (page - 1) * page_size;
    Ok(query
        .order_by_desc(Column::UpdatedAt)
        .order_by_desc(Column::Id)
        .offset(offset)
        .limit(page_size)
        .all(db)
        .await?)
}

pub async fn count<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    status: Option<ProductStatus>,
    archived: bool,
    keyword: Option<String>,
) -> Result<u64, StoreError> {
    let mut query = Products::find().filter(Column::ShopId.eq(shop_id));
    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    query = if archived {
        query.filter(Column::ArchivedAt.is_not_null())
    } else {
        query.filter(Column::ArchivedAt.is_null())
    };
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        query = query.filter(keyword_condition(db, &keyword).await?);
    }
    Ok(query.count(db).await?)
}

pub async fn list_public<C: ConnectionTrait>(
    db: &C,
    category_ids: &[Uuid],
    page: u64,
    page_size: u64,
) -> Result<Vec<Model>, StoreError> {
    if category_ids.is_empty() {
        return Ok(Vec::new());
    }

    let offset = (page - 1) * page_size;
    Ok(Products::find()
        .join(JoinType::LeftJoin, Relation::ShopVisibility.def())
        .filter(Column::Status.eq(ProductStatus::OnSale))
        .filter(Column::ArchivedAt.is_null())
        .filter(Column::CategoryId.is_in(category_ids.iter().copied()))
        .filter(visible_shop_condition())
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .offset(offset)
        .limit(page_size)
        .all(db)
        .await?)
}

pub async fn count_public<C: ConnectionTrait>(
    db: &C,
    category_ids: &[Uuid],
) -> Result<u64, StoreError> {
    if category_ids.is_empty() {
        return Ok(0);
    }

    Ok(Products::find()
        .join(JoinType::LeftJoin, Relation::ShopVisibility.def())
        .filter(Column::Status.eq(ProductStatus::OnSale))
        .filter(Column::ArchivedAt.is_null())
        .filter(Column::CategoryId.is_in(category_ids.iter().copied()))
        .filter(visible_shop_condition())
        .count(db)
        .await?)
}

pub async fn find_public_by_id<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
) -> Result<Option<Model>, StoreError> {
    Ok(Products::find()
        .filter(Column::Id.eq(id))
        .filter(Column::Status.eq(ProductStatus::OnSale))
        .filter(Column::ArchivedAt.is_null())
        .one(db)
        .await?)
}

pub async fn archive<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    let rows = Products::update_many()
        .col_expr(Column::ArchivedAt, Expr::current_timestamp())
        .col_expr(
            Column::Status,
            Expr::value(ProductStatus::OffShelf.to_value()),
        )
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn restore<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    let rows = Products::update_many()
        .col_expr(
            Column::ArchivedAt,
            Expr::value(None::<DateTimeWithTimeZone>),
        )
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

/// 没有投影行 = 还没收到冻结事件，按 active 处理（fail-open）。
fn visible_shop_condition() -> Condition {
    Condition::any()
        .add(ShopVisibilityColumn::Status.is_null())
        .add(ShopVisibilityColumn::Status.eq("active"))
}
