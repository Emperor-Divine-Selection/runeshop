use std::net::IpAddr;

use common::code::ApiCode;
// proto 生成的枚举也叫 Role，这里给领域角色起个别名避免撞名
use common::role::Role as DomainRole;
use tonic::{Request, Response, Status};

use crate::service::error::ServiceError;
use crate::state::IdentityState;

mod application;
mod audit;
mod customer;
mod merchant;
mod operator;
mod operator_account;
mod permission;
mod role;
mod session;
mod shop;
mod staff;

include!(concat!(env!("OUT_DIR"), "/identity.v1.rs"));

/// 读 gateway 传来的客户端 IP。
///
/// 缺失 / 非 UTF-8 / 解析失败都返回 `None` —— 调用方按 fail-open 处理。
pub fn client_ip(metadata: &tonic::metadata::MetadataMap) -> Option<IpAddr> {
    let value = metadata.get(common::metadata::CLIENT_IP)?.to_str().ok()?;
    value.parse().ok()
}

/// 读 gateway 传来的 User-Agent；缺失 / 非 UTF-8 都返回 `None`。
pub fn user_agent(metadata: &tonic::metadata::MetadataMap) -> Option<String> {
    metadata
        .get(common::metadata::USER_AGENT)?
        .to_str()
        .ok()
        .map(str::to_owned)
}

/// 读操作审计上下文；`x-actor-id` 缺失 / 非法直接拒绝。
pub fn audit_context(
    metadata: &tonic::metadata::MetadataMap,
) -> Result<crate::service::role::AuditContext, Status> {
    let actor_id = metadata
        .get(common::metadata::ACTOR_ID)
        .ok_or_else(|| Status::invalid_argument("缺少操作者编号（x-actor-id）"))?
        .to_str()
        .map_err(|_| Status::invalid_argument("操作者编号格式不正确（x-actor-id）"))?;
    let actor_id = uuid::Uuid::parse_str(actor_id)
        .map_err(|_| Status::invalid_argument("操作者编号格式不正确（x-actor-id）"))?;

    Ok(crate::service::role::AuditContext {
        actor_id,
        ip: client_ip(metadata),
        user_agent: user_agent(metadata),
    })
}

/// 这个 impl 块只是**路由表**：每个方法一行，转发到对应角色的子模块。
///
/// trait 实现不能拆成多个 impl 块（E0119），所以逻辑放子模块，
/// 这里只保留「哪个 rpc 归哪个文件」。
#[tonic::async_trait]
impl identity_service_server::IdentityService for IdentityState {
    async fn register_customer(
        &self,
        request: Request<RegisterCustomerRequest>,
    ) -> Result<Response<RegisterCustomerResponse>, Status> {
        customer::register_customer(self, request).await
    }

    async fn login_customer(
        &self,
        request: Request<LoginCustomerRequest>,
    ) -> Result<Response<LoginCustomerResponse>, Status> {
        customer::login_customer(self, request).await
    }

    async fn login_merchant(
        &self,
        request: Request<LoginMerchantRequest>,
    ) -> Result<Response<LoginMerchantResponse>, Status> {
        merchant::login_merchant(self, request).await
    }

    async fn set_merchant_password(
        &self,
        request: Request<SetMerchantPasswordRequest>,
    ) -> Result<Response<SetMerchantPasswordResponse>, Status> {
        merchant::set_merchant_password(self, request).await
    }

    async fn login_operator(
        &self,
        request: Request<LoginOperatorRequest>,
    ) -> Result<Response<LoginOperatorResponse>, Status> {
        operator::login_operator(self, request).await
    }

    async fn validate_session(
        &self,
        request: Request<ValidateSessionRequest>,
    ) -> Result<Response<ValidateSessionResponse>, Status> {
        session::validate_session(self, request).await
    }

    async fn get_customer(
        &self,
        request: Request<GetCustomerRequest>,
    ) -> Result<Response<GetCustomerResponse>, Status> {
        customer::get_customer(self, request).await
    }

    async fn get_merchant(
        &self,
        request: Request<GetMerchantRequest>,
    ) -> Result<Response<GetMerchantResponse>, Status> {
        merchant::get_merchant(self, request).await
    }

    async fn get_operator_merchant(
        &self,
        request: Request<GetOperatorMerchantRequest>,
    ) -> Result<Response<GetOperatorMerchantResponse>, Status> {
        merchant::get_operator_merchant(self, request).await
    }

    async fn freeze_merchant(
        &self,
        request: Request<FreezeMerchantRequest>,
    ) -> Result<Response<SetMerchantStatusResponse>, Status> {
        merchant::freeze_merchant(self, request).await
    }

