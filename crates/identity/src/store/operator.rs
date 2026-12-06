use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};
use uuid::Uuid;

use crate::model::operators::{ActiveModel, Column, Model};
use crate::model::prelude::Operators;
use crate::model::sea_orm_active_enums::OperatorStatus;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewOperator {
    pub id: Uuid,
    pub role_id: Uuid,
    pub username: String,
    pub password_hash: String,
    pub email: String,
    pub must_change_password: bool,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewOperator) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        role_id: Set(data.role_id),
        username: Set(data.username),
        password_hash: Set(Some(data.password_hash)),
        email: Set(data.email),
        must_change_password: Set(data.must_change_password),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Operators::find_by_id(id).one(db).await?)
}

pub async fn find_by_username<C: ConnectionTrait>(
    db: &C,
    username: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Operators::find()
        .filter(Column::Username.eq(username))
        .one(db)
        .await?)
}

pub async fn find_by_email<C: ConnectionTrait>(
    db: &C,
    email: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Operators::find()
        .filter(Column::Email.eq(email))
        .one(db)
        .await?)
}

/// 引导超管用：只要有一行就说明已经初始化过。
pub async fn find_any<C: ConnectionTrait>(db: &C) -> Result<Option<Model>, StoreError> {
    Ok(Operators::find().one(db).await?)
}

pub async fn count_by_role<C: ConnectionTrait>(db: &C, role_id: Uuid) -> Result<u64, StoreError> {
    Ok(Operators::find()
        .filter(Column::RoleId.eq(role_id))
        .count(db)
        .await?)
}

pub async fn list_page<C: ConnectionTrait>(
    db: &C,
    page: u64,
    page_size: u64,
) -> Result<(Vec<Model>, u64), StoreError> {
    let query = Operators::find()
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

pub async fn update_nickname<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    nickname: Option<String>,
) -> Result<bool, StoreError> {
    let result = Operators::update_many()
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
    let result = Operators::update_many()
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
    let result = Operators::update_many()
        .col_expr(Column::PasswordHash, Expr::value(password_hash))
        .col_expr(Column::MustChangePassword, Expr::value(false))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .filter(Column::PasswordHash.eq(old_password_hash))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}

/// 超管给运营账号重置密码：写新哈希，并强制下次登录改密。
pub async fn reset_password_hash<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    password_hash: String,
) -> Result<bool, StoreError> {
    let result = Operators::update_many()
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
    let rows = Operators::update_many()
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
    status: OperatorStatus,
) -> Result<Option<Model>, StoreError> {
    let rows = Operators::update_many()
        .col_expr(Column::Status, Expr::value(status))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .exec_with_returning(db)
        .await?;

    Ok(rows.into_iter().next())
}
