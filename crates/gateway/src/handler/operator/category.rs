use axum::{
    Extension,
    extract::{Path, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{
        CategoryItem, CreateCategoryRequest, DeleteCategoryRequest, ListCategoriesRequest,
        MoveCategoryRequest, SetCategoryStatusRequest, UpdateCategoryRequest,
    },
    middleware::CurrentUser,
    state::GatewayState,
    transport::client_ip::ClientIp,
    transport::error::ApiError,
    transport::extract::{ApiJson, ApiQuery},
    transport::response::Envelope,
};

use super::attach_audit_metadata;

#[derive(Deserialize)]
pub struct CategoryListQuery {
    /// `active` / `disabled`；缺省或空串 = 全部
    pub status: Option<String>,
}

#[derive(Serialize)]
pub struct CategoryReply {
    pub id: String,
    pub parent_id: String,
    pub name: String,
    pub sort_order: i32,
    pub status: String,
    pub child_count: u64,
    pub product_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn list_categories(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<CategoryListQuery>,
) -> Result<Envelope<Vec<CategoryReply>>, ApiError> {
    let request = tonic::Request::new(ListCategoriesRequest {
        status: query.status.unwrap_or_default(),
    });

    let reply = state
        .catalog
        .clone()
        .list_categories(request)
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

    Ok(Envelope::ok(
        reply.categories.into_iter().map(to_reply).collect(),
    ))
}

#[derive(Deserialize)]
pub struct CreateCategoryBody {
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub sort_order: i32,
}

pub async fn create_category(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateCategoryBody>,
) -> Result<Envelope<CategoryReply>, ApiError> {
    let mut request = tonic::Request::new(CreateCategoryRequest {
        parent_id: body.parent_id.unwrap_or_default(),
        name: body.name,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .create_category(request)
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

    let Some(category) = reply.category else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少类目（category）",
        ));
    };

    Ok(Envelope::created(to_reply(category)))
}

#[derive(Deserialize)]
pub struct UpdateCategoryBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

pub async fn update_category(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(category_id): Path<String>,
    ApiJson(body): ApiJson<UpdateCategoryBody>,
) -> Result<Envelope<CategoryReply>, ApiError> {
    let mut request = tonic::Request::new(UpdateCategoryRequest {
        category_id,
        name: body.name,
        sort_order: body.sort_order,
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .update_category(request)
        .await?
        .into_inner();

    category_reply(reply.status, reply.category)
}

#[derive(Deserialize)]
pub struct MoveCategoryBody {
    /// 空 / null = 移到根
    #[serde(default)]
    pub parent_id: Option<String>,
}

pub async fn move_category(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(category_id): Path<String>,
    ApiJson(body): ApiJson<MoveCategoryBody>,
) -> Result<Envelope<CategoryReply>, ApiError> {
    let mut request = tonic::Request::new(MoveCategoryRequest {
        category_id,
        parent_id: body.parent_id.unwrap_or_default(),
    });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .move_category(request)
        .await?
        .into_inner();

    category_reply(reply.status, reply.category)
}

pub async fn enable_category(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(category_id): Path<String>,
) -> Result<Envelope<CategoryReply>, ApiError> {
    set_category_status(state, &current, ip, &headers, category_id, "active").await
}

pub async fn disable_category(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(category_id): Path<String>,
) -> Result<Envelope<CategoryReply>, ApiError> {
    set_category_status(state, &current, ip, &headers, category_id, "disabled").await
}

async fn set_category_status(
    state: GatewayState,
    current: &CurrentUser,
    ip: Option<std::net::IpAddr>,
    headers: &HeaderMap,
    category_id: String,
    category_status: &str,
) -> Result<Envelope<CategoryReply>, ApiError> {
    let mut request = tonic::Request::new(SetCategoryStatusRequest {
        category_id,
        category_status: category_status.to_owned(),
    });
    attach_audit_metadata(&mut request, current, ip, headers);

    let reply = state
        .catalog
        .clone()
        .set_category_status(request)
        .await?
        .into_inner();

    category_reply(reply.status, reply.category)
}

pub async fn delete_category(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(category_id): Path<String>,
) -> Result<Envelope<()>, ApiError> {
    let mut request = tonic::Request::new(DeleteCategoryRequest { category_id });
    attach_audit_metadata(&mut request, &current, ip, &headers);

    let reply = state
        .catalog
        .clone()
        .delete_category(request)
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

fn category_reply(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    category: Option<CategoryItem>,
) -> Result<Envelope<CategoryReply>, ApiError> {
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

    let Some(category) = category else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少类目（category）",
        ));
    };

    Ok(Envelope::ok(to_reply(category)))
}

fn to_reply(item: CategoryItem) -> CategoryReply {
    CategoryReply {
        id: item.id,
        parent_id: item.parent_id,
        name: item.name,
        sort_order: item.sort_order,
        status: item.category_status,
        child_count: item.child_count,
        product_count: item.product_count,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}
