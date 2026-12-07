use crate::grpc::common::non_empty;
use crate::grpc::{CreateProductAttribute, CreateProductImage, CreateProductSku};
use crate::service::product::{
    CreateProductAttributeInput, CreateProductImageInput, CreateProductSkuInput,
};

pub(super) fn to_image_input(image: CreateProductImage) -> CreateProductImageInput {
    CreateProductImageInput {
        image_key: image.image_key,
        sort_order: image.sort_order,
        is_cover: image.is_cover,
    }
}

pub(super) fn to_sku_input(sku: CreateProductSku) -> CreateProductSkuInput {
    CreateProductSkuInput {
        sku_code: non_empty(sku.sku_code),
        spec_value_ids: sku.spec_value_ids,
        price_cents: sku.price_cents,
        original_price_cents: sku.original_price_cents,
    }
}

pub(super) fn to_attribute_input(attribute: CreateProductAttribute) -> CreateProductAttributeInput {
    CreateProductAttributeInput {
        attribute_id: attribute.attribute_id,
        option_id: non_empty(attribute.option_id),
        value_text: non_empty(attribute.value_text),
    }
}
