use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveEnum, ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder,
};
use uuid::Uuid;

use crate::model::merchant_applications::{ActiveModel, Column, Model};
use crate::model::prelude::MerchantApplications;
use crate::model::sea_orm_active_enums::ApplicationStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewApplication {
    pub id: Uuid,
    pub shop_name: String,
    pub username: String,
    pub email: String,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewApplication) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        shop_name: Set(data.shop_name),
        username: Set(data.username),
        email: Set(data.email),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// 乐观抢单：只有 `status = 'pending'` 的那一行会被更新。
///
/// 返回 `Some` = 抢到了，并且拿到更新后的数据；`None` = 不存在或已被处理。
/// `UPDATE` 本身就锁这一行直到事务结束，所以不需要 `SELECT ... FOR UPDATE`。
pub async fn claim_approved<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    reviewer_id: Uuid,
) -> Result<Option<Model>, StoreError> {
    let rows = MerchantApplications::update_many()
        .col_expr(
            Column::Status,
            Expr::value(ApplicationStatus::Approved.to_value()),
        )
        .col_expr(Column::ReviewerId, Expr::value(reviewer_id))
        .col_expr(Column::ReviewedAt, Expr::current_timestamp())
        .col_expr(Column::ReviewNote, Expr::value(Option::<String>::None))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .filter(Column::Status.eq(ApplicationStatus::Pending))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

/// 乐观抢单 + 写拒绝原因，一条 UPDATE 完成。
pub async fn claim_rejected<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    reviewer_id: Uuid,
    note: String,
) -> Result<Option<Model>, StoreError> {
    let rows = MerchantApplications::update_many()
        .col_expr(
            Column::Status,
            Expr::value(ApplicationStatus::Rejected.to_value()),
        )
        .col_expr(Column::ReviewerId, Expr::value(reviewer_id))
        .col_expr(Column::ReviewedAt, Expr::current_timestamp())
        .col_expr(Column::ReviewNote, Expr::value(Some(note)))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .filter(Column::Status.eq(ApplicationStatus::Pending))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(MerchantApplications::find_by_id(id).one(db).await?)
}

pub async fn find_pending_by_username<C: ConnectionTrait>(
    db: &C,
    username: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(MerchantApplications::find()
        .filter(Column::Username.eq(username))
        .filter(Column::Status.eq(ApplicationStatus::Pending))
        .one(db)
        .await?)
}

pub async fn find_pending_by_email<C: ConnectionTrait>(
    db: &C,
    email: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(MerchantApplications::find()
        .filter(Column::Email.eq(email))
        .filter(Column::Status.eq(ApplicationStatus::Pending))
        .one(db)
        .await?)
}

pub async fn find_pending_by_shop_name<C: ConnectionTrait>(
    db: &C,
    shop_name: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(MerchantApplications::find()
        .filter(Column::ShopName.eq(shop_name))
        .filter(Column::Status.eq(ApplicationStatus::Pending))
        .one(db)
        .await?)
}

/// 分页 + 可选状态筛选。排序带 `id` 做 tiebreaker（踩坑 101）。
pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    status: Option<ApplicationStatus>,
    keyword: Option<String>,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let mut query = MerchantApplications::find();

    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        let pattern = format!("%{keyword}%");
        query = query.filter(
            Condition::any()
                .add(Column::ShopName.ilike(pattern.clone()))
                .add(Column::Username.ilike(pattern.clone()))
                .add(Column::Email.ilike(pattern)),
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
