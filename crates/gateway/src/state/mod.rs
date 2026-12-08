use tonic::codegen::InterceptedService;
use tonic::transport::Channel;

use crate::grpc::auth::ServiceTokenInterceptor;
use crate::grpc::catalog::catalog_service_client::CatalogServiceClient;
use crate::grpc::identity_service_client::IdentityServiceClient;
use crate::middleware::rate_limit::RateLimiters;

type AuthedChannel = InterceptedService<Channel, ServiceTokenInterceptor>;

#[derive(Clone)]
pub struct GatewayState {
    pub identity: IdentityServiceClient<AuthedChannel>,
    pub catalog: CatalogServiceClient<AuthedChannel>,
    /// 与 identity 的 Valkey TTL 同源（都读 SESSION_TTL_SECONDS）。
    /// Cookie 的 `Max-Age` 和 /auth/login 的语义都由它决定（§4.2）。
    pub session_ttl_seconds: u64,
    pub rate_limiters: RateLimiters,
}