    async fn unfreeze_merchant(
        &self,
        request: Request<UnfreezeMerchantRequest>,
    ) -> Result<Response<SetMerchantStatusResponse>, Status> {
        merchant::unfreeze_merchant(self, request).await
    }

    async fn get_operator(
        &self,
        request: Request<GetOperatorRequest>,
    ) -> Result<Response<GetOperatorResponse>, Status> {
        operator::get_operator(self, request).await
    }

    async fn list_permissions(
        &self,
        request: Request<ListPermissionsRequest>,
    ) -> Result<Response<ListPermissionsResponse>, Status> {
        permission::list_permissions(self, request).await
    }

    async fn list_operator_roles(
        &self,
        request: Request<ListOperatorRolesRequest>,
    ) -> Result<Response<ListOperatorRolesResponse>, Status> {
        role::list_operator_roles(self, request).await
    }

    async fn list_merchant_roles(
        &self,
        request: Request<ListMerchantRolesRequest>,
    ) -> Result<Response<ListMerchantRolesResponse>, Status> {
        role::list_merchant_roles(self, request).await
    }

    async fn create_merchant_role(
        &self,
        request: Request<CreateMerchantRoleRequest>,
    ) -> Result<Response<CreateMerchantRoleResponse>, Status> {
        role::create_merchant_role(self, request).await
    }

    async fn update_merchant_role(
        &self,
        request: Request<UpdateMerchantRoleRequest>,
    ) -> Result<Response<UpdateMerchantRoleResponse>, Status> {
        role::update_merchant_role(self, request).await
    }

    async fn delete_merchant_role(
        &self,
        request: Request<DeleteMerchantRoleRequest>,
    ) -> Result<Response<DeleteMerchantRoleResponse>, Status> {
        role::delete_merchant_role(self, request).await
    }

    async fn list_merchant_staff(
        &self,
        request: Request<ListMerchantStaffRequest>,
    ) -> Result<Response<ListMerchantStaffResponse>, Status> {
        staff::list_merchant_staff(self, request).await
    }

    async fn create_merchant_staff(
        &self,
        request: Request<CreateMerchantStaffRequest>,
    ) -> Result<Response<CreateMerchantStaffResponse>, Status> {
        staff::create_merchant_staff(self, request).await
    }

    async fn update_merchant_staff(
        &self,
        request: Request<UpdateMerchantStaffRequest>,
    ) -> Result<Response<UpdateMerchantStaffResponse>, Status> {
        staff::update_merchant_staff(self, request).await
    }

    async fn disable_merchant_staff(
        &self,
        request: Request<SetMerchantStaffStatusRequest>,
    ) -> Result<Response<SetMerchantStaffStatusResponse>, Status> {
        staff::disable_merchant_staff(self, request).await
    }

    async fn enable_merchant_staff(
        &self,
        request: Request<SetMerchantStaffStatusRequest>,
    ) -> Result<Response<SetMerchantStaffStatusResponse>, Status> {
        staff::enable_merchant_staff(self, request).await
    }

    async fn reset_merchant_staff_password(
        &self,
        request: Request<ResetMerchantStaffPasswordRequest>,
    ) -> Result<Response<ResetMerchantStaffPasswordResponse>, Status> {
        staff::reset_merchant_staff_password(self, request).await
    }

    async fn list_operator_accounts(
        &self,
        request: Request<ListOperatorAccountsRequest>,
    ) -> Result<Response<ListOperatorAccountsResponse>, Status> {
        operator_account::list_operator_accounts(self, request).await
    }

    async fn create_operator_account(
        &self,
        request: Request<CreateOperatorAccountRequest>,
    ) -> Result<Response<CreateOperatorAccountResponse>, Status> {
        operator_account::create_operator_account(self, request).await
    }

    async fn update_operator_account(
        &self,
        request: Request<UpdateOperatorAccountRequest>,
    ) -> Result<Response<UpdateOperatorAccountResponse>, Status> {
        operator_account::update_operator_account(self, request).await
    }

    async fn disable_operator_account(
        &self,
        request: Request<SetOperatorAccountStatusRequest>,
    ) -> Result<Response<SetOperatorAccountStatusResponse>, Status> {
        operator_account::disable_operator_account(self, request).await
    }

    async fn enable_operator_account(
        &self,
        request: Request<SetOperatorAccountStatusRequest>,
    ) -> Result<Response<SetOperatorAccountStatusResponse>, Status> {
        operator_account::enable_operator_account(self, request).await
    }

    async fn reset_operator_account_password(
        &self,
        request: Request<ResetOperatorAccountPasswordRequest>,
    ) -> Result<Response<ResetOperatorAccountPasswordResponse>, Status> {
        operator_account::reset_operator_account_password(self, request).await
    }

