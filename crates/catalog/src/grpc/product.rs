use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::{
    BusinessStatus, CategoryItem, CreateCategoryRequest, CreateCategoryResponse,
    CreateProductAttribute, CreateProductImage, CreateProductRequest, CreateProductResponse,
    CreateProductSku, DeleteCategoryRequest, DeleteCategoryResponse, GetMerchantProductRequest,
    GetMerchantProductResponse, GetPublicProductRequest, GetPublicProductResponse,
    ListCategoriesRequest, ListCategoriesResponse, ListMerchantProductsRequest,
    ListMerchantProductsResponse, ListPublicProductsRequest, ListPublicProductsResponse,
    MerchantProductAttribute, MerchantProductDetail, MerchantProductImage, MerchantProductListItem,
    MerchantProductSku, MerchantProductSpecValue, MoveCategoryRequest, MoveCategoryResponse,
    OffShelfProductRequest, OffShelfProductResponse, PublicProductAttribute, PublicProductDetail,
    PublicProductImage, PublicProductListItem, PublicProductSku, PublicProductSpecValue,
    PublishProductRequest, PublishProductResponse, SetCategoryStatusRequest,
    SetCategoryStatusResponse, UpdateCategoryRequest, UpdateCategoryResponse,
    UploadProductImageRequest, UploadProductImageResponse, catalog_service_server::CatalogService,
};
use crate::model::sea_orm_active_enums::{
    AttributeInputType, CategoryStatus, ProductStatus, SkuStatus,
};
use crate::service::category::{
    self as category_service, CategoryItem as CategoryItemData, CreateCategoryInput,
    UpdateCategoryInput,
};
use crate::service::cover;
use crate::service::error::ServiceError;
use crate::service::product::{
    self, CreateProductAttributeInput, CreateProductImageInput, CreateProductInput,
    CreateProductSkuInput, ListProductsInput, ListPublicProductsInput, ProductDetail,
    PublicProductDetail as PublicProductDetailData,
};
use crate::state::CatalogState;
use media::MediaStore;

