pub(crate) mod auth;

pub mod catalog {
    include!(concat!(env!("OUT_DIR"), "/catalog.v1.rs"));
}

pub mod identity {
    include!(concat!(env!("OUT_DIR"), "/identity.v1.rs"));
}

pub use identity::*;

use std::net::IpAddr;

use common::metadata::{CLIENT_IP, USER_AGENT};
use tonic::metadata::{Ascii, MetadataValue};

/// 把客户端 IP 写进出站 gRPC 请求。
///
/// `None` 就什么都不写 —— identity 侧按 fail-open 处理（没有 IP 就不做 IP 限制）。
pub fn attach_client_ip<T>(request: &mut tonic::Request<T>, ip: Option<IpAddr>) {
    let Some(ip) = ip else {
        return;
    };

    let value: MetadataValue<Ascii> = match MetadataValue::try_from(ip.to_string()) {
        Ok(value) => value,
        Err(_) => {
            tracing::warn!(ip = %ip, "客户端 IP 无法写入 gRPC metadata");
            return;
        }
    };

    request.metadata_mut().insert(CLIENT_IP, value);
}

/// 把 User-Agent 写进出站 gRPC 请求；缺失或非法就不写。
pub fn attach_user_agent<T>(request: &mut tonic::Request<T>, user_agent: Option<&str>) {
    let Some(user_agent) = user_agent else {
        return;
    };

    let value: MetadataValue<Ascii> = match MetadataValue::try_from(user_agent) {
        Ok(value) => value,
        Err(_) => {
            tracing::warn!("User-Agent 无法写入 gRPC metadata");
            return;
        }
    };

    request.metadata_mut().insert(USER_AGENT, value);
}

/// 把当前操作者 id 写进 gRPC metadata，供下游写操作审计。
pub fn attach_actor_id<T>(request: &mut tonic::Request<T>, actor_id: &str) {
    let value: MetadataValue<Ascii> = match MetadataValue::try_from(actor_id) {
        Ok(value) => value,
        Err(_) => {
            tracing::warn!(actor_id, "操作者编号无法写入 gRPC metadata");
            return;
        }
    };

    request
        .metadata_mut()
        .insert(common::metadata::ACTOR_ID, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attaches_ip_to_metadata() {
        let ip: IpAddr = "203.0.113.7".parse().unwrap();
        let mut request = tonic::Request::new(());

        attach_client_ip(&mut request, Some(ip));

        assert_eq!(request.metadata().get(CLIENT_IP).unwrap(), "203.0.113.7");
    }

    #[test]
    fn skips_missing_ip() {
        let mut request = tonic::Request::new(());

        attach_client_ip(&mut request, None);

        assert!(request.metadata().get(CLIENT_IP).is_none());
    }
}
