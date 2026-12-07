use sea_orm::entity::prelude::DateTimeWithTimeZone;
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use uuid::Uuid;

use crate::mailer::Mailer;
use crate::model::merchant_applications::Model;
use crate::model::sea_orm_active_enums::{ApplicationStatus, MerchantStatus, PermissionScope};
use crate::service::credential::{setup_token::SetupTokenStore, token::generate_token};
use crate::service::error::ServiceError;
use crate::service::normalize::{normalize_email, normalize_keyword, normalize_username};
use crate::service::role::{AuditContext, write_audit};
use crate::service::validate::{validate_email, validate_shop_name, validate_username};
use crate::store::merchant_application::{self, NewApplication};
use crate::store::{merchant, merchant_role, shop};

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

#[derive(Debug)]
pub struct ApplicationPage {
    pub items: Vec<Model>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 运营看待审列表。`status = None` 表示全部。
pub async fn list<C: ConnectionTrait>(
    db: &C,
    status: Option<ApplicationStatus>,
    keyword: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<ApplicationPage, ServiceError> {
    // 参数夹取：翻页从 1 开始，每页最多 100（§19：分页上限是业务规则）
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (items, total) = merchant_application::list_page(
        db,
        status,
        normalize_keyword(keyword),
        page as u64,
        page_size as u64,
    )
    .await?;

    Ok(ApplicationPage {
        items,
        total,
        page,
        page_size,
    })
}

/// 运营看单个申请；不存在返回 1006（刷新列表）。
pub async fn get<C: ConnectionTrait>(db: &C, application_id: Uuid) -> Result<Model, ServiceError> {
    merchant_application::find_by_id(db, application_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("申请记录不存在".to_owned()))
}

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

#[derive(Debug)]
pub struct UnactivatedMerchant {
    pub id: Uuid,
    pub shop_name: String,
    pub username: String,
    pub email: String,
    pub created_at: DateTimeWithTimeZone,
}

#[derive(Debug)]
pub struct UnactivatedPage {
    pub items: Vec<UnactivatedMerchant>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// 已通过审批、但还没设密码的 active 商户。
pub async fn list_unactivated_merchants<C: ConnectionTrait>(
    db: &C,
    page: u32,
    page_size: u32,
) -> Result<UnactivatedPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (rows, total) = merchant::list_unactivated_page(db, page as u64, page_size as u64).await?;

    let items = rows
        .into_iter()
        .map(|(merchant, shop)| {
            let shop_name = match shop {
                Some(shop) => shop.name,
                None => {
                    tracing::error!(
                        merchant_id = %merchant.id,
                        shop_id = %merchant.shop_id,
                        "商户的店铺不存在"
                    );
                    String::new()
                }
            };

            UnactivatedMerchant {
                id: merchant.id,
                shop_name,
                username: merchant.username,
                email: merchant.email,
                created_at: merchant.created_at,
            }
        })
        .collect();

    Ok(UnactivatedPage {
        items,
        total,
        page,
        page_size,
    })
}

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
