use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::service::avatar;
use crate::service::operator_account::{self, CreateOperatorAccountInput, OperatorAccountItem};
use crate::service::role::AuditContext;

use super::{
    CreateOperatorAccountRequest, CreateOperatorAccountResponse, IdentityState,
    ListOperatorAccountsRequest, ListOperatorAccountsResponse, OperatorAccountItem as ProtoItem,
    ok_status, to_business_status, to_transport_status,
};

pub async fn list_operator_accounts(
    grpc: &IdentityState,
    request: Request<ListOperatorAccountsRequest>,
) -> Result<Response<ListOperatorAccountsResponse>, Status> {
    let input = request.into_inner();

    match operator_account::list(&grpc.db, input.page, input.page_size).await {
        Ok(page) => Ok(Response::new(ListOperatorAccountsResponse {
            status: Some(ok_status()),
            accounts: page
                .items
                .into_iter()
                .map(|item| to_account_item(grpc, item))
                .collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListOperatorAccountsResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub async fn create_operator_account(
    grpc: &IdentityState,
    request: Request<CreateOperatorAccountRequest>,
) -> Result<Response<CreateOperatorAccountResponse>, Status> {
    let ip = super::client_ip(request.metadata());
    let user_agent = super::user_agent(request.metadata());
    let input = request.into_inner();
    let audit_ctx = AuditContext {
        actor_id: parse_uuid(&input.actor_id, "操作者编号")?,
        ip,
        user_agent,
    };

    let result = operator_account::create(
        &grpc.db,
        CreateOperatorAccountInput {
            username: input.username,
            email: input.email,
            password: input.password,
            role_id: input.role_id,
        },
        &audit_ctx,
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(CreateOperatorAccountResponse {
            status: Some(ok_status()),
            account: Some(to_account_item(grpc, item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateOperatorAccountResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_account_item(grpc: &IdentityState, item: OperatorAccountItem) -> ProtoItem {
    let operator = item.operator;
    ProtoItem {
        id: operator.id.to_string(),
        username: operator.username,
        email: operator.email,
        role_id: operator.role_id.to_string(),
        role_code: item.role_code,
        role_name: item.role_name,
        status: item.status,
        must_change_password: operator.must_change_password,
        avatar_url: avatar::avatar_url(grpc.media.as_ref(), operator.avatar_key.as_deref()),
        created_at: operator.created_at.to_rfc3339(),
        updated_at: operator.updated_at.to_rfc3339(),
    }
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(raw).map_err(|_| Status::invalid_argument(format!("{label}格式不正确")))
}
