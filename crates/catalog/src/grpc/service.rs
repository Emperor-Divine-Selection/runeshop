use tonic::{Request, Response, Status};

use super::{
    AddProductSkuRequest, AddProductSkuResponse, AllowPublishProductRequest,
    AllowPublishProductResponse, ArchiveProductRequest, ArchiveProductResponse,
    CreateAttributeOptionRequest, CreateAttributeOptionResponse, CreateAttributeRequest,
    CreateAttributeResponse, CreateBrandRequest, CreateBrandResponse, CreateCategoryRequest,
    CreateCategoryResponse, CreateProductRequest, CreateProductResponse, CreateSpecGroupRequest,
    CreateSpecGroupResponse, CreateSpecValueRequest, CreateSpecValueResponse,
    DeleteAttributeOptionRequest, DeleteAttributeOptionResponse, DeleteAttributeRequest,
    DeleteAttributeResponse, DeleteBrandRequest, DeleteBrandResponse, DeleteCategoryRequest,
    DeleteCategoryResponse, DeleteProductSkuRequest, DeleteProductSkuResponse,
    DeleteSpecGroupRequest, DeleteSpecGroupResponse, DeleteSpecValueRequest,
    DeleteSpecValueResponse, ForceOffShelfProductRequest, ForceOffShelfProductResponse,
    GetMerchantProductRequest, GetMerchantProductResponse, GetOperatorProductRequest,
    GetOperatorProductResponse, GetPublicProductRequest, GetPublicProductResponse,
    ListAttributesRequest, ListAttributesResponse, ListBrandsRequest, ListBrandsResponse,
    ListCatalogAuditLogsRequest, ListCatalogAuditLogsResponse, ListCategoriesRequest,
    ListCategoriesResponse, ListMerchantCategoriesRequest, ListMerchantCategoriesResponse,
    ListMerchantProductsRequest, ListMerchantProductsResponse, ListOperatorProductsRequest,
    ListOperatorProductsResponse, ListProductModerationLogsRequest,
    ListProductModerationLogsResponse, ListPublicProductsRequest, ListPublicProductsResponse,
    ListSpecGroupsRequest, ListSpecGroupsResponse, MoveCategoryRequest, MoveCategoryResponse,
    OffShelfProductRequest, OffShelfProductResponse, PublishProductRequest, PublishProductResponse,
    ReplaceProductAttributesRequest, ReplaceProductAttributesResponse, ReplaceProductImagesRequest,
    ReplaceProductImagesResponse, RestoreProductRequest, RestoreProductResponse,
    SetBrandStatusRequest, SetBrandStatusResponse, SetCategoryStatusRequest,
    SetCategoryStatusResponse, UpdateAttributeOptionRequest, UpdateAttributeOptionResponse,
    UpdateAttributeRequest, UpdateAttributeResponse, UpdateBrandRequest, UpdateBrandResponse,
    UpdateCategoryRequest, UpdateCategoryResponse, UpdateMerchantProductRequest,
    UpdateMerchantProductResponse, UpdateProductSkuPriceRequest, UpdateProductSkuPriceResponse,
    UpdateProductSkuRequest, UpdateProductSkuResponse, UpdateSpecGroupRequest,
    UpdateSpecGroupResponse, UpdateSpecValueRequest, UpdateSpecValueResponse,
    UploadBrandLogoRequest, UploadBrandLogoResponse, UploadProductImageRequest,
    UploadProductImageResponse, catalog_service_server::CatalogService,
};
use crate::state::CatalogState;

/// CatalogService 的唯一实现：只做转发，具体逻辑在各个领域模块里。
#[tonic::async_trait]
impl CatalogService for CatalogState {
    async fn create_product(
        &self,
        request: Request<CreateProductRequest>,
    ) -> Result<Response<CreateProductResponse>, Status> {
        super::product::create_product(self, request).await
    }

    async fn update_merchant_product(
        &self,
        request: Request<UpdateMerchantProductRequest>,
    ) -> Result<Response<UpdateMerchantProductResponse>, Status> {
        super::product::update_merchant_product(self, request).await
    }

    async fn replace_product_attributes(
        &self,
        request: Request<ReplaceProductAttributesRequest>,
    ) -> Result<Response<ReplaceProductAttributesResponse>, Status> {
        super::product::replace_product_attributes(self, request).await
    }

    async fn replace_product_images(
        &self,
        request: Request<ReplaceProductImagesRequest>,
    ) -> Result<Response<ReplaceProductImagesResponse>, Status> {
        super::product::replace_product_images(self, request).await
    }

    async fn add_product_sku(
        &self,
        request: Request<AddProductSkuRequest>,
    ) -> Result<Response<AddProductSkuResponse>, Status> {
        super::product::add_product_sku(self, request).await
    }

    async fn update_product_sku(
        &self,
        request: Request<UpdateProductSkuRequest>,
    ) -> Result<Response<UpdateProductSkuResponse>, Status> {
        super::product::update_product_sku(self, request).await
    }

