use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct CreateProductBody {
    pub category_id: String,
    #[serde(default)]
    pub brand_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub images: Vec<CreateProductImageBody>,
    #[serde(default)]
    pub skus: Vec<CreateProductSkuBody>,
    #[serde(default)]
    pub attributes: Vec<CreateProductAttributeBody>,
}

#[derive(Deserialize)]
pub struct CreateProductImageBody {
    pub image_key: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub is_cover: bool,
}

#[derive(Deserialize)]
pub struct CreateProductSkuBody {
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub spec_value_ids: Vec<String>,
    pub price_cents: i32,
    #[serde(default)]
    pub original_price_cents: Option<i32>,
}

#[derive(Deserialize)]
pub struct CreateProductAttributeBody {
    pub attribute_id: String,
    #[serde(default)]
    pub option_id: Option<String>,
    #[serde(default)]
    pub value_text: Option<String>,
}

#[derive(Serialize)]
pub struct ProductReply {
    pub id: String,
    pub shop_id: String,
    pub category_id: String,
    pub brand_id: String,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 创建商品：shop_id 从 identity 查，商品字段写进 catalog。
///
/// 权限中间件已经查过一次 GetMerchant；这里为了拿 shop_id 再查一次，
/// 以后可以把 shop_id 放进 CurrentUser，省掉这一跳。

#[derive(Serialize)]
pub struct ProductImageReply {
    pub image_key: String,
    pub image_url: String,
}

/// 上传商品图片：先拿 key / url，再把它放进创建商品的 images 列表。

#[derive(Serialize)]
pub struct ProductStatusReply {
    pub id: String,
    pub status: String,
}

#[derive(Deserialize)]
pub struct ListProductsQuery {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub archived: Option<bool>,
    /// 商品名 / 副标题 / SKU 编码
    #[serde(default)]
    pub keyword: String,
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
pub struct ProductListReply {
    pub items: Vec<ProductListItemReply>,
}

#[derive(Serialize)]
pub struct ProductListItemReply {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub status: String,
    pub archived: bool,
    pub cover_image_url: String,
    pub min_price_cents: i32,
    pub max_price_cents: i32,
    pub sku_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct ProductDetailReply {
    pub id: String,
    pub shop_id: String,
    pub category: ProductCategoryReply,
    pub brand: Option<ProductBrandReply>,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    pub status: String,
    pub archived: bool,
    pub forced_off_shelf: bool,
    pub forced_off_shelf_reason: String,
    pub forced_off_shelf_at: String,
    pub forced_off_shelf_by: String,
    pub images: Vec<ProductDetailImageReply>,
    pub skus: Vec<ProductSkuReply>,
    pub attributes: Vec<ProductAttributeReply>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct ProductCategoryReply {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct ProductBrandReply {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct ProductDetailImageReply {
    pub image_key: String,
    pub image_url: String,
    pub sort_order: i32,
    pub is_cover: bool,
}

#[derive(Serialize)]
pub struct ProductSkuReply {
    pub id: String,
    pub sku_code: String,
    pub spec_values: Vec<ProductSpecValueReply>,
    pub price_cents: i32,
    pub original_price_cents: Option<i32>,
    pub status: String,
}

#[derive(Serialize)]
pub struct ProductSpecValueReply {
    pub group_id: String,
    pub group_name: String,
    pub value_id: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct ProductAttributeReply {
    pub attribute_id: String,
    pub name: String,
    pub input_type: String,
    pub value: String,
}

#[derive(Deserialize)]
pub struct UpdateProductBody {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 不传 = 不改；传空串 = 清空
    #[serde(default)]
    pub brand_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ReplaceAttributesBody {
    #[serde(default)]
    pub attributes: Vec<CreateProductAttributeBody>,
}

#[derive(Deserialize)]
pub struct ReplaceImagesBody {
    #[serde(default)]
    pub images: Vec<CreateProductImageBody>,
}

#[derive(Deserialize)]
pub struct AddSkuBody {
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub spec_value_ids: Vec<String>,
    pub price_cents: i32,
    #[serde(default)]
    pub original_price_cents: Option<i32>,
}

#[derive(Deserialize)]
pub struct UpdateSkuBody {
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateSkuPriceBody {
    #[serde(default)]
    pub price_cents: Option<i32>,
    /// 0 = 清空划线价
    #[serde(default)]
    pub original_price_cents: Option<i32>,
}
