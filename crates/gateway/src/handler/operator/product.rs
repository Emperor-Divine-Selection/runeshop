use std::collections::HashMap;

use axum::{
    Extension,
    extract::{Path, State},
};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::catalog::{
        AllowPublishProductRequest, ForceOffShelfProductRequest, GetOperatorProductRequest,
        ListOperatorProductsRequest, ListProductModerationLogsRequest, MerchantProductDetail,
    },
    grpc::{GetShopRequest, GetShopsRequest},
    handler::merchant::{ProductDetailReply, to_detail_reply},
    middleware::CurrentUser,
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::{ApiJson, ApiQuery},
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct ProductListQuery {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub shop_id: String,
    #[serde(default)]
    pub archived: bool,
    /// 商品名 / 副标题 / SKU 编码
    #[serde(default)]
    pub keyword: String,
    #[serde(default = "default_page")]
    pub page: i32,
    #[serde(default = "default_page_size")]
    pub page_size: i32,
}

#[derive(Serialize)]
pub struct ProductListItemReply {
    pub id: String,
    pub shop_id: String,
    pub shop_name: String,
    pub shop_logo_url: String,
    pub name: String,
    pub subtitle: String,
    pub status: String,
    pub archived: bool,
    pub forced_off_shelf: bool,
    pub cover_image_url: String,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
    pub sku_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct OperatorProductDetailReply {
    #[serde(flatten)]
    pub product: ProductDetailReply,
    pub shop_name: String,
    pub shop_logo_url: String,
    pub shop_description: String,
}

#[derive(Deserialize)]
pub struct ForceOffShelfBody {
    pub reason: String,
}

#[derive(Deserialize)]
pub struct ModerationLogQuery {
    #[serde(default = "default_page")]
    pub page: i32,
    #[serde(default = "default_page_size")]
    pub page_size: i32,
}

#[derive(Serialize)]
pub struct ModerationLogReply {
    pub id: String,
    pub product_id: String,
    pub shop_id: String,
    pub operator_id: String,
    pub action: String,
    pub reason: String,
    pub created_at: String,
}

fn default_page() -> i32 {
    1
}

fn default_page_size() -> i32 {
    20
}

pub async fn list_products(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<ProductListQuery>,
) -> Result<Envelope<Vec<ProductListItemReply>>, ApiError> {
    let reply = state
        .catalog
        .clone()
        .list_operator_products(tonic::Request::new(ListOperatorProductsRequest {
            status: query.status,
            shop_id: query.shop_id,
            archived: query.archived,
            keyword: query.keyword,
            page: query.page,
            page_size: query.page_size,
        }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(crate::grpc::BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let shop_ids = reply
        .items
        .iter()
        .map(|item| item.shop_id.clone())
        .collect::<Vec<_>>();
    let shop_map = load_shops(&state, shop_ids).await?;

    let items = reply
        .items
        .into_iter()
        .map(|item| {
            let (shop_name, shop_logo_url) = shop_map
                .get(&item.shop_id)
                .cloned()
                .unwrap_or_else(|| (String::new(), String::new()));

            ProductListItemReply {
                id: item.id,
                shop_id: item.shop_id,
                shop_name,
                shop_logo_url,
                name: item.name,
                subtitle: item.subtitle,
                status: item.product_status,
                archived: item.archived,
                forced_off_shelf: item.forced_off_shelf,
                cover_image_url: item.cover_image_url,
                min_price_cents: item.min_price_cents,
                max_price_cents: item.max_price_cents,
                sku_count: item.sku_count,
                created_at: item.created_at,
                updated_at: item.updated_at,
            }
        })
        .collect();

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(items, meta))
}

pub async fn get_product(
    State(state): State<GatewayState>,
    Path(product_id): Path<String>,
) -> Result<Envelope<OperatorProductDetailReply>, ApiError> {
    let reply = state
        .catalog
        .clone()
        .get_operator_product(tonic::Request::new(GetOperatorProductRequest {
            product_id,
        }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(crate::grpc::BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let Some(product) = reply.product else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少商品（product）",
        ));
    };

    product_detail_response(&state, product).await
}

pub async fn force_off_shelf(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(product_id): Path<String>,
    ApiJson(body): ApiJson<ForceOffShelfBody>,
) -> Result<Envelope<OperatorProductDetailReply>, ApiError> {
    let reply = state
        .catalog
        .clone()
        .force_off_shelf_product(tonic::Request::new(ForceOffShelfProductRequest {
            product_id,
            operator_id: current.id,
            reason: body.reason,
        }))
        .await?
        .into_inner();

    product_response(&state, reply.status, reply.product).await
}

pub async fn allow_publish(
    State(state): State<GatewayState>,
    Extension(current): Extension<CurrentUser>,
    Path(product_id): Path<String>,
) -> Result<Envelope<OperatorProductDetailReply>, ApiError> {
    let reply = state
        .catalog
        .clone()
        .allow_publish_product(tonic::Request::new(AllowPublishProductRequest {
            product_id,
            operator_id: current.id,
        }))
        .await?
        .into_inner();

    product_response(&state, reply.status, reply.product).await
}

pub async fn list_moderation_logs(
    State(state): State<GatewayState>,
    Path(product_id): Path<String>,
    ApiQuery(query): ApiQuery<ModerationLogQuery>,
) -> Result<Envelope<Vec<ModerationLogReply>>, ApiError> {
    let reply = state
        .catalog
        .clone()
        .list_product_moderation_logs(tonic::Request::new(ListProductModerationLogsRequest {
            product_id,
            page: query.page,
            page_size: query.page_size,
        }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(crate::grpc::BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let meta = Meta {
        total: Some(reply.total),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    let logs = reply
        .logs
        .into_iter()
        .map(|log| ModerationLogReply {
            id: log.id,
            product_id: log.product_id,
            shop_id: log.shop_id,
            operator_id: log.operator_id,
            action: log.action,
            reason: log.reason,
            created_at: log.created_at,
        })
        .collect();

    Ok(Envelope::ok_with_meta(logs, meta))
}

async fn product_response(
    state: &GatewayState,
    status: Option<crate::grpc::catalog::BusinessStatus>,
    product: Option<MerchantProductDetail>,
) -> Result<Envelope<OperatorProductDetailReply>, ApiError> {
    let Some(status) = status else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(Envelope::business(crate::grpc::BusinessStatus {
            code: status.code,
            message: status.message,
        }));
    }

    let Some(product) = product else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少商品（product）",
        ));
    };

    product_detail_response(state, product).await
}

async fn product_detail_response(
    state: &GatewayState,
    product: MerchantProductDetail,
) -> Result<Envelope<OperatorProductDetailReply>, ApiError> {
    let shop_id = product.shop_id.clone();
    let detail = to_detail_reply(product);

    let shop = load_shop(state, &shop_id).await?;
    let (shop_name, shop_logo_url, shop_description) =
        shop.unwrap_or_else(|| (String::new(), String::new(), String::new()));

    Ok(Envelope::ok(OperatorProductDetailReply {
        product: detail,
        shop_name,
        shop_logo_url,
        shop_description,
    }))
}

async fn load_shop(
    state: &GatewayState,
    shop_id: &str,
) -> Result<Option<(String, String, String)>, ApiError> {
    let reply = state
        .identity
        .clone()
        .get_shop(tonic::Request::new(GetShopRequest {
            shop_id: shop_id.to_owned(),
        }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(None);
    }

    Ok(reply
        .shop
        .map(|shop| (shop.name, shop.logo_url, shop.description)))
}

async fn load_shops(
    state: &GatewayState,
    shop_ids: Vec<String>,
) -> Result<HashMap<String, (String, String)>, ApiError> {
    let mut unique = shop_ids;
    unique.sort();
    unique.dedup();
    if unique.is_empty() {
        return Ok(HashMap::new());
    }

    let reply = state
        .identity
        .clone()
        .get_shops(tonic::Request::new(GetShopsRequest { shop_ids: unique }))
        .await?
        .into_inner();

    let Some(status) = reply.status else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少状态字段（status）",
        ));
    };
    if status.code != 0 {
        return Ok(HashMap::new());
    }

    Ok(reply
        .shops
        .into_iter()
        .map(|shop| (shop.id, (shop.name, shop.logo_url)))
        .collect())
}