    async fn update_product_sku_price(
        &self,
        request: Request<UpdateProductSkuPriceRequest>,
    ) -> Result<Response<UpdateProductSkuPriceResponse>, Status> {
        super::product::update_product_sku_price(self, request).await
    }

    async fn delete_product_sku(
        &self,
        request: Request<DeleteProductSkuRequest>,
    ) -> Result<Response<DeleteProductSkuResponse>, Status> {
        super::product::delete_product_sku(self, request).await
    }

    async fn archive_product(
        &self,
        request: Request<ArchiveProductRequest>,
    ) -> Result<Response<ArchiveProductResponse>, Status> {
        super::product::archive_product(self, request).await
    }

    async fn restore_product(
        &self,
        request: Request<RestoreProductRequest>,
    ) -> Result<Response<RestoreProductResponse>, Status> {
        super::product::restore_product(self, request).await
    }

    async fn list_merchant_products(
        &self,
        request: Request<ListMerchantProductsRequest>,
    ) -> Result<Response<ListMerchantProductsResponse>, Status> {
        super::product::list_merchant_products(self, request).await
    }

    async fn get_merchant_product(
        &self,
        request: Request<GetMerchantProductRequest>,
    ) -> Result<Response<GetMerchantProductResponse>, Status> {
        super::product::get_merchant_product(self, request).await
    }

    async fn list_public_products(
        &self,
        request: Request<ListPublicProductsRequest>,
    ) -> Result<Response<ListPublicProductsResponse>, Status> {
        super::product::list_public_products(self, request).await
    }

    async fn get_public_product(
        &self,
        request: Request<GetPublicProductRequest>,
    ) -> Result<Response<GetPublicProductResponse>, Status> {
        super::product::get_public_product(self, request).await
    }

    async fn list_operator_products(
        &self,
        request: Request<ListOperatorProductsRequest>,
    ) -> Result<Response<ListOperatorProductsResponse>, Status> {
        super::product::list_operator_products(self, request).await
    }

    async fn get_operator_product(
        &self,
        request: Request<GetOperatorProductRequest>,
    ) -> Result<Response<GetOperatorProductResponse>, Status> {
        super::product::get_operator_product(self, request).await
    }

    async fn force_off_shelf_product(
        &self,
        request: Request<ForceOffShelfProductRequest>,
    ) -> Result<Response<ForceOffShelfProductResponse>, Status> {
        super::product::force_off_shelf_product(self, request).await
    }

    async fn allow_publish_product(
        &self,
        request: Request<AllowPublishProductRequest>,
    ) -> Result<Response<AllowPublishProductResponse>, Status> {
        super::product::allow_publish_product(self, request).await
    }

    async fn list_product_moderation_logs(
        &self,
        request: Request<ListProductModerationLogsRequest>,
    ) -> Result<Response<ListProductModerationLogsResponse>, Status> {
        super::product::list_product_moderation_logs(self, request).await
    }

    async fn publish_product(
        &self,
        request: Request<PublishProductRequest>,
    ) -> Result<Response<PublishProductResponse>, Status> {
        super::product::publish_product(self, request).await
    }

    async fn off_shelf_product(
        &self,
        request: Request<OffShelfProductRequest>,
    ) -> Result<Response<OffShelfProductResponse>, Status> {
        super::product::off_shelf_product(self, request).await
    }

    async fn upload_product_image(
        &self,
        request: Request<UploadProductImageRequest>,
    ) -> Result<Response<UploadProductImageResponse>, Status> {
        super::product::upload_product_image(self, request).await
    }

    async fn list_categories(
        &self,
        request: Request<ListCategoriesRequest>,
    ) -> Result<Response<ListCategoriesResponse>, Status> {
        super::category::list_categories(self, request).await
    }

    async fn list_merchant_categories(
        &self,
        request: Request<ListMerchantCategoriesRequest>,
    ) -> Result<Response<ListMerchantCategoriesResponse>, Status> {
        super::category::list_merchant_categories(self, request).await
    }

    async fn create_category(
        &self,
        request: Request<CreateCategoryRequest>,
    ) -> Result<Response<CreateCategoryResponse>, Status> {
        super::category::create_category(self, request).await
    }

    async fn update_category(
        &self,
        request: Request<UpdateCategoryRequest>,
    ) -> Result<Response<UpdateCategoryResponse>, Status> {
        super::category::update_category(self, request).await
    }

    async fn move_category(
        &self,
        request: Request<MoveCategoryRequest>,
    ) -> Result<Response<MoveCategoryResponse>, Status> {
        super::category::move_category(self, request).await
    }

    async fn set_category_status(
        &self,
        request: Request<SetCategoryStatusRequest>,
    ) -> Result<Response<SetCategoryStatusResponse>, Status> {
        super::category::set_category_status(self, request).await
    }

