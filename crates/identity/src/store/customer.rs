use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::model::customers::{ActiveModel, Column, Model};
use crate::model::prelude::Customers;
use crate::store::error::StoreError;

#[derive(Debug)]
pub struct NewCustomer {
    pub id: Uuid,
    pub username: String,
    pub password_hash: String,
    pub email: String,
}

pub async fn create<C: ConnectionTrait>(db: &C, data: NewCustomer) -> Result<Model, StoreError> {
    Ok(ActiveModel {
        id: Set(data.id),
        username: Set(data.username),
        password_hash: Set(data.password_hash),
        email: Set(data.email),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, StoreError> {
    Ok(Customers::find_by_id(id).one(db).await?)
}

pub async fn find_by_username<C: ConnectionTrait>(
    db: &C,
    username: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Customers::find()
        .filter(Column::Username.eq(username))
        .one(db)
        .await?)
}

pub async fn find_by_email<C: ConnectionTrait>(
    db: &C,
    email: &str,
) -> Result<Option<Model>, StoreError> {
    Ok(Customers::find()
        .filter(Column::Email.eq(email))
        .one(db)
        .await?)
}

pub async fn update_nickname<C: ConnectionTrait>(
    db: &C,
    id: Uuid,
    nickname: Option<String>,
) -> Result<bool, StoreError> {
    let result = Customers::update_many()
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
    let result = Customers::update_many()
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
    let result = Customers::update_many()
        .col_expr(Column::PasswordHash, Expr::value(password_hash))
        .col_expr(Column::UpdatedAt, Expr::current_timestamp())
        .filter(Column::Id.eq(id))
        .filter(Column::PasswordHash.eq(old_password_hash))
        .exec(db)
        .await?;

    Ok(result.rows_affected > 0)
}
