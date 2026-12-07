use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::merchants::{ActiveModel, Column, Model};
use crate::model::prelude::{Merchants, Shops};
use crate::model::sea_orm_active_enums::MerchantStatus;
use crate::model::shops::Column as ShopColumn;
use crate::model::shops::Model as ShopModel;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewMerchant {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub role_id: Uuid,
    pub username: String,
    /// None = 未激活（等邀请链接设密码）
    pub password_hash: Option<String>,
    pub email: String,
    /// true = 上级直接建号，首次登录必须改密
    pub must_change_password: bool,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewMerchant) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        shop_id: Set(data.shop_id),
        role_id: Set(data.role_id),
        username: Set(data.username),
        password_hash: Set(data.password_hash),
        email: Set(data.email),
        must_change_password: Set(data.must_change_password),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Merchants::find_by_id(id).one(db).await?)
}

/// 店铺里指定角色的账号；店主查询用。
pub async fn find_by_shop_and_role<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    role_id: Uuid,
) -> Result<Option<Model>, StoreError> {
    Ok(Merchants::find()
        .filter(Column::ShopId.eq(shop_id))
        .filter(Column::RoleId.eq(role_id))
        .one(db)
        .await?)
}

/// 店铺下的账号数（店主 + 店小二）。
pub async fn count_by_shop<C: ConnectionTrait>(db: &C, shop_id: Uuid) -> Result<u64, StoreError> {
    Ok(Merchants::find()
        .filter(Column::ShopId.eq(shop_id))
        .count(db)
        .await?)
}

pub async fn count_by_role<C: ConnectionTrait>(db: &C, role_id: Uuid) -> Result<u64, StoreError> {
    Ok(Merchants::find()
        .filter(Column::RoleId.eq(role_id))
        .count(db)
        .await?)
}

/// 本店账号列表：店主 + 员工，按创建时间倒序；带 `id` 做 tiebreaker。
/// 员工列表的状态筛选；和 `staff_status` 的展示值一一对应。
#[derive(Debug, Clone, Copy)]
pub enum StaffStatusFilter {
    Pending,
    Active,
    Disabled,
}

pub async fn list_by_shop_page<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    status: Option<StaffStatusFilter>,
    keyword: Option<String>,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let mut query = Merchants::find().filter(Column::ShopId.eq(shop_id));

    match status {
        Some(StaffStatusFilter::Pending) => {
            query = query.filter(Column::PasswordHash.is_null());
        }
        Some(StaffStatusFilter::Active) => {
            query = query
                .filter(Column::PasswordHash.is_not_null())
                .filter(Column::Status.eq(MerchantStatus::Active));
        }
        Some(StaffStatusFilter::Disabled) => {
            query = query
                .filter(Column::PasswordHash.is_not_null())
                .filter(Column::Status.eq(MerchantStatus::Frozen));
        }
        None => {}
    }

    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        let pattern = format!("%{keyword}%");
        query = query.filter(
            Condition::any()
                .add(Column::Username.ilike(pattern.clone()))
                .add(Column::Email.ilike(pattern.clone()))
                .add(Column::Nickname.ilike(pattern)),
        );
    }

    let query = query
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id);

    let total = query.clone().count(db).await?;
    let items = query
        .offset((page - 1) * page_size)
        .limit(page_size)
        .all(db)
        .await?;

    Ok((items, total))
}

/// `merchants.username` 是全局唯一，所以 `.one()` 是安全的。
pub async fn find_by_username<C: ConnectionTrait>(
    db: &C,
    username: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Merchants::find()
        .filter(Column::Username.eq(username))
        .one(db)
        .await?)
}

pub async fn find_by_email<C: ConnectionTrait>(
    db: &C,
    email: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Merchants::find()
        .filter(Column::Email.eq(email))
        .one(db)
        .await?)
}

