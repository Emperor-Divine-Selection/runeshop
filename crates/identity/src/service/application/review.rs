use sea_orm::{DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::mailer::Mailer;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::credential::{setup_token::SetupTokenStore, token::generate_token};
use crate::service::error::ServiceError;
use crate::service::role::{AuditContext, write_audit};
use crate::store::merchant_application;
use crate::store::{merchant, merchant_role, shop};

/// 审批通过：一个事务里抢单 + 建店铺 + 建店主账号。
///
/// 提交后发邀请邮件；邮件失败只记日志，审批仍然成功（§11.4）。
pub async fn approve(
    db: &DatabaseConnection,
    setup_tokens: &SetupTokenStore,
    mailer: &Mailer,
    merchant_app_url: &str,
    application_id: Uuid,
    reviewer_id: Uuid,
    audit_ctx: &AuditContext,
) -> Result<Uuid, ServiceError> {
    let txn = db.begin().await?;

    // 乐观抢单：UPDATE 自带行锁 + `WHERE status='pending'`，
    // 0 行 = 不存在或已被别人审过
    let Some(application) =
        merchant_application::claim_approved(&txn, application_id, reviewer_id).await?
    else {
        return Err(ServiceError::StateChanged(
            "申请记录不存在，或者已经处理过了".to_owned(),
        ));
    };

    // 跨表唯一性：申请表的部分索引管不到 merchants / shops
    if merchant::find_by_username(&txn, &application.username)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict(
            "该用户名已被其他商户占用".to_owned(),
        ));
    }
    if merchant::find_by_email(&txn, &application.email)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("该邮箱已被其他商户占用".to_owned()));
    }
    if shop::find_by_name(&txn, &application.shop_name)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("该店铺名已被占用".to_owned()));
    }

    let Some(owner_role) = merchant_role::find_builtin_by_code(&txn, "owner").await? else {
        return Err(ServiceError::Internal("缺少 owner 角色".to_owned()));
    };

    let shop = shop::create(
        &txn,
        shop::NewShop {
            id: Uuid::now_v7(),
            name: application.shop_name.clone(),
        },
    )
    .await?;

    let merchant = merchant::create(
        &txn,
        merchant::NewMerchant {
            id: Uuid::now_v7(),
            shop_id: shop.id,
            role_id: owner_role.id,
            username: application.username.clone(),
            password_hash: None,
            email: application.email.clone(),
            must_change_password: false,
        },
    )
    .await?;

    write_audit(
        &txn,
        audit_ctx,
        PermissionScope::Operator,
        Some(shop.id),
        "operator.merchant_application.approved",
        "merchant_application",
        application_id,
        serde_json::json!({
            "shop_id": shop.id,
            "shop_name": shop.name,
            "username": merchant.username.clone(),
            "email": merchant.email.clone(),
            "merchant_id": merchant.id,
        }),
    )
    .await?;

    txn.commit().await?;

    // 审批已经落库；后面的 token 和邮件都只是「邀请」这个副作用，
    // 失败不能反过来把已成功的审批变成 500（§11.4）
    match generate_token() {
        Ok(token) => match setup_tokens.issue(&token, merchant.id).await {
            Ok(()) => {
                tracing::info!(merchant_id = %merchant.id, "商户还没有设置密码，已生成设置密码的链接");

                let link = format!(
                    "{}/setup?token={token}",
                    merchant_app_url.trim_end_matches('/')
                );

                if let Err(err) = mailer.send_invite(&merchant.email, &link).await {
                    tracing::error!(
                        merchant_id = %merchant.id,
                        email = %merchant.email,
                        error = %err,
                        "发送入驻邀请邮件失败"
                    );
                }
            }
            Err(err) => tracing::error!(
                merchant_id = %merchant.id,
                error = %err,
                "保存设置密码的链接失败"
            ),
        },
        Err(err) => tracing::error!(
            merchant_id = %merchant.id,
            error = %err,
            "生成设置密码的链接失败"
        ),
    }

    Ok(merchant.id)
}

/// 审批拒绝：一个事务里抢单 + 写拒绝原因 + 审计。
pub async fn reject(
    db: &DatabaseConnection,
    application_id: Uuid,
    reviewer_id: Uuid,
    note: String,
    audit_ctx: &AuditContext,
) -> Result<(), ServiceError> {
    let note = note.trim().to_owned();
    if note.is_empty() {
        return Err(ServiceError::InvalidParams("拒绝原因不能为空".to_owned()));
    }

    let txn = db.begin().await?;
    let claimed =
        merchant_application::claim_rejected(&txn, application_id, reviewer_id, note.clone())
            .await?;

    let Some(application) = claimed else {
        return Err(ServiceError::StateChanged(
            "申请记录不存在，或者已经处理过了".to_owned(),
        ));
    };

    write_audit(
        &txn,
        audit_ctx,
        PermissionScope::Operator,
        None,
        "operator.merchant_application.rejected",
        "merchant_application",
        application_id,
        serde_json::json!({
            "shop_name": application.shop_name,
            "username": application.username,
            "note": note,
        }),
    )
    .await?;

    txn.commit().await?;
    Ok(())
}
