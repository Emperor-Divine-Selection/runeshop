use tonic::Status;
use uuid::Uuid;

use super::BusinessStatus;
use crate::model::sea_orm_active_enums::{AttributeInputType, ProductStatus, SkuStatus};
use crate::service::error::ServiceError;

pub(super) fn required_metadata_uuid(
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

pub(super) fn non_empty(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

pub(super) fn ok_status() -> BusinessStatus {
    BusinessStatus {
        code: 0,
        message: "ok".to_owned(),
    }
}

pub(super) fn to_business_status(err: &ServiceError) -> Option<BusinessStatus> {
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

pub(super) fn to_transport_status(err: ServiceError) -> Status {
    tracing::error!(error = %err, "catalog 内部错误");
    Status::internal("内部错误")
}

pub(super) fn product_status_label(status: ProductStatus) -> &'static str {
    match status {
        ProductStatus::Draft => "draft",
        ProductStatus::OnSale => "on_sale",
        ProductStatus::OffShelf => "off_shelf",
    }
}

pub(super) fn sku_status_label(status: SkuStatus) -> &'static str {
    match status {
        SkuStatus::OnSale => "on_sale",
        SkuStatus::OffShelf => "off_shelf",
    }
}

pub(super) fn attribute_input_type_label(input_type: AttributeInputType) -> &'static str {
    match input_type {
        AttributeInputType::Text => "text",
        AttributeInputType::Number => "number",
        AttributeInputType::Select => "select",
    }
}
