use std::collections::HashMap;

use sea_orm::DatabaseConnection;
use uuid::Uuid;

use crate::model::categories::Model as CategoryModel;
use crate::model::sea_orm_active_enums::SkuStatus;
use crate::service::category as category_rules;
use crate::service::error::ServiceError;
use crate::store::{category, product, product_attribute_value, product_image, product_sku};

use super::read::{build_attribute_details, build_sku_details};
use super::support::{normalize_optional, normalize_page_size, parse_uuid};
use super::types::{
    ListPublicProductsInput, ProductImageDetail, PublicAttributeDetail, PublicProductDetail,
    PublicProductList, PublicProductListItem, PublicSkuDetail, PublicSpecValueDetail,
};

pub async fn list_public_products(
    db: &DatabaseConnection,
    input: ListPublicProductsInput,
) -> Result<PublicProductList, ServiceError> {
    if input.page < 1 {
        return Err(ServiceError::InvalidParams("页码必须大于 0".to_owned()));
    }

    let page = input.page as u64;
    let page_size = normalize_page_size(input.page_size);

    let categories = category::find_all(db).await?;
    let active_ids = categories
        .iter()
        .filter(|category| category_rules::effective_active(&categories, category.id))
        .map(|category| category.id)
        .collect::<Vec<_>>();

    let category_ids = match normalize_optional(input.category_id) {
        Some(raw) => {
            let root_id = parse_uuid(&raw, "类目编号")?;
            if !active_ids.contains(&root_id) {
                return Err(ServiceError::InvalidParams("类目不存在或已停用".to_owned()));
            }
            collect_category_ids(&categories, root_id)
                .into_iter()
                .filter(|id| active_ids.contains(id))
                .collect::<Vec<_>>()
        }
        None => active_ids,
    };

    let products = product::list_public(db, &category_ids, page, page_size).await?;
    let total = product::count_public(db, &category_ids).await?;

    let product_ids = products
        .iter()
        .map(|product| product.id)
        .collect::<Vec<_>>();
    let covers = product_image::find_covers_by_product_ids(db, &product_ids).await?;
    let aggregates =
        product_sku::aggregate_by_product_ids(db, &product_ids, Some(SkuStatus::OnSale)).await?;

    let cover_map = covers
        .into_iter()
        .map(|image| (image.product_id, image.image_key))
        .collect::<HashMap<_, _>>();
    let aggregate_map = aggregates
        .into_iter()
        .map(|aggregate| (aggregate.product_id, aggregate))
        .collect::<HashMap<_, _>>();

    let items = products
        .into_iter()
        .map(|product| {
            let aggregate = aggregate_map.get(&product.id);
            PublicProductListItem {
                id: product.id,
                name: product.name,
                subtitle: product.subtitle,
                cover_image_key: cover_map.get(&product.id).cloned(),
                min_price_cents: aggregate.map(|item| item.min_price_cents).unwrap_or(0),
                max_price_cents: aggregate.map(|item| item.max_price_cents).unwrap_or(0),
            }
        })
        .collect();

    Ok(PublicProductList {
        items,
        total,
        page: page as u32,
        page_size: page_size as u32,
    })
}

pub async fn get_public_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
) -> Result<PublicProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_public_by_id(db, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    let categories = category::find_all(db).await?;
    let category = categories
        .iter()
        .find(|item| item.id == product.category_id)
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;
    if !category_rules::effective_active(&categories, category.id) {
        return Err(ServiceError::StateChanged("商品不存在".to_owned()));
    }

    let images = product_image::find_by_product(db, product.id)
        .await?
        .into_iter()
        .map(|image| ProductImageDetail {
            image_key: image.image_key,
            sort_order: image.sort_order,
            is_cover: image.is_cover,
        })
        .collect();

    let skus = product_sku::find_by_product(db, product.id, Some(SkuStatus::OnSale)).await?;
    let skus = build_sku_details(db, skus)
        .await?
        .into_iter()
        .map(|sku| PublicSkuDetail {
            id: sku.id,
            spec_values: sku
                .spec_values
                .into_iter()
                .map(|spec| PublicSpecValueDetail {
                    group_name: spec.group_name,
                    value: spec.value,
                })
                .collect(),
            price_cents: sku.price_cents,
            original_price_cents: sku.original_price_cents,
        })
        .collect();

    let attribute_values = product_attribute_value::find_by_product(db, product.id).await?;
    let attributes = build_attribute_details(db, product.category_id, attribute_values)
        .await?
        .into_iter()
        .map(|attribute| PublicAttributeDetail {
            name: attribute.name,
            value: attribute.value,
            sort_order: attribute.sort_order,
        })
        .collect();

    Ok(PublicProductDetail {
        product,
        category_name: category.name.clone(),
        images,
        skus,
        attributes,
    })
}

fn collect_category_ids(categories: &[CategoryModel], root_id: Uuid) -> Vec<Uuid> {
    let mut ids = vec![root_id];
    let mut index = 0;

    while index < ids.len() {
        let parent_id = ids[index];
        for category in categories {
            if category.parent_id == Some(parent_id) && !ids.contains(&category.id) {
                ids.push(category.id);
            }
        }
        index += 1;
    }

    ids
}
