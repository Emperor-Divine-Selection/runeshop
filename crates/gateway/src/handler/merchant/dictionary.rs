use axum::extract::{Path, State};
use common::response::Meta;
use serde::{Deserialize, Serialize};

use crate::{
    grpc::BusinessStatus,
    grpc::catalog::{
        AttributeItem, BrandItem, ListAttributesRequest, ListBrandsRequest,
        ListMerchantCategoriesRequest, ListSpecGroupsRequest, MerchantCategoryNode, SpecGroupItem,
    },
    state::GatewayState,
    transport::error::ApiError,
    transport::extract::ApiQuery,
    transport::response::Envelope,
};

#[derive(Serialize)]
pub struct CategoryNodeReply {
    pub id: String,
    pub name: String,
    pub sort_order: i32,
    pub is_leaf: bool,
    pub children: Vec<CategoryNodeReply>,
}

pub async fn list_categories(
    State(state): State<GatewayState>,
) -> Result<Envelope<Vec<CategoryNodeReply>>, ApiError> {
    let request = tonic::Request::new(ListMerchantCategoriesRequest {});

    let reply = state
        .catalog
        .clone()
        .list_merchant_categories(request)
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
        reply.categories.into_iter().map(to_category_node).collect(),
    ))
}

#[derive(Deserialize)]
pub struct BrandListQuery {
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize)]
pub struct BrandOptionReply {
    pub id: String,
    pub name: String,
    pub logo_url: String,
    pub sort_order: i32,
}

pub async fn list_brands(
    State(state): State<GatewayState>,
    ApiQuery(query): ApiQuery<BrandListQuery>,
) -> Result<Envelope<Vec<BrandOptionReply>>, ApiError> {
    let request = tonic::Request::new(ListBrandsRequest {
        status: "active".to_owned(),
        page: query.page.unwrap_or(1),
        page_size: query.page_size.unwrap_or(20),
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
        reply.brands.into_iter().map(to_brand_option).collect(),
        meta,
    ))
}

#[derive(Serialize)]
pub struct SpecValueOptionReply {
    pub id: String,
    pub value: String,
    pub sort_order: i32,
}

#[derive(Serialize)]
pub struct SpecGroupOptionReply {
    pub id: String,
    pub name: String,
    pub sort_order: i32,
    pub values: Vec<SpecValueOptionReply>,
}

pub async fn list_spec_groups(
    State(state): State<GatewayState>,
) -> Result<Envelope<Vec<SpecGroupOptionReply>>, ApiError> {
    let request = tonic::Request::new(ListSpecGroupsRequest {});

    let reply = state
        .catalog
        .clone()
        .list_spec_groups(request)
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
        reply.groups.into_iter().map(to_spec_group_option).collect(),
    ))
}

#[derive(Serialize)]
pub struct AttributeOptionOptionReply {
    pub id: String,
    pub value: String,
    pub sort_order: i32,
}

#[derive(Serialize)]
pub struct AttributeOptionReply {
    pub id: String,
    pub name: String,
    pub input_type: String,
    pub is_required: bool,
    pub sort_order: i32,
    pub options: Vec<AttributeOptionOptionReply>,
}

pub async fn list_attributes(
    State(state): State<GatewayState>,
    Path(category_id): Path<String>,
) -> Result<Envelope<Vec<AttributeOptionReply>>, ApiError> {
    let request = tonic::Request::new(ListAttributesRequest { category_id });

    let reply = state
        .catalog
        .clone()
        .list_attributes(request)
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
        reply
            .attributes
            .into_iter()
            .map(to_attribute_option)
            .collect(),
    ))
}

fn to_category_node(node: MerchantCategoryNode) -> CategoryNodeReply {
    CategoryNodeReply {
        id: node.id,
        name: node.name,
        sort_order: node.sort_order,
        is_leaf: node.is_leaf,
        children: node.children.into_iter().map(to_category_node).collect(),
    }
}

fn to_brand_option(item: BrandItem) -> BrandOptionReply {
    BrandOptionReply {
        id: item.id,
        name: item.name,
        logo_url: item.logo_url,
        sort_order: item.sort_order,
    }
}

fn to_spec_group_option(item: SpecGroupItem) -> SpecGroupOptionReply {
    SpecGroupOptionReply {
        id: item.id,
        name: item.name,
        sort_order: item.sort_order,
        values: item
            .values
            .into_iter()
            .map(|value| SpecValueOptionReply {
                id: value.id,
                value: value.value,
                sort_order: value.sort_order,
            })
            .collect(),
    }
}

fn to_attribute_option(item: AttributeItem) -> AttributeOptionReply {
    AttributeOptionReply {
        id: item.id,
        name: item.name,
        input_type: item.input_type,
        is_required: item.is_required,
        sort_order: item.sort_order,
        options: item
            .options
            .into_iter()
            .map(|option| AttributeOptionOptionReply {
                id: option.id,
                value: option.value,
                sort_order: option.sort_order,
            })
            .collect(),
    }
}
