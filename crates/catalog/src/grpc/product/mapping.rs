use crate::grpc::common::{attribute_input_type_label, product_status_label, sku_status_label};
use crate::grpc::{
    MerchantProductAttribute, MerchantProductDetail, MerchantProductImage, MerchantProductSku,
    MerchantProductSpecValue, PublicProductAttribute, PublicProductDetail, PublicProductImage,
    PublicProductSku, PublicProductSpecValue,
};
use crate::service::product::{ProductDetail, PublicProductDetail as PublicProductDetailData};
use media::MediaStore;

pub fn to_product_detail(media: &MediaStore, detail: ProductDetail) -> MerchantProductDetail {
    let product = detail.product;
    let forced_off_shelf = product.forced_off_shelf_at.is_some();
    let forced_off_shelf_at = product
        .forced_off_shelf_at
        .map(|value| value.to_rfc3339())
        .unwrap_or_default();
    let forced_off_shelf_by = product
        .forced_off_shelf_by
        .map(|value| value.to_string())
        .unwrap_or_default();
    let forced_off_shelf_reason = product.forced_off_shelf_reason.clone().unwrap_or_default();

    MerchantProductDetail {
        id: product.id.to_string(),
        shop_id: product.shop_id.to_string(),
        category_id: product.category_id.to_string(),
        category_name: detail.category_name,
        brand_id: product
            .brand_id
            .map(|id| id.to_string())
            .unwrap_or_default(),
        brand_name: detail.brand_name.unwrap_or_default(),
        name: product.name,
        subtitle: product.subtitle.unwrap_or_default(),
        description: product.description.unwrap_or_default(),
        product_status: product_status_label(product.status).to_owned(),
        archived: detail.archived,
        images: detail
            .images
            .into_iter()
            .map(|image| MerchantProductImage {
                image_url: media.public_url(&image.image_key),
                image_key: image.image_key,
                sort_order: image.sort_order,
                is_cover: image.is_cover,
            })
            .collect(),
        skus: detail
            .skus
            .into_iter()
            .map(|sku| MerchantProductSku {
                id: sku.id.to_string(),
                sku_code: sku.sku_code.unwrap_or_default(),
                spec_values: sku
                    .spec_values
                    .into_iter()
                    .map(|spec| MerchantProductSpecValue {
                        group_id: spec.group_id.to_string(),
                        group_name: spec.group_name,
                        value_id: spec.value_id.to_string(),
                        value: spec.value,
                    })
                    .collect(),
                price_cents: sku.price_cents,
                original_price_cents: sku.original_price_cents,
                sku_status: sku_status_label(sku.status).to_owned(),
            })
            .collect(),
        attributes: detail
            .attributes
            .into_iter()
            .map(|attribute| MerchantProductAttribute {
                attribute_id: attribute.attribute_id.to_string(),
                name: attribute.name,
                input_type: attribute_input_type_label(attribute.input_type).to_owned(),
                value: attribute.value,
            })
            .collect(),
        created_at: product.created_at.to_rfc3339(),
        updated_at: product.updated_at.to_rfc3339(),
        forced_off_shelf,
        forced_off_shelf_reason,
        forced_off_shelf_at,
        forced_off_shelf_by,
    }
}

pub fn to_public_product_detail(
    media: &MediaStore,
    detail: PublicProductDetailData,
) -> PublicProductDetail {
    let product = detail.product;

    PublicProductDetail {
        id: product.id.to_string(),
        shop_id: product.shop_id.to_string(),
        category_id: product.category_id.to_string(),
        category_name: detail.category_name,
        name: product.name,
        subtitle: product.subtitle.unwrap_or_default(),
        description: product.description.unwrap_or_default(),
        images: detail
            .images
            .into_iter()
            .map(|image| PublicProductImage {
                image_url: media.public_url(&image.image_key),
                image_key: image.image_key,
                sort_order: image.sort_order,
                is_cover: image.is_cover,
            })
            .collect(),
        skus: detail
            .skus
            .into_iter()
            .map(|sku| PublicProductSku {
                id: sku.id.to_string(),
                spec_values: sku
                    .spec_values
                    .into_iter()
                    .map(|spec| PublicProductSpecValue {
                        group_name: spec.group_name,
                        value: spec.value,
                    })
                    .collect(),
                price_cents: sku.price_cents,
                original_price_cents: sku.original_price_cents,
            })
            .collect(),
        attributes: detail
            .attributes
            .into_iter()
            .map(|attribute| PublicProductAttribute {
                name: attribute.name,
                value: attribute.value,
            })
            .collect(),
        created_at: product.created_at.to_rfc3339(),
        updated_at: product.updated_at.to_rfc3339(),
    }
}
