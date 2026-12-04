use tonic::{Request, Response, Status};

use crate::model::sea_orm_active_enums::ShopStatus as DomainShopStatus;
use crate::model::shops::Model;
use crate::service::shop;

use super::{
    IdentityState, ListShopsRequest, ListShopsResponse, ShopStatus as ProtoShopStatus, ShopSummary,
    ok_status, to_business_status, to_transport_status,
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