    async fn delete_category(
        &self,
        request: Request<DeleteCategoryRequest>,
    ) -> Result<Response<DeleteCategoryResponse>, Status> {
        super::category::delete_category(self, request).await
    }

    async fn list_brands(
        &self,
        request: Request<ListBrandsRequest>,
    ) -> Result<Response<ListBrandsResponse>, Status> {
        super::brand::list_brands(self, request).await
    }

    async fn create_brand(
        &self,
        request: Request<CreateBrandRequest>,
    ) -> Result<Response<CreateBrandResponse>, Status> {
        super::brand::create_brand(self, request).await
    }

    async fn update_brand(
        &self,
        request: Request<UpdateBrandRequest>,
    ) -> Result<Response<UpdateBrandResponse>, Status> {
        super::brand::update_brand(self, request).await
    }

    async fn set_brand_status(
        &self,
        request: Request<SetBrandStatusRequest>,
    ) -> Result<Response<SetBrandStatusResponse>, Status> {
        super::brand::set_brand_status(self, request).await
    }

    async fn delete_brand(
        &self,
        request: Request<DeleteBrandRequest>,
    ) -> Result<Response<DeleteBrandResponse>, Status> {
        super::brand::delete_brand(self, request).await
    }

    async fn upload_brand_logo(
        &self,
        request: Request<UploadBrandLogoRequest>,
    ) -> Result<Response<UploadBrandLogoResponse>, Status> {
        super::brand::upload_brand_logo(self, request).await
    }

    async fn list_spec_groups(
        &self,
        request: Request<ListSpecGroupsRequest>,
    ) -> Result<Response<ListSpecGroupsResponse>, Status> {
        super::spec::list_spec_groups(self, request).await
    }

    async fn create_spec_group(
        &self,
        request: Request<CreateSpecGroupRequest>,
    ) -> Result<Response<CreateSpecGroupResponse>, Status> {
        super::spec::create_spec_group(self, request).await
    }

    async fn update_spec_group(
        &self,
        request: Request<UpdateSpecGroupRequest>,
    ) -> Result<Response<UpdateSpecGroupResponse>, Status> {
        super::spec::update_spec_group(self, request).await
    }

    async fn delete_spec_group(
        &self,
        request: Request<DeleteSpecGroupRequest>,
    ) -> Result<Response<DeleteSpecGroupResponse>, Status> {
        super::spec::delete_spec_group(self, request).await
    }

    async fn create_spec_value(
        &self,
        request: Request<CreateSpecValueRequest>,
    ) -> Result<Response<CreateSpecValueResponse>, Status> {
        super::spec::create_spec_value(self, request).await
    }

    async fn update_spec_value(
        &self,
        request: Request<UpdateSpecValueRequest>,
    ) -> Result<Response<UpdateSpecValueResponse>, Status> {
        super::spec::update_spec_value(self, request).await
    }

    async fn delete_spec_value(
        &self,
        request: Request<DeleteSpecValueRequest>,
    ) -> Result<Response<DeleteSpecValueResponse>, Status> {
        super::spec::delete_spec_value(self, request).await
    }

    async fn list_attributes(
        &self,
        request: Request<ListAttributesRequest>,
    ) -> Result<Response<ListAttributesResponse>, Status> {
        super::attribute::list_attributes(self, request).await
    }

    async fn create_attribute(
        &self,
        request: Request<CreateAttributeRequest>,
    ) -> Result<Response<CreateAttributeResponse>, Status> {
        super::attribute::create_attribute(self, request).await
    }

    async fn update_attribute(
        &self,
        request: Request<UpdateAttributeRequest>,
    ) -> Result<Response<UpdateAttributeResponse>, Status> {
        super::attribute::update_attribute(self, request).await
    }

    async fn delete_attribute(
        &self,
        request: Request<DeleteAttributeRequest>,
    ) -> Result<Response<DeleteAttributeResponse>, Status> {
        super::attribute::delete_attribute(self, request).await
    }

    async fn create_attribute_option(
        &self,
        request: Request<CreateAttributeOptionRequest>,
    ) -> Result<Response<CreateAttributeOptionResponse>, Status> {
        super::attribute::create_attribute_option(self, request).await
    }

    async fn update_attribute_option(
        &self,
        request: Request<UpdateAttributeOptionRequest>,
    ) -> Result<Response<UpdateAttributeOptionResponse>, Status> {
        super::attribute::update_attribute_option(self, request).await
    }

    async fn delete_attribute_option(
        &self,
        request: Request<DeleteAttributeOptionRequest>,
    ) -> Result<Response<DeleteAttributeOptionResponse>, Status> {
        super::attribute::delete_attribute_option(self, request).await
    }

    async fn list_catalog_audit_logs(
        &self,
        request: Request<ListCatalogAuditLogsRequest>,
    ) -> Result<Response<ListCatalogAuditLogsResponse>, Status> {
        super::audit::list_catalog_audit_logs(self, request).await
    }
}