#[tonic::async_trait]
impl CatalogService for CatalogState {
    async fn list_categories(
        &self,
        request: Request<ListCategoriesRequest>,
    ) -> Result<Response<ListCategoriesResponse>, Status> {
        let input = request.into_inner();
        let result = category_service::list(&self.db, non_empty(input.status)).await;

        match result {
            Ok(items) => Ok(Response::new(ListCategoriesResponse {
                status: Some(ok_status()),
                categories: items.into_iter().map(to_category_item).collect(),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(ListCategoriesResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn create_category(
        &self,
        request: Request<CreateCategoryRequest>,
    ) -> Result<Response<CreateCategoryResponse>, Status> {
        let input = request.into_inner();
        let result = category_service::create(
            &self.db,
            CreateCategoryInput {
                parent_id: non_empty(input.parent_id),
                name: input.name,
                sort_order: input.sort_order,
            },
        )
        .await;

        match result {
            Ok(item) => Ok(Response::new(CreateCategoryResponse {
                status: Some(ok_status()),
                category: Some(to_category_item(item)),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(CreateCategoryResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn update_category(
        &self,
        request: Request<UpdateCategoryRequest>,
    ) -> Result<Response<UpdateCategoryResponse>, Status> {
        let input = request.into_inner();
        let result = category_service::update(
            &self.db,
            &input.category_id,
            UpdateCategoryInput {
                name: input.name,
                sort_order: input.sort_order,
            },
        )
        .await;

        match result {
            Ok(item) => Ok(Response::new(UpdateCategoryResponse {
                status: Some(ok_status()),
                category: Some(to_category_item(item)),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(UpdateCategoryResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn move_category(
        &self,
        request: Request<MoveCategoryRequest>,
    ) -> Result<Response<MoveCategoryResponse>, Status> {
        let input = request.into_inner();
        let result = category_service::move_category(
            &self.db,
            &input.category_id,
            non_empty(input.parent_id),
        )
        .await;

        match result {
            Ok(item) => Ok(Response::new(MoveCategoryResponse {
                status: Some(ok_status()),
                category: Some(to_category_item(item)),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(MoveCategoryResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn set_category_status(
        &self,
        request: Request<SetCategoryStatusRequest>,
    ) -> Result<Response<SetCategoryStatusResponse>, Status> {
        let input = request.into_inner();
        let result =
            category_service::set_status(&self.db, &input.category_id, &input.category_status)
                .await;

        match result {
            Ok(item) => Ok(Response::new(SetCategoryStatusResponse {
                status: Some(ok_status()),
                category: Some(to_category_item(item)),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(SetCategoryStatusResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn delete_category(
        &self,
        request: Request<DeleteCategoryRequest>,
    ) -> Result<Response<DeleteCategoryResponse>, Status> {
        let input = request.into_inner();
        let result = category_service::delete(&self.db, &input.category_id).await;

        match result {
            Ok(()) => Ok(Response::new(DeleteCategoryResponse {
                status: Some(ok_status()),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(DeleteCategoryResponse {
                    status: Some(status),
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn create_product(
        &self,
        request: Request<CreateProductRequest>,
    ) -> Result<Response<CreateProductResponse>, Status> {
        let metadata = request.metadata();
        let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
        let merchant_id =
            required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

        let input = request.into_inner();
        tracing::info!(%shop_id, %merchant_id, "创建商品");

        let result = product::create_product(
            &self.db,
            shop_id,
            CreateProductInput {
                category_id: input.category_id,
                brand_id: non_empty(input.brand_id),
                name: input.name,
                subtitle: non_empty(input.subtitle),
                description: non_empty(input.description),
                images: input.images.into_iter().map(to_image_input).collect(),
                skus: input.skus.into_iter().map(to_sku_input).collect(),
                attributes: input
                    .attributes
                    .into_iter()
                    .map(to_attribute_input)
                    .collect(),
            },
        )
        .await;

        match result {
            Ok(product) => Ok(Response::new(CreateProductResponse {
                status: Some(ok_status()),
                id: product.id.to_string(),
                shop_id: product.shop_id.to_string(),
                category_id: product.category_id.to_string(),
                brand_id: product
                    .brand_id
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                name: product.name,
                subtitle: product.subtitle.unwrap_or_default(),
                description: product.description.unwrap_or_default(),
                product_status: product_status_label(product.status).to_owned(),
                created_at: product.created_at.to_rfc3339(),
                updated_at: product.updated_at.to_rfc3339(),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(CreateProductResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }
    async fn list_merchant_products(
        &self,
        request: Request<ListMerchantProductsRequest>,
    ) -> Result<Response<ListMerchantProductsResponse>, Status> {
        let metadata = request.metadata();
        let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
        let merchant_id =
            required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

        let input = request.into_inner();
        tracing::info!(
            %shop_id,
            %merchant_id,
            status = %input.status,
            page = input.page,
            page_size = input.page_size,
            "查询商品列表"
        );

        let result = product::list_products(
            &self.db,
            shop_id,
            ListProductsInput {
                status: non_empty(input.status),
                page: input.page,
                page_size: input.page_size,
            },
        )
        .await;

        match result {
            Ok(list) => Ok(Response::new(ListMerchantProductsResponse {
                status: Some(ok_status()),
                items: list
                    .items
                    .into_iter()
                    .map(|item| MerchantProductListItem {
                        id: item.id.to_string(),
                        name: item.name,
                        subtitle: item.subtitle.unwrap_or_default(),
                        product_status: product_status_label(item.status).to_owned(),
                        cover_image_url: item
                            .cover_image_key
                            .map(|key| self.media.public_url(&key))
                            .unwrap_or_default(),
                        min_price_cents: item.min_price_cents,
                        max_price_cents: item.max_price_cents,
                        sku_count: item.sku_count,
                        created_at: item.created_at.to_rfc3339(),
                        updated_at: item.updated_at.to_rfc3339(),
                    })
                    .collect(),
                total: list.total as i64,
                page: list.page as i32,
                page_size: list.page_size as i32,
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(ListMerchantProductsResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn get_merchant_product(
        &self,
        request: Request<GetMerchantProductRequest>,
    ) -> Result<Response<GetMerchantProductResponse>, Status> {
        let metadata = request.metadata();
        let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
        let merchant_id =
            required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

        let input = request.into_inner();
        tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "查询商品详情");

        let result = product::get_product(&self.db, shop_id, &input.product_id).await;

        match result {
            Ok(detail) => Ok(Response::new(GetMerchantProductResponse {
                status: Some(ok_status()),
                product: Some(to_product_detail(self.media.as_ref(), detail)),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(GetMerchantProductResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn list_public_products(
        &self,
        request: Request<ListPublicProductsRequest>,
    ) -> Result<Response<ListPublicProductsResponse>, Status> {
        let input = request.into_inner();
        tracing::info!(
            category_id = %input.category_id,
            page = input.page,
            page_size = input.page_size,
            "查询公开商品列表"
        );

        let result = product::list_public_products(
            &self.db,
            ListPublicProductsInput {
                category_id: non_empty(input.category_id),
                page: input.page,
                page_size: input.page_size,
            },
        )
        .await;

        match result {
            Ok(list) => Ok(Response::new(ListPublicProductsResponse {
                status: Some(ok_status()),
                items: list
                    .items
                    .into_iter()
                    .map(|item| PublicProductListItem {
                        id: item.id.to_string(),
                        name: item.name,
                        subtitle: item.subtitle.unwrap_or_default(),
                        cover_image_url: item
                            .cover_image_key
                            .map(|key| self.media.public_url(&key))
                            .unwrap_or_default(),
                        min_price_cents: item.min_price_cents,
                        max_price_cents: item.max_price_cents,
                    })
                    .collect(),
                total: list.total as i64,
                page: list.page as i32,
                page_size: list.page_size as i32,
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(ListPublicProductsResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn get_public_product(
        &self,
        request: Request<GetPublicProductRequest>,
    ) -> Result<Response<GetPublicProductResponse>, Status> {
        let input = request.into_inner();
        tracing::info!(product_id = %input.product_id, "查询公开商品详情");

        let result = product::get_public_product(&self.db, &input.product_id).await;

        match result {
            Ok(detail) => Ok(Response::new(GetPublicProductResponse {
                status: Some(ok_status()),
                product: Some(to_public_product_detail(self.media.as_ref(), detail)),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(GetPublicProductResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn publish_product(
        &self,
        request: Request<PublishProductRequest>,
    ) -> Result<Response<PublishProductResponse>, Status> {
        let metadata = request.metadata();
        let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
        let merchant_id =
            required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

        let input = request.into_inner();
        tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "上架商品");

        let result = product::publish_product(&self.db, shop_id, &input.product_id).await;

        match result {
            Ok(product) => Ok(Response::new(PublishProductResponse {
                status: Some(ok_status()),
                id: product.id.to_string(),
                product_status: product_status_label(product.status).to_owned(),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(PublishProductResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn off_shelf_product(
        &self,
        request: Request<OffShelfProductRequest>,
    ) -> Result<Response<OffShelfProductResponse>, Status> {
        let metadata = request.metadata();
        let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
        let merchant_id =
            required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

        let input = request.into_inner();
        tracing::info!(%shop_id, %merchant_id, product_id = %input.product_id, "下架商品");

        let result = product::off_shelf_product(&self.db, shop_id, &input.product_id).await;

        match result {
            Ok(product) => Ok(Response::new(OffShelfProductResponse {
                status: Some(ok_status()),
                id: product.id.to_string(),
                product_status: product_status_label(product.status).to_owned(),
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(OffShelfProductResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }

    async fn upload_product_image(
        &self,
        request: Request<UploadProductImageRequest>,
    ) -> Result<Response<UploadProductImageResponse>, Status> {
        let metadata = request.metadata();
        let shop_id = required_metadata_uuid(metadata, common::metadata::SHOP_ID, "店铺编号")?;
        let merchant_id =
            required_metadata_uuid(metadata, common::metadata::MERCHANT_ID, "商户编号")?;

        let input = request.into_inner();
        tracing::info!(%shop_id, %merchant_id, "上传商品图片");

        let result = cover::upload_cover(self.media.as_ref(), shop_id, input.image).await;

        match result {
            Ok((key, url)) => Ok(Response::new(UploadProductImageResponse {
                status: Some(ok_status()),
                image_key: key,
                image_url: url,
            })),
            Err(err) => match to_business_status(&err) {
                Some(status) => Ok(Response::new(UploadProductImageResponse {
                    status: Some(status),
                    ..Default::default()
                })),
                None => Err(to_transport_status(err)),
            },
        }
    }
}

fn to_image_input(image: CreateProductImage) -> CreateProductImageInput {
    CreateProductImageInput {
        image_key: image.image_key,
        sort_order: image.sort_order,
        is_cover: image.is_cover,
    }
}

fn to_sku_input(sku: CreateProductSku) -> CreateProductSkuInput {
    CreateProductSkuInput {
        sku_code: non_empty(sku.sku_code),
        spec_value_ids: sku.spec_value_ids,
        price_cents: sku.price_cents,
        original_price_cents: sku.original_price_cents,
    }
}

fn to_attribute_input(attribute: CreateProductAttribute) -> CreateProductAttributeInput {
    CreateProductAttributeInput {
        attribute_id: attribute.attribute_id,
        option_id: non_empty(attribute.option_id),
        value_text: non_empty(attribute.value_text),
    }
}

fn required_metadata_uuid(
    metadata: &tonic::metadata::MetadataMap,
    key: &str,
    label: &str,
) -> Result<Uuid, Status> {
    let value = metadata
        .get(key)
        .ok_or_else(|| Status::invalid_argument(format!("缺少{label}（{key}）")))?
        .to_str()
        .map_err(|_| Status::invalid_argument(format!("{label}格式不正确（{key}）")))?;

    Uuid::parse_str(value)
        .map_err(|_| Status::invalid_argument(format!("{label}格式不正确（{key}）")))
}

fn non_empty(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

fn ok_status() -> BusinessStatus {
    BusinessStatus {
        code: 0,
        message: "ok".to_owned(),
    }
}

fn to_business_status(err: &ServiceError) -> Option<BusinessStatus> {
    match err {
        ServiceError::InvalidParams(_)
        | ServiceError::Conflict(_)
        | ServiceError::StateChanged(_) => Some(BusinessStatus {
            code: err.code() as i32,
            message: err.public_message().to_owned(),
        }),
        ServiceError::Database(_) | ServiceError::Internal(_) => None,
    }
}

fn to_transport_status(err: ServiceError) -> Status {
    tracing::error!(error = %err, "catalog 内部错误");
    Status::internal("内部错误")
}

fn category_status_label(status: CategoryStatus) -> &'static str {
    match status {
        CategoryStatus::Active => "active",
        CategoryStatus::Disabled => "disabled",
    }
}

fn to_category_item(item: CategoryItemData) -> CategoryItem {
    CategoryItem {
        id: item.category.id.to_string(),
        parent_id: item
            .category
            .parent_id
            .map(|id| id.to_string())
            .unwrap_or_default(),
        name: item.category.name,
        sort_order: item.category.sort_order,
        category_status: category_status_label(item.category.status).to_owned(),
        child_count: item.child_count,
        product_count: item.product_count,
        created_at: item.category.created_at.to_rfc3339(),
        updated_at: item.category.updated_at.to_rfc3339(),
    }
}

fn product_status_label(status: ProductStatus) -> &'static str {
    match status {
        ProductStatus::Draft => "draft",
        ProductStatus::OnSale => "on_sale",
        ProductStatus::OffShelf => "off_shelf",
    }
}

fn sku_status_label(status: SkuStatus) -> &'static str {
    match status {
        SkuStatus::OnSale => "on_sale",
        SkuStatus::OffShelf => "off_shelf",
    }
}

fn attribute_input_type_label(input_type: AttributeInputType) -> &'static str {
    match input_type {
        AttributeInputType::Text => "text",
        AttributeInputType::Number => "number",
        AttributeInputType::Select => "select",
    }
}

fn to_product_detail(media: &MediaStore, detail: ProductDetail) -> MerchantProductDetail {
    let product = detail.product;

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
    }
}

fn to_public_product_detail(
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
