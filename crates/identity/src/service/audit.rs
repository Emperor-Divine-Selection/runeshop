use sea_orm::DatabaseConnection;
use uuid::Uuid;

use crate::model::audit_logs::Model as AuditModel;
use crate::model::sea_orm_active_enums::PermissionScope;
use crate::service::error::ServiceError;
use crate::store::audit::{self, AuditFilter};

#[derive(Debug)]
pub struct AuditPage {
    pub items: Vec<AuditModel>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

pub async fn list_operator(
    db: &DatabaseConnection,
    action: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<AuditPage, ServiceError> {
    list(db, PermissionScope::Operator, None, action, page, page_size).await
}

pub async fn list_merchant(
    db: &DatabaseConnection,
    shop_id: Uuid,
    action: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<AuditPage, ServiceError> {
    list(
        db,
        PermissionScope::Merchant,
        Some(shop_id),
        action,
        page,
        page_size,
    )
    .await
}

async fn list(
    db: &DatabaseConnection,
    scope: PermissionScope,
    shop_id: Option<Uuid>,
    action: Option<String>,
    page: u32,
    page_size: u32,
) -> Result<AuditPage, ServiceError> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);

    let (items, total) = audit::list_page(
        db,
        AuditFilter {
            scope,
            shop_id,
            action,
            page: page as u64,
            page_size: page_size as u64,
        },
    )
    .await?;

    Ok(AuditPage {
        items,
        total,
        page,
        page_size,
    })
}