    async fn list_operator_audit_logs(
        &self,
        request: Request<ListAuditLogsRequest>,
    ) -> Result<Response<ListAuditLogsResponse>, Status> {
        audit::list_operator_audit_logs(self, request).await
    }

    async fn list_merchant_audit_logs(
        &self,
        request: Request<ListMerchantAuditLogsRequest>,
    ) -> Result<Response<ListAuditLogsResponse>, Status> {
        audit::list_merchant_audit_logs(self, request).await
    }

    async fn create_operator_role(
        &self,
        request: Request<CreateOperatorRoleRequest>,
    ) -> Result<Response<CreateOperatorRoleResponse>, Status> {
        role::create_operator_role(self, request).await
    }

    async fn update_operator_role(
        &self,
        request: Request<UpdateOperatorRoleRequest>,
    ) -> Result<Response<UpdateOperatorRoleResponse>, Status> {
        role::update_operator_role(self, request).await
    }

    async fn delete_operator_role(
        &self,
        request: Request<DeleteOperatorRoleRequest>,
    ) -> Result<Response<DeleteOperatorRoleResponse>, Status> {
        role::delete_operator_role(self, request).await
    }

    async fn update_customer_profile(
        &self,
        request: Request<UpdateCustomerProfileRequest>,
    ) -> Result<Response<UpdateCustomerProfileResponse>, Status> {
        customer::update_customer_profile(self, request).await
    }

    async fn update_merchant_profile(
        &self,
        request: Request<UpdateMerchantProfileRequest>,
    ) -> Result<Response<UpdateMerchantProfileResponse>, Status> {
        merchant::update_merchant_profile(self, request).await
    }

    async fn update_operator_profile(
        &self,
        request: Request<UpdateOperatorProfileRequest>,
    ) -> Result<Response<UpdateOperatorProfileResponse>, Status> {
        operator::update_operator_profile(self, request).await
    }

    async fn upload_customer_avatar(
        &self,
        request: Request<UploadAvatarRequest>,
    ) -> Result<Response<UploadAvatarResponse>, Status> {
        customer::upload_customer_avatar(self, request).await
    }

    async fn upload_merchant_avatar(
        &self,
        request: Request<UploadAvatarRequest>,
    ) -> Result<Response<UploadAvatarResponse>, Status> {
        merchant::upload_merchant_avatar(self, request).await
    }

    async fn upload_operator_avatar(
        &self,
        request: Request<UploadAvatarRequest>,
    ) -> Result<Response<UploadAvatarResponse>, Status> {
        operator::upload_operator_avatar(self, request).await
    }

    async fn delete_customer_avatar(
        &self,
        request: Request<DeleteAvatarRequest>,
    ) -> Result<Response<DeleteAvatarResponse>, Status> {
        customer::delete_customer_avatar(self, request).await
    }

    async fn delete_merchant_avatar(
        &self,
        request: Request<DeleteAvatarRequest>,
    ) -> Result<Response<DeleteAvatarResponse>, Status> {
        merchant::delete_merchant_avatar(self, request).await
    }

    async fn delete_operator_avatar(
        &self,
        request: Request<DeleteAvatarRequest>,
    ) -> Result<Response<DeleteAvatarResponse>, Status> {
        operator::delete_operator_avatar(self, request).await
    }

    async fn change_customer_password(
        &self,
        request: Request<ChangeCustomerPasswordRequest>,
    ) -> Result<Response<ChangeCustomerPasswordResponse>, Status> {
        customer::change_customer_password(self, request).await
    }

    async fn change_merchant_password(
        &self,
        request: Request<ChangeMerchantPasswordRequest>,
    ) -> Result<Response<ChangeMerchantPasswordResponse>, Status> {
        merchant::change_merchant_password(self, request).await
    }

    async fn change_operator_password(
        &self,
        request: Request<ChangeOperatorPasswordRequest>,
    ) -> Result<Response<ChangeOperatorPasswordResponse>, Status> {
        operator::change_operator_password(self, request).await
    }

    async fn list_unactivated_merchants(
        &self,
        request: Request<ListUnactivatedMerchantsRequest>,
    ) -> Result<Response<ListUnactivatedMerchantsResponse>, Status> {
        application::list_unactivated_merchants_rpc(self, request).await
    }

    async fn resend_merchant_invite(
        &self,
        request: Request<ResendMerchantInviteRequest>,
    ) -> Result<Response<ResendMerchantInviteResponse>, Status> {
        application::resend_merchant_invite(self, request).await
    }

