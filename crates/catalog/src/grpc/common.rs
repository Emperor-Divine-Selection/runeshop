use std::net::IpAddr;

use tonic::Status;
use uuid::Uuid;

use super::BusinessStatus;
use crate::model::sea_orm_active_enums::{AttributeInputType, ProductStatus, SkuStatus};
use crate::service::audit::AuditContext;
use crate::service::error::ServiceError;

pub fn required_metadata_uuid(
    metadata: &tonic::metadata::MetadataMap,
    key: &str,
    label: &str,
) -> Result<Uuid, Status> {
    let value = metadata
        .get(key)
        .ok_or_else(|| Status::invalid_argument(format!("缺少{label}（{key}）")))?
        .to_str()
        .map_err(|_| Status::invalid_argument(format!("{label}格式不正确（{key}）")))?;

    Uuid::parse_str(value)
        .map_err(|_| Status::invalid_argument(format!("{label}格式不正确（{key}）")))
}

pub fn audit_context(metadata: &tonic::metadata::MetadataMap) -> Result<AuditContext, Status> {
    let actor_id = required_metadata_uuid(metadata, common::metadata::ACTOR_ID, "操作者编号")?;
    let ip = metadata
        .get(common::metadata::CLIENT_IP)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<IpAddr>().ok());
    let user_agent = metadata
        .get(common::metadata::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);

    Ok(AuditContext {
        actor_id,
        ip,
        user_agent,
    })
}

pub fn non_empty(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

pub fn ok_status() -> BusinessStatus {
    BusinessStatus {
        code: 0,
        message: "ok".to_owned(),
    }
}

pub fn to_business_status(err: &ServiceError) -> Option<BusinessStatus> {
    match err {
        ServiceError::InvalidParams(_)
        | ServiceError::Conflict(_)
        | ServiceError::StateChanged(_) => Some(BusinessStatus {
            code: err.code() as i32,
            message: err.public_message().to_owned(),
        }),
        ServiceError::Database(_) | ServiceError::Internal(_) => None,
    }
}

pub fn to_transport_status(err: ServiceError) -> Status {
    tracing::error!(error = %err, "catalog 内部错误");
    Status::internal("内部错误")
}

pub fn product_status_label(status: ProductStatus) -> &'static str {
    match status {
        ProductStatus::Draft => "draft",
        ProductStatus::OnSale => "on_sale",
        ProductStatus::OffShelf => "off_shelf",
    }
}

pub fn sku_status_label(status: SkuStatus) -> &'static str {
    match status {
        SkuStatus::OnSale => "on_sale",
        SkuStatus::OffShelf => "off_shelf",
    }
}

pub fn attribute_input_type_label(input_type: AttributeInputType) -> &'static str {
    match input_type {
        AttributeInputType::Text => "text",
        AttributeInputType::Number => "number",
        AttributeInputType::Select => "select",
    }
}