/// 只在「还没设过密码」时写入哈希，返回是否真的写入了。
///
/// `WHERE password_hash IS NULL` 是原子防线：两个并发的设密请求只有一个能成功，
/// 另一个拿到 `false`，由 service 翻成 1006（和 approve 的乐观抢单同一思路）。
pub async fn set_password_hash_if_null<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    password_hash: String,
) -> Result<bool, StoreError> {
    let result = Merchants::update_many()
        .col_expr(Column::PasswordHash, Expr::value(password_hash))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .filter(Column::PasswordHash.is_null())
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn update_nickname<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    nickname: Option<String>,
) -> Result<bool, StoreError> {
    let result = Merchants::update_many()
        .col_expr(Column::Nickname, Expr::value(nickname))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn update_avatar_key<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    avatar_key: Option<String>,
) -> Result<bool, StoreError> {
    let result = Merchants::update_many()
        .col_expr(Column::AvatarKey, Expr::value(avatar_key))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn update_password_hash_if_matches<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    old_password_hash: String,
    password_hash: String,
) -> Result<bool, StoreError> {
    let result = Merchants::update_many()
        .col_expr(Column::PasswordHash, Expr::value(password_hash))
        .col_expr(Column::MustChangePassword, Expr::value(false))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .filter(Column::PasswordHash.eq(old_password_hash))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

/// 店主给员工重置密码：写新哈希，并强制下次登录改密。
pub async fn reset_password_hash<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    password_hash: String,
) -> Result<bool, StoreError> {
    let result = Merchants::update_many()
        .col_expr(Column::PasswordHash, Expr::value(password_hash))
        .col_expr(Column::MustChangePassword, Expr::value(true))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

pub async fn update_role<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    role_id: Uuid,
) -> Result<Option<Model>, StoreError> {
    let rows = Merchants::update_many()
        .col_expr(Column::RoleId, Expr::value(role_id))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

pub async fn update_status<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    status: MerchantStatus,
) -> Result<Option<Model>, StoreError> {
    let rows = Merchants::update_many()
        .col_expr(Column::Status, Expr::value(status))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}

/// 运营看全部商户；分页 + 可选状态 / 关键词 / 角色过滤，带店铺名。
pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    status: Option<MerchantStatus>,
    keyword: Option<String>,
    role_id: Option<Uuid>,
    exclude_role_id: Option<Uuid>,
    page: u64,
    page_size: u64,
) -> Result<(Vec<(Model, Option<ShopModel>)>, u64), StoreError> {
    let mut query = Merchants::find();

    if let Some(status) = status {
        query = query.filter(Column::Status.eq(status));
    }
    if let Some(keyword) = keyword.filter(|value| !value.is_empty()) {
        let pattern = format!("%{keyword}%");
        let shop_ids = Shops::find()
            .select_only()
            .column(ShopColumn::Id)
            .filter(ShopColumn::Name.ilike(pattern.clone()))
            .into_tuple::<Uuid>()
            .all(db)
            .await?;

        query = query.filter(
            Condition::any()
                .add(Column::Username.ilike(pattern.clone()))
                .add(Column::Email.ilike(pattern.clone()))
                .add(Column::Nickname.ilike(pattern))
                .add(Column::ShopId.is_in(shop_ids)),
        );
    }
    if let Some(role_id) = role_id {
        query = query.filter(Column::RoleId.eq(role_id));
    }
    if let Some(exclude_role_id) = exclude_role_id {
        query = query.filter(Column::RoleId.ne(exclude_role_id));
    }

    let paginator = query
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .find_also_related(Shops)
        .paginate(db, page_size);

    let total = paginator.num_items().await?;
    let items = paginator.fetch_page(page.saturating_sub(1)).await?;
    Ok((items, total))
}

/// 已通过审批、但还没设密码的 active 商户。
pub async fn list_unactivated_page<C: ConnectionTrait>(
    db: &C,
    page: u64,
    page_size: u64,
) -> Result<(Vec<(Model, Option<ShopModel>)>, u64), StoreError> {
    let paginator = Merchants::find()
        .filter(Column::PasswordHash.is_null())
        .filter(Column::Status.eq(MerchantStatus::Active))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .find_also_related(Shops)
        .paginate(db, page_size);

    let total = paginator.num_items().await?;
    let items = paginator.fetch_page(page.saturating_sub(1)).await?;
    Ok((items, total))
}
