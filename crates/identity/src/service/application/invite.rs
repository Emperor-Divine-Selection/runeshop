use sea_orm::ConnectionTrait;
use uuid::Uuid;

use crate::mailer::Mailer;
use crate::model::sea_orm_active_enums::{MerchantStatus, PermissionScope};
use crate::service::credential::{setup_token::SetupTokenStore, token::generate_token};
use crate::service::error::ServiceError;
use crate::service::role::{AuditContext, write_audit};
use crate::store::merchant;

/// 重发邀请：版本 +1 让旧链接失效，再发一封新邮件。
pub async fn resend_invite<C: ConnectionTrait>(
    db: &C,
    setup_tokens: &SetupTokenStore,
    mailer: &Mailer,
    merchant_app_url: &str,
    merchant_id: Uuid,
    audit_ctx: &AuditContext,
) -> Result<(), ServiceError> {
    let Some(merchant) = merchant::find_by_id(db, merchant_id).await? else {
        return Err(ServiceError::StateChanged("商户不存在".to_owned()));
    };

    if merchant.password_hash.is_some() {
        return Err(ServiceError::StateChanged(
            "这个商户已经完成激活，不需要重发邀请".to_owned(),
        ));
    }
    if merchant.status != MerchantStatus::Active {
        return Err(ServiceError::StateChanged("账号已被冻结".to_owned()));
    }

    let token = generate_token()?;
    setup_tokens.reissue(&token, merchant.id).await?;

    write_audit(
        db,
        audit_ctx,
        PermissionScope::Operator,
        Some(merchant.shop_id),
        "operator.merchant.invite_resent",
        "merchant",
        merchant.id,
        serde_json::json!({
            "username": merchant.username.clone(),
            "email": merchant.email.clone(),
        }),
    )
    .await?;

    let link = format!(
        "{}/setup?token={token}",
        merchant_app_url.trim_end_matches('/')
    );

    if let Err(err) = mailer.send_invite(&merchant.email, &link).await {
        tracing::error!(
            merchant_id = %merchant.id,
            email = %merchant.email,
            error = %err,
            "重发邀请邮件失败"
        );
        return Err(ServiceError::Internal("邀请邮件发送失败".to_owned()));
    }

    Ok(())
}
