use std::collections::HashMap;

use sea_orm::{ConnectionTrait, DatabaseConnection};
use uuid::Uuid;

use crate::model::products::Model;
use crate::service::error::ServiceError;
use crate::store::product;
use crate::store::{
    attribute, brand, category, product_attribute_value, product_image, product_sku,
    sku_spec_value, spec_group, spec_value,
};

use super::support::{normalize_optional, normalize_page_size, parse_product_status, parse_uuid};
use super::types::{
    ListOperatorProductsInput, ListProductsInput, ProductAttributeDetail, ProductDetail,
    ProductImageDetail, ProductList, ProductListItem, ProductSkuDetail, ProductSpecValueDetail,
};

pub async fn list_products(
    db: &DatabaseConnection,
    shop_id: Uuid,
    input: ListProductsInput,
) -> Result<ProductList, ServiceError> {
    let status = parse_product_status(input.status)?;
    if input.page < 1 {
        return Err(ServiceError::InvalidParams("页码必须大于 0".to_owned()));
    }

    let page = input.page as u64;
    let page_size = normalize_page_size(input.page_size);
    let archived = input.archived.unwrap_or(false);
    let keyword = normalize_optional(input.keyword);

    let products = product::list(
        db,
        shop_id,
        status.clone(),
        archived,
        keyword.clone(),
        page,
        page_size,
    )
    .await?;
    let total = product::count(db, shop_id, status, archived, keyword).await?;

    let product_ids = products
        .iter()
        .map(|product| product.id)
        .collect::<Vec<_>>();
    let covers = product_image::find_covers_by_product_ids(db, &product_ids).await?;
    let aggregates = product_sku::aggregate_by_product_ids(db, &product_ids, None).await?;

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
            ProductListItem {
                id: product.id,
                shop_id: product.shop_id,
                name: product.name,
                subtitle: product.subtitle,
                status: product.status,
                archived: product.archived_at.is_some(),
                forced_off_shelf: product.forced_off_shelf_at.is_some(),
                cover_image_key: cover_map.get(&product.id).cloned(),
                min_price_cents: aggregate.map(|item| item.min_price_cents).unwrap_or(0),
                max_price_cents: aggregate.map(|item| item.max_price_cents).unwrap_or(0),
                sku_count: aggregate.map(|item| item.sku_count).unwrap_or(0),
                created_at: product.created_at,
                updated_at: product.updated_at,
            }
        })
        .collect();

    Ok(ProductList {
        items,
        total,
        page: page as u32,
        page_size: page_size as u32,
    })
}

pub async fn list_operator_products(
    db: &DatabaseConnection,
    input: ListOperatorProductsInput,
) -> Result<ProductList, ServiceError> {
    let status = parse_product_status(input.status)?;
    if input.page < 1 {
        return Err(ServiceError::InvalidParams("页码必须大于 0".to_owned()));
    }

    let shop_id = match input.shop_id {
        Some(raw) if !raw.is_empty() => Some(parse_uuid(&raw, "店铺编号")?),
        _ => None,
    };

    let page = input.page as u64;
    let page_size = normalize_page_size(input.page_size);
    let archived = input.archived;
    let keyword = normalize_optional(input.keyword);

    let products = product::list_operator(
        db,
        status.clone(),
        shop_id,
        archived,
        keyword.clone(),
        page,
        page_size,
    )
    .await?;
    let total = product::count_operator(db, status, shop_id, archived, keyword).await?;

    let product_ids = products
        .iter()
        .map(|product| product.id)
        .collect::<Vec<_>>();
    let covers = product_image::find_covers_by_product_ids(db, &product_ids).await?;
    let aggregates = product_sku::aggregate_by_product_ids(db, &product_ids, None).await?;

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
            ProductListItem {
                id: product.id,
                shop_id: product.shop_id,
                name: product.name,
                subtitle: product.subtitle,
                status: product.status,
                archived: product.archived_at.is_some(),
                forced_off_shelf: product.forced_off_shelf_at.is_some(),
                cover_image_key: cover_map.get(&product.id).cloned(),
                min_price_cents: aggregate.map(|item| item.min_price_cents).unwrap_or(0),
                max_price_cents: aggregate.map(|item| item.max_price_cents).unwrap_or(0),
                sku_count: aggregate.map(|item| item.sku_count).unwrap_or(0),
                created_at: product.created_at,
                updated_at: product.updated_at,
            }
        })
        .collect();

    Ok(ProductList {
        items,
        total,
        page: page as u32,
        page_size: page_size as u32,
    })
}

