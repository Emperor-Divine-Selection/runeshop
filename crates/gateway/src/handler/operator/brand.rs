use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{
        BrandItem, CreateBrandRequest, DeleteBrandRequest, ListBrandsRequest,
        SetBrandStatusRequest, UpdateBrandRequest, UploadBrandLogoRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::{ApiBytes, ApiJson, ApiQuery},
    transport::response::Envelope,
};

use super::{DEFAULT_PAGE_SIZE, attach_audit_metadata};

#[derive(Deserialize)]
pub struct BrandListQuery {
    /// `active` / `disabled`；缺省或空串 = 全部
    pub status: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct BrandReply {
    pub id: String,
    pub name: String,
    pub logo_url: String,
    pub sort_order: i32,
    pub status: String,
    pub product_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn list_brands(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<BrandListQuery>,
) -> Result<Envelope<Vec<BrandReply>>, ApiError> {
    let request = tonic::Request::new(ListBrandsRequest {
        status: query.status.unwrap_or_default(),
        page: query.page.unwrap_or(1),
        page_size: query.page_size.unwrap_or(DEFAULT_PAGE_SIZE),
    });

    let reply = state
        .catalog
        .clone()
        .list_brands(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(
        reply.brands.into_iter().map(to_reply).collect(),
        meta,
    ))
}

#[derive(Deserialize)]
pub struct CreateBrandBody {
    pub name: String,
    #[serde(default)]
    pub logo_key: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
}

pub async fn create_brand(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateBrandBody>,
) -> Result<Envelope<BrandReply>, ApiError> {
    let mut request = tonic::Request::new(CreateBrandRequest {
        name: body.name,
        logo_key: body.logo_key.unwrap_or_default(),
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .create_brand(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let Some(brand) = reply.brand else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少品牌（brand）",
        ));
    };

    Ok(Envelope::created(to_reply(brand)))
}

#[derive(Deserialize)]
pub struct UpdateBrandBody {
    #[serde(default)]
    pub name: Option<String>,
    /// 不传 = 不修改；传空串 = 清空
    #[serde(default)]
    pub logo_key: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

pub async fn update_brand(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(brand_id): Path<String>,
    ApiJson(body): ApiJson<UpdateBrandBody>,
) -> Result<Envelope<BrandReply>, ApiError> {
    let mut request = tonic::Request::new(UpdateBrandRequest {
        brand_id,
        name: body.name,
        logo_key: body.logo_key,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_brand(request)
        .await?
        .into_inner();

    brand_reply(reply.status, reply.brand)
}

pub async fn enable_brand(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(brand_id): Path<String>,
) -> Result<Envelope<BrandReply>, ApiError> {
    set_brand_status(state, &current, ip, &headers, brand_id, "active").await
}

pub async fn disable_brand(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(brand_id): Path<String>,
) -> Result<Envelope<BrandReply>, ApiError> {
    set_brand_status(state, &current, ip, &headers, brand_id, "disabled").await
}

async fn set_brand_status(
    state: GatewayState,
    current: &CurrentUser,
    ip: Option<std::net::IpAddr>,
    headers: &HeaderMap,
    brand_id: String,
    brand_status: &str,
) -> Result<Envelope<BrandReply>, ApiError> {
    let mut request = tonic::Request::new(SetBrandStatusRequest {
        brand_id,
        brand_status: brand_status.to_owned(),
    });
    attach_audit_metadata(&mut request, current, ip, headers);

    let reply = state
        .catalog
        .clone()
        .set_brand_status(request)
        .await?
        .into_inner();

    brand_reply(reply.status, reply.brand)
}

pub async fn delete_brand(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(brand_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut request = tonic::Request::new(DeleteBrandRequest { brand_id });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_brand(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(()))
}

#[derive(Serialize)]
pub struct BrandLogoReply {
    pub logo_key: String,
    pub logo_url: String,
}

pub async fn upload_brand_logo(
    State(state): State<GatewayState>,
    ApiBytes(bytes): ApiBytes,
) -> Result<Envelope<BrandLogoReply>, ApiError> {
    let request = tonic::Request::new(UploadBrandLogoRequest {
        image: bytes.to_vec(),
    });

    let reply = state
        .catalog
        .clone()
        .upload_brand_logo(request)
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    Ok(Envelope::ok(BrandLogoReply {
        logo_key: reply.logo_key,
        logo_url: reply.logo_url,
    }))
}

fn brand_reply(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    brand: Option<BrandItem>,
) -> Result<Envelope<BrandReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let Some(brand) = brand else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少品牌（brand）",
        ));
    };

    Ok(Envelope::ok(to_reply(brand)))
}

fn to_reply(item: BrandItem) -> BrandReply {
    BrandReply {
        id: item.id,
        name: item.name,
        logo_url: item.logo_url,
        sort_order: item.sort_order,
        status: item.brand_status,
        product_count: item.product_count,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}