    async fn list_shops(
        &self,
        request: Request<ListShopsRequest>,
    ) -> Result<Response<ListShopsResponse>, Status> {
        shop::list_shops(self, request).await
    }

    async fn list_merchants(
        &self,
        request: Request<ListMerchantsRequest>,
    ) -> Result<Response<ListMerchantsResponse>, Status> {
        merchant::list_merchants(self, request).await
    }

    async fn get_shop(
        &self,
        request: Request<GetShopRequest>,
    ) -> Result<Response<GetShopResponse>, Status> {
        shop::get_shop(self, request).await
    }

    async fn get_shops(
        &self,
        request: Request<GetShopsRequest>,
    ) -> Result<Response<GetShopsResponse>, Status> {
        shop::get_shops(self, request).await
    }

    async fn freeze_shop(
        &self,
        request: Request<FreezeShopRequest>,
    ) -> Result<Response<SetShopStatusResponse>, Status> {
        shop::freeze_shop(self, request).await
    }

    async fn unfreeze_shop(
        &self,
        request: Request<UnfreezeShopRequest>,
    ) -> Result<Response<SetShopStatusResponse>, Status> {
        shop::unfreeze_shop(self, request).await
    }

    async fn get_merchant_shop(
        &self,
        request: Request<GetMerchantShopRequest>,
    ) -> Result<Response<GetMerchantShopResponse>, Status> {
        shop::get_merchant_shop(self, request).await
    }

    async fn update_merchant_shop(
        &self,
        request: Request<UpdateMerchantShopRequest>,
    ) -> Result<Response<UpdateMerchantShopResponse>, Status> {
        shop::update_merchant_shop(self, request).await
    }

    async fn upload_shop_logo(
        &self,
        request: Request<UploadShopLogoRequest>,
    ) -> Result<Response<UploadShopLogoResponse>, Status> {
        shop::upload_shop_logo(self, request).await
    }

    async fn logout(
        &self,
        request: Request<LogoutRequest>,
    ) -> Result<Response<LogoutResponse>, Status> {
        session::logout(self, request).await
    }

    async fn submit_merchant_application(
        &self,
        request: Request<SubmitMerchantApplicationRequest>,
    ) -> Result<Response<SubmitMerchantApplicationResponse>, Status> {
        application::submit_merchant_application(self, request).await
    }

    async fn list_merchant_applications(
        &self,
        request: Request<ListMerchantApplicationsRequest>,
    ) -> Result<Response<ListMerchantApplicationsResponse>, Status> {
        application::list_merchant_applications(self, request).await
    }

    async fn get_merchant_application(
        &self,
        request: Request<GetMerchantApplicationRequest>,
    ) -> Result<Response<GetMerchantApplicationResponse>, Status> {
        application::get_merchant_application(self, request).await
    }

    async fn approve_merchant_application(
        &self,
        request: Request<ApproveMerchantApplicationRequest>,
    ) -> Result<Response<ApproveMerchantApplicationResponse>, Status> {
        application::approve_merchant_application(self, request).await
    }

    async fn reject_merchant_application(
        &self,
        request: Request<RejectMerchantApplicationRequest>,
    ) -> Result<Response<RejectMerchantApplicationResponse>, Status> {
        application::reject_merchant_application(self, request).await
    }
}

/// 成功时的业务状态。
fn ok_status() -> BusinessStatus {
    BusinessStatus {
        code: ApiCode::Ok as i32,
        message: "ok".to_owned(),
    }
}

/// 业务问题 → 响应体里的 `BusinessStatus`（gRPC 调用本身是 Ok）。
///
/// 返回 `None` = 技术问题，调用方应改走 `Err(Status)`（传输层）。
fn to_business_status(err: &ServiceError) -> Option<BusinessStatus> {
    match err.code() {
        ApiCode::Internal => None,
        code => Some(BusinessStatus {
            code: code as i32,
            message: err.public_message().to_owned(),
        }),
    }
}

/// 技术问题 → `tonic::Status`（传输层失败，gateway 映射成 4xx/5xx）。
///
/// 业务错误绝不走这里 —— 它们由 `to_business_status` 放进响应体。
fn to_transport_status(err: ServiceError) -> Status {
    // 原始错误只进日志，不发给客户端 —— 可能含 SQL / 表名
    tracing::error!(error = %err, "身份服务内部错误（identity）");
    Status::internal("内部错误")
}

/// 领域 Role → proto Role 的字段值。
fn to_proto_role(role: DomainRole) -> i32 {
    match role {
        DomainRole::Customer => Role::Customer as i32,
        DomainRole::Merchant => Role::Merchant as i32,
        DomainRole::Operator => Role::Operator as i32,
    }
}
