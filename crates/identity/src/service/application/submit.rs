use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::service::error::ServiceError;
use crate::service::normalize::{normalize_email, normalize_username};
use crate::service::validate::{validate_email, validate_shop_name, validate_username};
use crate::store::merchant_application::{self, NewApplication};

#[derive(Debug)]
pub struct SubmitInput {
    pub shop_name: String,
    pub username: String,
    pub email: String,
}

/// 提交入驻申请。不建账号、不发邮件 —— 只是 `pending` 的一行（§11.4）。
pub async fn submit<C: ConnectionTrait>(db: &C, input: SubmitInput) -> Result<Uuid, ServiceError> {
    let shop_name = input.shop_name.trim().to_owned();
    let username = normalize_username(&input.username);
    let email = normalize_email(&input.email);

    validate_shop_name(&shop_name)?;
    validate_username(&username)?;
    validate_email(&email)?;

    // 待审唯一性：先查一次给友好提示；真正兜底是数据库的部分唯一索引
    if merchant_application::find_pending_by_username(db, &username)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict(
            "该用户名已有正在审核的申请".to_owned(),
        ));
    }

    if merchant_application::find_pending_by_email(db, &email)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict(
            "该邮箱已有正在审核的申请".to_owned(),
        ));
    }

    if merchant_application::find_pending_by_shop_name(db, &shop_name)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict(
            "该店铺名已有正在审核的申请".to_owned(),
        ));
    }

    let model = merchant_application::create(
        db,
        NewApplication {
            id: Uuid::now_v7(),
            shop_name,
            username,
            email,
        },
    )
    .await?;

    Ok(model.id)
}
