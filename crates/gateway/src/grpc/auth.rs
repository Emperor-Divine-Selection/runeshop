use tonic::metadata::MetadataValue;
use tonic::service::Interceptor;
use tonic::{Request, Status};

/// 给所有出站 gRPC 请求补内部服务令牌。
#[derive(Clone)]
pub struct ServiceTokenInterceptor {
    token: String,
}

impl ServiceTokenInterceptor {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
        }
    }
}

impl Interceptor for ServiceTokenInterceptor {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        let value = MetadataValue::try_from(self.token.as_str())
            .map_err(|_| Status::internal("内部服务凭证格式不正确"))?;
        request
            .metadata_mut()
            .insert(common::metadata::SERVICE_TOKEN, value);
        Ok(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attaches_service_token() {
        let mut interceptor = ServiceTokenInterceptor::new("test-token");
        let request = interceptor.call(Request::new(())).expect("应该成功");

        assert_eq!(
            request
                .metadata()
                .get(common::metadata::SERVICE_TOKEN)
                .expect("应该有令牌"),
            "test-token"
        );
    }
}
