use crate::grpc::BusinessStatus;
use crate::grpc::catalog::MerchantProductDetail;
use crate::transport::error::ApiError;
use crate::transport::response::Envelope;

use super::types::{
    ProductAttributeReply, ProductBrandReply, ProductCategoryReply, ProductDetailImageReply,
    ProductDetailReply, ProductSkuReply, ProductSpecValueReply,
};

pub(super) fn product_detail_response(
    status: Option<crate::grpc::catalog::BusinessStatus>,
    product: Option<MerchantProductDetail>,
) -> Result<Envelope<ProductDetailReply>, ApiError> {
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

    let Some(product) = product else {
        return Err(ApiError::internal(
            "商品服务（catalog）返回的数据缺少商品（product）",
        ));
    };

    Ok(Envelope::ok(to_detail_reply(product)))
}

pub fn to_detail_reply(product: MerchantProductDetail) -> ProductDetailReply {
    let brand = if product.brand_id.is_empty() {
        None
    } else {
        Some(ProductBrandReply {
            id: product.brand_id,
            name: product.brand_name,
        })
    };

    ProductDetailReply {
        id: product.id,
        shop_id: product.shop_id,
        category: ProductCategoryReply {
            id: product.category_id,
            name: product.category_name,
        },
        brand,
        name: product.name,
        subtitle: product.subtitle,
        description: product.description,
        status: product.product_status,
        archived: product.archived,
        forced_off_shelf: product.forced_off_shelf,
        forced_off_shelf_reason: product.forced_off_shelf_reason,
        forced_off_shelf_at: product.forced_off_shelf_at,
        forced_off_shelf_by: product.forced_off_shelf_by,
        images: product
            .images
            .into_iter()
            .map(|image| ProductDetailImageReply {
                image_key: image.image_key,
                image_url: image.image_url,
                sort_order: image.sort_order,
                is_cover: image.is_cover,
            })
            .collect(),
        skus: product
            .skus
            .into_iter()
            .map(|sku| ProductSkuReply {
                id: sku.id,
                sku_code: sku.sku_code,
                spec_values: sku
                    .spec_values
                    .into_iter()
                    .map(|spec| ProductSpecValueReply {
                        group_id: spec.group_id,
                        group_name: spec.group_name,
                        value_id: spec.value_id,
                        value: spec.value,
                    })
                    .collect(),
                price_cents: sku.price_cents,
                original_price_cents: sku.original_price_cents,
                status: sku.sku_status,
            })
            .collect(),
        attributes: product
            .attributes
            .into_iter()
            .map(|attribute| ProductAttributeReply {
                attribute_id: attribute.attribute_id,
                name: attribute.name,
                input_type: attribute.input_type,
                value: attribute.value,
            })
            .collect(),
        created_at: product.created_at,
        updated_at: product.updated_at,
    }
}
