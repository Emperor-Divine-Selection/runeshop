use sea_orm::entity::prelude::DateTimeWithTimeZone;
use uuid::Uuid;

use crate::model::products::Model;
use crate::model::sea_orm_active_enums::{AttributeInputType, ProductStatus, SkuStatus};

#[derive(Debug)]
pub struct CreateProductInput {
    pub category_id: String,
    pub brand_id: Option<String>,
    pub name: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub images: Vec<CreateProductImageInput>,
    pub skus: Vec<CreateProductSkuInput>,
    pub attributes: Vec<CreateProductAttributeInput>,
}

#[derive(Debug)]
pub struct CreateProductImageInput {
    pub image_key: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Debug)]
pub struct CreateProductSkuInput {
    pub sku_code: Option<String>,
    pub spec_value_ids: Vec<String>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
}

#[derive(Debug)]
pub struct CreateProductAttributeInput {
    pub attribute_id: String,
    pub option_id: Option<String>,
    pub value_text: Option<String>,
}

#[derive(Debug)]
pub struct UpdateProductInput {
    pub name: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    /// `None` = 不修改；`Some("")` = 清空品牌
    pub brand_id: Option<String>,
}

#[derive(Debug)]
pub struct UpdateSkuInput {
    pub sku_code: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug)]
pub struct UpdateSkuPriceInput {
    /// `None` = 不修改
    pub price_cents: Option<i32>,
    /// `None` = 不修改；`Some(0)` = 清空划线价
    pub original_price_cents: Option<i32>,
}

#[derive(Debug)]
pub struct ListProductsInput {
    pub status: Option<String>,
    pub archived: Option<bool>,
    pub keyword: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Debug)]
pub struct ListOperatorProductsInput {
    pub status: Option<String>,
    pub shop_id: Option<String>,
    pub archived: bool,
    pub keyword: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Debug)]
pub struct ProductList {
    pub items: Vec<ProductListItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct ProductListItem {
    pub id: Uuid,
    pub shop_id: Uuid,
    pub name: String,
    pub subtitle: Option<String>,
    pub status: ProductStatus,
    pub archived: bool,
    pub forced_off_shelf: bool,
    pub cover_image_key: Option<String>,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
    pub sku_count: i64,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Debug)]
pub struct ProductDetail {
    pub product: Model,
    pub archived: bool,
    pub category_name: String,
    pub brand_name: Option<String>,
    pub images: Vec<ProductImageDetail>,
    pub skus: Vec<ProductSkuDetail>,
    pub attributes: Vec<ProductAttributeDetail>,
}

#[derive(Debug)]
pub struct ProductImageDetail {
    pub image_key: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Debug)]
pub struct ProductSkuDetail {
    pub id: Uuid,
    pub sku_code: Option<String>,
    pub spec_values: Vec<ProductSpecValueDetail>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
    pub status: SkuStatus,
}

#[derive(Debug)]
pub struct ProductSpecValueDetail {
    pub group_id: Uuid,
    pub group_name: String,
    pub value_id: Uuid,
    pub value: String,
}

#[derive(Debug)]
pub struct ProductAttributeDetail {
    pub attribute_id: Uuid,
    pub name: String,
    pub input_type: AttributeInputType,
    pub value: String,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct ListPublicProductsInput {
    pub category_id: Option<String>,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Debug)]
pub struct PublicProductList {
    pub items: Vec<PublicProductListItem>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug)]
pub struct PublicProductListItem {
    pub id: Uuid,
    pub name: String,
    pub subtitle: Option<String>,
    pub cover_image_key: Option<String>,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
}

#[derive(Debug)]
pub struct PublicProductDetail {
    pub product: Model,
    pub category_name: String,
    pub images: Vec<ProductImageDetail>,
    pub skus: Vec<PublicSkuDetail>,
    pub attributes: Vec<PublicAttributeDetail>,
}

#[derive(Debug)]
pub struct PublicSkuDetail {
    pub id: Uuid,
    pub spec_values: Vec<PublicSpecValueDetail>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
}

#[derive(Debug)]
pub struct PublicSpecValueDetail {
    pub group_name: String,
    pub value: String,
}

#[derive(Debug)]
pub struct PublicAttributeDetail {
    pub name: String,
    pub value: String,
    pub sort_order: i32,
}
