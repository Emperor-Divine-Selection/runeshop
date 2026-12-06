//! catalog.v1 的 protobuf / tonic 生成代码 + gRPC 实现。
mod attribute;
mod audit;
mod brand;
mod category;
mod common;
mod product;
mod service;
mod spec;

include!(concat!(env!("OUT_DIR"), "/catalog.v1.rs"));
