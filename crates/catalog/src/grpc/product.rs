use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::{
    BusinessStatus, CreateProductAttribute, CreateProductImage, CreateProductRequest,
    CreateProductResponse, CreateProductSku, OffShelfProductRequest, OffShelfProductResponse,
    PublishProductRequest, PublishProductResponse, UploadProductImageRequest,
    UploadProductImageResponse, catalog_service_server::CatalogService,
};
use crate::model::sea_orm_active_enums::ProductStatus;
use crate::service::cover;
use crate::service::error::ServiceError;
use crate::service::product::{
    self, CreateProductAttributeInput, CreateProductImageInput, CreateProductInput,
    CreateProductSkuInput,
};
use crate::state::CatalogState;

#[tonic::async_trait]
impl CatalogService for CatalogState {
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

fn product_status_label(status: ProductStatus) -> &'static str {
    match status {
        ProductStatus::Draft => "draft",
        ProductStatus::OnSale => "on_sale",
        ProductStatus::OffShelf => "off_shelf",
    }
}
