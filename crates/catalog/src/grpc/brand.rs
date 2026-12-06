use tonic::{Request, Response, Status};

use super::common::{audit_context, non_empty, ok_status, to_business_status, to_transport_status};
use super::{
    BrandItem, CreateBrandRequest, CreateBrandResponse, DeleteBrandRequest, DeleteBrandResponse,
    ListBrandsRequest, ListBrandsResponse, SetBrandStatusRequest, SetBrandStatusResponse,
    UpdateBrandRequest, UpdateBrandResponse, UploadBrandLogoRequest, UploadBrandLogoResponse,
};
use crate::model::sea_orm_active_enums::BrandStatus;
use crate::service::brand::{
    self as brand_service, BrandItem as BrandItemData, CreateBrandInput, UpdateBrandInput,
};
use crate::state::CatalogState;
use media::MediaStore;

pub async fn list_brands(
    state: &CatalogState,
    request: Request<ListBrandsRequest>,
) -> Result<Response<ListBrandsResponse>, Status> {
    let input = request.into_inner();
    let result = brand_service::list(
        &state.db,
        non_empty(input.status),
        input.page,
        input.page_size,
    )
    .await;

    match result {
        Ok(page) => Ok(Response::new(ListBrandsResponse {
            status: Some(ok_status()),
            brands: page
                .items
                .into_iter()
                .map(|item| to_brand_item(state.media.as_ref(), item))
                .collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListBrandsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_brand(
    state: &CatalogState,
    request: Request<CreateBrandRequest>,
) -> Result<Response<CreateBrandResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = brand_service::create(
        &state.db,
        CreateBrandInput {
            name: input.name,
            logo_key: non_empty(input.logo_key),
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(CreateBrandResponse {
            status: Some(ok_status()),
            brand: Some(to_brand_item(state.media.as_ref(), item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateBrandResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn update_brand(
    state: &CatalogState,
    request: Request<UpdateBrandRequest>,
) -> Result<Response<UpdateBrandResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = brand_service::update(
        &state.db,
        &input.brand_id,
        UpdateBrandInput {
            name: input.name,
            logo_key: input.logo_key,
            sort_order: input.sort_order,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(UpdateBrandResponse {
            status: Some(ok_status()),
            brand: Some(to_brand_item(state.media.as_ref(), item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateBrandResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn set_brand_status(
    state: &CatalogState,
    request: Request<SetBrandStatusRequest>,
) -> Result<Response<SetBrandStatusResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result =
        brand_service::set_status(&state.db, &input.brand_id, &input.brand_status, &audit_ctx)
            .await;

    match result {
        Ok(item) => Ok(Response::new(SetBrandStatusResponse {
            status: Some(ok_status()),
            brand: Some(to_brand_item(state.media.as_ref(), item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SetBrandStatusResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn delete_brand(
    state: &CatalogState,
    request: Request<DeleteBrandRequest>,
) -> Result<Response<DeleteBrandResponse>, Status> {
    let audit_ctx = audit_context(request.metadata())?;
    let input = request.into_inner();
    let result = brand_service::delete(&state.db, &input.brand_id, &audit_ctx).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteBrandResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteBrandResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn upload_brand_logo(
    state: &CatalogState,
    request: Request<UploadBrandLogoRequest>,
) -> Result<Response<UploadBrandLogoResponse>, Status> {
    let input = request.into_inner();
    let result = brand_service::upload_logo(state.media.as_ref(), input.image).await;

    match result {
        Ok((key, url)) => Ok(Response::new(UploadBrandLogoResponse {
            status: Some(ok_status()),
            logo_key: key,
            logo_url: url,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UploadBrandLogoResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn brand_status_label(status: BrandStatus) -> &'static str {
    match status {
        BrandStatus::Active => "active",
        BrandStatus::Disabled => "disabled",
    }
}

fn to_brand_item(media: &MediaStore, item: BrandItemData) -> BrandItem {
    BrandItem {
        id: item.brand.id.to_string(),
        name: item.brand.name,
        logo_url: item
            .brand
            .logo_key
            .map(|key| media.public_url(&key))
            .unwrap_or_default(),
        sort_order: item.brand.sort_order,
        brand_status: brand_status_label(item.brand.status).to_owned(),
        product_count: item.product_count,
        created_at: item.brand.created_at.to_rfc3339(),
        updated_at: item.brand.updated_at.to_rfc3339(),
    }
}
