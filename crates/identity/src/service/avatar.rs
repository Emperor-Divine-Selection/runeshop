//! 头像：上传新图、替换旧图、删除。
//!
//! 顺序纪律（§11.6）：
//! - 上传：先传新图 → 再写 DB → 成功后才删旧图
//! - 写 DB 失败：删掉刚上传的新图，避免孤儿
//! - 删旧图失败：只记日志；用户已经看到新图，不能因此报错

use common::role::Role;
use media::{MediaError, MediaKind, MediaStore};
use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::model::sea_orm_active_enums::{MerchantStatus, OperatorStatus};
use crate::service::error::ServiceError;
use crate::store::{customer, merchant, operator};

pub async fn upload_customer_avatar<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    customer_id: Uuid,
    bytes: Vec<u8>,
) -> Result<String, ServiceError> {
    let customer = customer::find_by_id(db, customer_id)
        .await?
        .ok_or_else(|| ServiceError::Unauthorized("账号不存在".to_owned()))?;

    let old_key = customer.avatar_key;
    let new_key = upload_new(media, Role::Customer, customer_id, bytes).await?;

    let saved = customer::update_avatar_key(db, customer_id, Some(new_key.clone())).await?;
    if !saved {
        cleanup_new(media, &new_key).await;
        return Err(ServiceError::StateChanged("账号不存在".to_owned()));
    }

    cleanup_old(media, old_key, &new_key).await;
    Ok(new_key)
}

pub async fn upload_merchant_avatar<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    merchant_id: Uuid,
    bytes: Vec<u8>,
) -> Result<String, ServiceError> {
    let merchant = merchant::find_by_id(db, merchant_id)
        .await?
        .ok_or_else(|| ServiceError::Unauthorized("账号不存在".to_owned()))?;

    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    let old_key = merchant.avatar_key;
    let new_key = upload_new(media, Role::Merchant, merchant_id, bytes).await?;

    let saved = merchant::update_avatar_key(db, merchant_id, Some(new_key.clone())).await?;
    if !saved {
        cleanup_new(media, &new_key).await;
        return Err(ServiceError::StateChanged("账号不存在".to_owned()));
    }

    cleanup_old(media, old_key, &new_key).await;
    Ok(new_key)
}

pub async fn upload_operator_avatar<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    operator_id: Uuid,
    bytes: Vec<u8>,
) -> Result<String, ServiceError> {
    let operator = operator::find_by_id(db, operator_id)
        .await?
        .ok_or_else(|| ServiceError::Unauthorized("账号不存在".to_owned()))?;

    if operator.status != OperatorStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被停用".to_owned()));
    }

    let old_key = operator.avatar_key;
    let new_key = upload_new(media, Role::Operator, operator_id, bytes).await?;

    let saved = operator::update_avatar_key(db, operator_id, Some(new_key.clone())).await?;
    if !saved {
        cleanup_new(media, &new_key).await;
        return Err(ServiceError::StateChanged("账号不存在".to_owned()));
    }

    cleanup_old(media, old_key, &new_key).await;
    Ok(new_key)
}

pub async fn delete_customer_avatar<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    customer_id: Uuid,
) -> Result<(), ServiceError> {
    let customer = customer::find_by_id(db, customer_id)
        .await?
        .ok_or_else(|| ServiceError::Unauthorized("账号不存在".to_owned()))?;

    let old_key = customer.avatar_key;
    let cleared = customer::update_avatar_key(db, customer_id, None).await?;
    if !cleared {
        return Err(ServiceError::StateChanged("账号不存在".to_owned()));
    }

    delete_old(media, old_key).await;
    Ok(())
}

pub async fn delete_merchant_avatar<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    merchant_id: Uuid,
) -> Result<(), ServiceError> {
    let merchant = merchant::find_by_id(db, merchant_id)
        .await?
        .ok_or_else(|| ServiceError::Unauthorized("账号不存在".to_owned()))?;

    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被冻结".to_owned()));
    }

    let old_key = merchant.avatar_key;
    let cleared = merchant::update_avatar_key(db, merchant_id, None).await?;
    if !cleared {
        return Err(ServiceError::StateChanged("账号不存在".to_owned()));
    }

    delete_old(media, old_key).await;
    Ok(())
}

pub async fn delete_operator_avatar<C: ConnectionTrait>(
    db: &C,
    media: &MediaStore,
    operator_id: Uuid,
) -> Result<(), ServiceError> {
    let operator = operator::find_by_id(db, operator_id)
        .await?
        .ok_or_else(|| ServiceError::Unauthorized("账号不存在".to_owned()))?;

    if operator.status != OperatorStatus::Active {
        return Err(ServiceError::Unauthorized("账号已被停用".to_owned()));
    }

    let old_key = operator.avatar_key;
    let cleared = operator::update_avatar_key(db, operator_id, None).await?;
    if !cleared {
        return Err(ServiceError::StateChanged("账号不存在".to_owned()));
    }

    delete_old(media, old_key).await;
    Ok(())
}

/// 拼 `/me` 里的头像地址；没有头像时返回空串。
pub fn avatar_url(media: &MediaStore, avatar_key: Option<&str>) -> String {
    avatar_key
        .map(|key| media.public_url(key))
        .unwrap_or_default()
}

async fn upload_new(
    media: &MediaStore,
    role: Role,
    user_id: Uuid,
    bytes: Vec<u8>,
) -> Result<String, ServiceError> {
    media
        .upload_image(MediaKind::avatar(role.as_str(), user_id), bytes)
        .await
        .map_err(to_service_error)
}

async fn cleanup_new(media: &MediaStore, key: &str) {
    if let Err(err) = media.delete(key).await {
        tracing::error!(error = %err, key = %key, "保存头像失败后，清理新图片也失败");
    }
}

async fn cleanup_old(media: &MediaStore, old_key: Option<String>, new_key: &str) {
    let Some(old_key) = old_key else {
        return;
    };
    if old_key == new_key {
        return;
    }
    delete_best_effort(media, &old_key).await;
}

async fn delete_old(media: &MediaStore, old_key: Option<String>) {
    let Some(old_key) = old_key else {
        return;
    };
    delete_best_effort(media, &old_key).await;
}

async fn delete_best_effort(media: &MediaStore, key: &str) {
    if let Err(err) = media.delete(key).await {
        tracing::warn!(error = %err, key = %key, "删除头像对象失败");
    }
}

fn to_service_error(err: MediaError) -> ServiceError {
    match &err {
        MediaError::TooLarge { .. } | MediaError::InvalidImage(_) => {
            ServiceError::InvalidParams(err.user_message())
        }
        MediaError::Config(_) | MediaError::Storage(_) => {
            tracing::error!(error = %err, "保存头像失败");
            ServiceError::Internal("头像保存失败".to_owned())
        }
    }
}