pub async fn get_product(
    db: &DatabaseConnection,
    shop_id: Uuid,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id_and_shop(db, product_id, shop_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    build_product_detail(db, product).await
}

pub async fn get_operator_product(
    db: &DatabaseConnection,
    raw_product_id: &str,
) -> Result<ProductDetail, ServiceError> {
    let product_id = parse_uuid(raw_product_id, "商品编号")?;
    let product = product::find_by_id(db, product_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("商品不存在".to_owned()))?;

    build_product_detail(db, product).await
}

async fn build_product_detail(
    db: &DatabaseConnection,
    product: Model,
) -> Result<ProductDetail, ServiceError> {
    let category = category::find_by_id(db, product.category_id)
        .await?
        .ok_or_else(|| ServiceError::Internal("类目不存在".to_owned()))?;

    let brand_name = match product.brand_id {
        Some(brand_id) => Some(
            brand::find_by_id(db, brand_id)
                .await?
                .ok_or_else(|| ServiceError::Internal("品牌不存在".to_owned()))?
                .name,
        ),
        None => None,
    };

    let images = product_image::find_by_product(db, product.id)
        .await?
        .into_iter()
        .map(|image| ProductImageDetail {
            image_key: image.image_key,
            sort_order: image.sort_order,
            is_cover: image.is_cover,
        })
        .collect();

    let skus = product_sku::find_by_product(db, product.id, None).await?;
    let skus = build_sku_details(db, skus).await?;

    let attribute_values = product_attribute_value::find_by_product(db, product.id).await?;
    let attributes = build_attribute_details(db, product.category_id, attribute_values).await?;

    let archived = product.archived_at.is_some();

    Ok(ProductDetail {
        product,
        archived,
        category_name: category.name,
        brand_name,
        images,
        skus,
        attributes,
    })
}

pub(super) async fn build_sku_details<C: ConnectionTrait>(
    db: &C,
    skus: Vec<crate::model::product_skus::Model>,
) -> Result<Vec<ProductSkuDetail>, ServiceError> {
    if skus.is_empty() {
        return Ok(Vec::new());
    }

    let sku_ids = skus.iter().map(|sku| sku.id).collect::<Vec<_>>();
    let links = sku_spec_value::find_by_sku_ids(db, &sku_ids).await?;

    let value_ids = links
        .iter()
        .map(|link| link.spec_value_id)
        .collect::<Vec<_>>();
    let values = spec_value::find_by_ids(db, &value_ids).await?;
    let value_map = values
        .into_iter()
        .map(|value| (value.id, value))
        .collect::<HashMap<_, _>>();

    let group_ids = links
        .iter()
        .map(|link| link.spec_group_id)
        .collect::<Vec<_>>();
    let groups = spec_group::find_by_ids(db, &group_ids).await?;
    let group_map = groups
        .into_iter()
        .map(|group| (group.id, group))
        .collect::<HashMap<_, _>>();

    let mut specs_by_sku: HashMap<Uuid, Vec<(Uuid, Uuid)>> = HashMap::new();
    for link in links {
        specs_by_sku
            .entry(link.sku_id)
            .or_default()
            .push((link.spec_group_id, link.spec_value_id));
    }

    let mut details = Vec::with_capacity(skus.len());
    for sku in skus {
        let mut spec_values = Vec::new();
        if let Some(links) = specs_by_sku.get(&sku.id) {
            for (group_id, value_id) in links {
                let value = value_map
                    .get(value_id)
                    .ok_or_else(|| ServiceError::Internal("规格值不存在".to_owned()))?;
                let group = group_map
                    .get(group_id)
                    .ok_or_else(|| ServiceError::Internal("规格组不存在".to_owned()))?;
                spec_values.push(ProductSpecValueDetail {
                    group_id: group.id,
                    group_name: group.name.clone(),
                    value_id: value.id,
                    value: value.value.clone(),
                });
            }
        }
        spec_values.sort_by_key(|item| {
            group_map
                .get(&item.group_id)
                .map(|group| group.sort_order)
                .unwrap_or(0)
        });

        details.push(ProductSkuDetail {
            id: sku.id,
            sku_code: sku.sku_code,
            spec_values,
            price_cents: sku.price_cents,
            original_price_cents: sku.original_price_cents,
            status: sku.status,
        });
    }

    Ok(details)
}

pub(super) async fn build_attribute_details<C: ConnectionTrait>(
    db: &C,
    category_id: Uuid,
    values: Vec<crate::model::product_attribute_values::Model>,
) -> Result<Vec<ProductAttributeDetail>, ServiceError> {
    if values.is_empty() {
        return Ok(Vec::new());
    }

    let definitions = attribute::find_definitions_by_category(db, category_id).await?;
    let definition_map = definitions
        .into_iter()
        .map(|definition| (definition.id, definition))
        .collect::<HashMap<_, _>>();

    let option_ids = values
        .iter()
        .filter_map(|value| value.option_id)
        .collect::<Vec<_>>();
    let options = attribute::find_options_by_ids(db, &option_ids).await?;
    let option_map = options
        .into_iter()
        .map(|option| (option.id, option))
        .collect::<HashMap<_, _>>();

    let mut details = Vec::with_capacity(values.len());
    for value in values {
        let definition = definition_map
            .get(&value.attribute_id)
            .ok_or_else(|| ServiceError::Internal("参数定义不存在".to_owned()))?;

        let display = match value.option_id {
            Some(option_id) => option_map
                .get(&option_id)
                .map(|option| option.value.clone())
                .ok_or_else(|| ServiceError::Internal("参数选项不存在".to_owned()))?,
            None => value.value_text.unwrap_or_default(),
        };

        details.push(ProductAttributeDetail {
            attribute_id: definition.id,
            name: definition.name.clone(),
            input_type: definition.input_type.clone(),
            value: display,
            sort_order: definition.sort_order,
        });
    }

    details.sort_by_key(|detail| detail.sort_order);
    Ok(details)
}
