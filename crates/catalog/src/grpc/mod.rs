//! catalog.v1 的 protobuf / tonic 生成代码 + gRPC 实现。
mod product;

include!(concat!(env!("OUT_DIR"), "/catalog.v1.rs"));
