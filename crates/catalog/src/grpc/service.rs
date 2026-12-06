use tonic::{Request, Response, Status};

use super::{
    CreateCategoryRequest, CreateCategoryResponse, CreateProductRequest, CreateProductResponse,
    DeleteCategoryRequest, DeleteCategoryResponse, GetMerchantProductRequest,
    GetMerchantProductResponse, GetPublicProductRequest, GetPublicProductResponse,
    ListCategoriesRequest, ListCategoriesResponse, ListMerchantProductsRequest,
    ListMerchantProductsResponse, ListPublicProductsRequest, ListPublicProductsResponse,
    MoveCategoryRequest, MoveCategoryResponse, OffShelfProductRequest, OffShelfProductResponse,
    PublishProductRequest, PublishProductResponse, SetCategoryStatusRequest,
    SetCategoryStatusResponse, UpdateCategoryRequest, UpdateCategoryResponse,
    UploadProductImageRequest, UploadProductImageResponse, catalog_service_server::CatalogService,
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
}
