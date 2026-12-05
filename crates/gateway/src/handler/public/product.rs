use axum::extract::{Path, Query, State};
use common::code::ApiCode;
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::catalog::{GetPublicProductRequest, ListPublicProductsRequest},
    grpc::{BusinessStatus, GetShopRequest},
    state::GatewayState,
    transport::error::ApiError,
    transport::response::Envelope,
};

#[derive(Deserialize)]
pub struct ListPublicProductsQuery {
    #[serde(default)]
    pub category_id: String,
    #[serde(default = "default_page")]
    pub page: i32,
    #[serde(default = "default_page_size")]
    pub page_size: i32,
}

fn default_page() -> i32 {
    1
}

fn default_page_size() -> i32 {
    20
}

#[derive(Serialize)]
pub struct PublicProductListReply {
    pub items: Vec<PublicProductListItemReply>,
}

#[derive(Serialize)]
pub struct PublicProductListItemReply {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub cover_image_url: String,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
}

pub async fn list_products(
    State(state): State<GatewayState>,
    Query(query): Query<ListPublicProductsQuery>,
) -> Result<Envelope<PublicProductListReply>, ApiError> {
    let request = tonic::Request::new(ListPublicProductsRequest {
        category_id: query.category_id,
        page: query.page,
        page_size: query.page_size,
    });

    let reply = state
        .catalog
        .clone()
        .list_public_products(request)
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

    let items = reply
        .items
        .into_iter()
        .map(|item| PublicProductListItemReply {
            id: item.id,
            name: item.name,
            subtitle: item.subtitle,
            cover_image_url: item.cover_image_url,
            min_price_cents: item.min_price_cents,
            max_price_cents: item.max_price_cents,
        })
        .collect();

    let meta = Meta {
        total: Some(reply.total as u64),
        page: Some(reply.page as u64),
        page_size: Some(reply.page_size as u64),
    };

    Ok(Envelope::ok_with_meta(
        PublicProductListReply { items },
        meta,
    ))
}

#[derive(Serialize)]
pub struct PublicProductDetailReply {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    pub category: PublicCategoryReply,
    pub shop: PublicShopReply,
    pub images: Vec<PublicProductImageReply>,
    pub skus: Vec<PublicProductSkuReply>,
    pub attributes: Vec<PublicProductAttributeReply>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct PublicCategoryReply {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct PublicShopReply {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct PublicProductImageReply {
    pub image_key: String,
    pub image_url: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Serialize)]
pub struct PublicProductSkuReply {
    pub id: String,
    pub spec_values: Vec<PublicProductSpecValueReply>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
}

#[derive(Serialize)]
pub struct PublicProductSpecValueReply {
    pub group_name: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct PublicProductAttributeReply {
    pub name: String,
    pub value: String,
}

pub async fn get_product(
    State(state): State<GatewayState>,
    Path(product_id): Path<String>,
) -> Result<Envelope<PublicProductDetailReply>, ApiError> {
    let request = tonic::Request::new(GetPublicProductRequest { product_id });

    let reply = state
        .catalog
        .clone()
        .get_public_product(request)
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

    let Some(product) = reply.product else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少商品（product）",
        ));
    };

    let Some(shop) = fetch_active_shop(&state, &product.shop_id).await? else {
        return Ok(Envelope::business(BusinessStatus {
            code: ApiCode::StateChanged as i32,
            message: "商品不存在".to_owned(),
        }));
    };

    Ok(Envelope::ok(PublicProductDetailReply {
        id: product.id,
        name: product.name,
        subtitle: product.subtitle,
        description: product.description,
        category: PublicCategoryReply {
            id: product.category_id,
            name: product.category_name,
        },
        shop: PublicShopReply {
            id: shop.id,
            name: shop.name,
        },
        images: product
            .images
            .into_iter()
            .map(|image| PublicProductImageReply {
                image_key: image.image_key,
                image_url: image.image_url,
                sort_order: image.sort_order,
                is_cover: image.is_cover,
            })
            .collect(),
        skus: product
            .skus
            .into_iter()
            .map(|sku| PublicProductSkuReply {
                id: sku.id,
                spec_values: sku
                    .spec_values
                    .into_iter()
                    .map(|spec| PublicProductSpecValueReply {
                        group_name: spec.group_name,
                        value: spec.value,
                    })
                    .collect(),
                price_cents: sku.price_cents,
                original_price_cents: sku.original_price_cents,
            })
            .collect(),
        attributes: product
            .attributes
            .into_iter()
            .map(|attribute| PublicProductAttributeReply {
                name: attribute.name,
                value: attribute.value,
            })
            .collect(),
        created_at: product.created_at,
        updated_at: product.updated_at,
    }))
}

struct ActiveShop {
    id: String,
    name: String,
}

async fn fetch_active_shop(
    state: &GatewayState,
    shop_id: &str,
) -> Result<Option<ActiveShop>, ApiError> {
    let mut identity = state.identity.clone();

    let reply = identity
        .get_shop(GetShopRequest {
            shop_id: shop_id.to_owned(),
        })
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

    let Some(shop) = reply.shop else {
        return Err(ApiError::internal(
            "身份服务（identity）返回的数据缺少店铺（shop）",
        ));
    };
    if shop.status != "active" {
        return Ok(None);
    }

    Ok(Some(ActiveShop {
        id: shop.id,
        name: shop.name,
    }))
}
