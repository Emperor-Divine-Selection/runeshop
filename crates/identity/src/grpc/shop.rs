use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::model::sea_orm_active_enums::ShopStatus as DomainShopStatus;
use crate::model::shops::Model;
use crate::service::shop;

use super::{
    FreezeShopRequest, GetShopRequest, GetShopResponse, IdentityState, ListShopsRequest,
    ListShopsResponse, SetShopStatusResponse, ShopDetail, ShopStatus as ProtoShopStatus,
    ShopSummary, UnfreezeShopRequest, ok_status, to_business_status, to_transport_status,
};

pub async fn list_shops(
    grpc: &IdentityState,
    request: Request<ListShopsRequest>,
) -> Result<Response<ListShopsResponse>, Status> {
    let input = request.into_inner();
    let status = parse_status_filter(input.status)?;

    let result = shop::list(&grpc.db, status, input.page, input.page_size).await;

    match result {
        Ok(page) => Ok(Response::new(ListShopsResponse {
            status: Some(ok_status()),
            shops: page.items.into_iter().map(to_proto_shop).collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListShopsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn get_shop(
    grpc: &IdentityState,
    request: Request<GetShopRequest>,
) -> Result<Response<GetShopResponse>, Status> {
    let input = request.into_inner();

    let shop_id = Uuid::parse_str(&input.shop_id)
        .map_err(|_| Status::invalid_argument("店铺编号格式不正确（shop_id）"))?;

    match shop::get(&grpc.db, shop_id).await {
        Ok(detail) => Ok(Response::new(GetShopResponse {
            status: Some(ok_status()),
            shop: Some(ShopDetail {
                id: detail.shop.id.to_string(),
                name: detail.shop.name,
                status: shop_status_label(detail.shop.status).to_owned(),
                created_at: detail.shop.created_at.to_rfc3339(),
                owner_username: detail
                    .owner
                    .as_ref()
                    .map(|owner| owner.username.clone())
                    .unwrap_or_default(),
                owner_email: detail
                    .owner
                    .as_ref()
                    .map(|owner| owner.email.clone())
                    .unwrap_or_default(),
                merchant_count: detail.merchant_count,
            }),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(GetShopResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn freeze_shop(
    grpc: &IdentityState,
    request: Request<FreezeShopRequest>,
) -> Result<Response<SetShopStatusResponse>, Status> {
    set_shop_status(
        grpc,
        &request.into_inner().shop_id,
        DomainShopStatus::Frozen,
    )
    .await
}

pub async fn unfreeze_shop(
    grpc: &IdentityState,
    request: Request<UnfreezeShopRequest>,
) -> Result<Response<SetShopStatusResponse>, Status> {
    set_shop_status(
        grpc,
        &request.into_inner().shop_id,
        DomainShopStatus::Active,
    )
    .await
}

async fn set_shop_status(
    grpc: &IdentityState,
    raw_shop_id: &str,
    status: DomainShopStatus,
) -> Result<Response<SetShopStatusResponse>, Status> {
    let shop_id = Uuid::parse_str(raw_shop_id)
        .map_err(|_| Status::invalid_argument("店铺编号格式不正确（shop_id）"))?;

    let result = match status {
        DomainShopStatus::Frozen => shop::freeze(&grpc.db, shop_id).await,
        DomainShopStatus::Active => shop::unfreeze(&grpc.db, shop_id).await,
    };

    match result {
        Ok(shop) => Ok(Response::new(SetShopStatusResponse {
            status: Some(ok_status()),
            shop_status: shop_status_label(shop.status).to_owned(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SetShopStatusResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn parse_status_filter(value: i32) -> Result<Option<DomainShopStatus>, Status> {
    match ProtoShopStatus::try_from(value) {
        Ok(ProtoShopStatus::Unspecified) => Ok(None),
        Ok(ProtoShopStatus::Active) => Ok(Some(DomainShopStatus::Active)),
        Ok(ProtoShopStatus::Frozen) => Ok(Some(DomainShopStatus::Frozen)),
        Err(_) => Err(Status::invalid_argument("店铺状态不正确")),
    }
}

fn to_proto_shop(model: Model) -> ShopSummary {
    ShopSummary {
        id: model.id.to_string(),
        name: model.name,
        status: shop_status_label(model.status).to_owned(),
        created_at: model.created_at.to_rfc3339(),
    }
}

fn shop_status_label(status: DomainShopStatus) -> &'static str {
    match status {
        DomainShopStatus::Active => "active",
        DomainShopStatus::Frozen => "frozen",
    }
}
