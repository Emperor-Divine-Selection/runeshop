use chrono::{DateTime, FixedOffset};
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

#[derive(Debug)]
pub struct AuditQuery {
    pub action: Option<String>,
    pub actor_id: Option<String>,
    pub shop_id: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub page: u32,
    pub page_size: u32,
}

pub async fn list_operator(
    db: &DatabaseConnection,
    query: AuditQuery,
) -> Result<AuditPage, ServiceError> {
    list(db, PermissionScope::Operator, None, query).await
}

pub async fn list_merchant(
    db: &DatabaseConnection,
    shop_id: Uuid,
    query: AuditQuery,
) -> Result<AuditPage, ServiceError> {
    // 商户审计固定本店，调用方传的 shop_id 不参与过滤
    list(db, PermissionScope::Merchant, Some(shop_id), query).await
}

async fn list(
    db: &DatabaseConnection,
    scope: PermissionScope,
    fixed_shop_id: Option<Uuid>,
    query: AuditQuery,
) -> Result<AuditPage, ServiceError> {
    let page = query.page.max(1);
    let page_size = query.page_size.clamp(1, 100);
    let actor_id = parse_optional_uuid(query.actor_id, "操作者编号")?;
    let shop_id = match fixed_shop_id {
        Some(shop_id) => Some(shop_id),
        None => parse_optional_uuid(query.shop_id, "店铺编号")?,
    };
    let target_id = parse_optional_uuid(query.target_id, "目标编号")?;
    let from = parse_optional_time(query.from, "开始时间")?;
    let to = parse_optional_time(query.to, "结束时间")?;
    if let (Some(from), Some(to)) = (&from, &to) {
        if from > to {
            return Err(ServiceError::InvalidParams(
                "开始时间不能晚于结束时间".to_owned(),
            ));
        }
    }

    let (items, total) = audit::list_page(
        db,
        AuditFilter {
            scope,
            shop_id,
            actor_id,
            action: normalize(query.action),
            target_type: normalize(query.target_type),
            target_id,
            from,
            to,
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

fn parse_optional_uuid(raw: Option<String>, label: &str) -> Result<Option<Uuid>, ServiceError> {
    let Some(raw) = normalize(raw) else {
        return Ok(None);
    };

    Uuid::parse_str(&raw)
        .map(Some)
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn parse_optional_time(
    raw: Option<String>,
    label: &str,
) -> Result<Option<DateTime<FixedOffset>>, ServiceError> {
    let Some(raw) = normalize(raw) else {
        return Ok(None);
    };

    DateTime::parse_from_rfc3339(&raw)
        .map(Some)
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确，需要 RFC3339")))
}

fn normalize(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
