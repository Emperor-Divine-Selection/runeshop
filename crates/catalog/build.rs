fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 用 crate 自带的 protoc，不依赖本机装的版本（§12）
    unsafe {
        std::env::set_var("PROTOC", protoc_bin_vendored::protoc_bin_path()?);
    }

    println!("cargo:rerun-if-changed=../../proto/catalog.proto");

    // 给 tonic-reflection 用：grpcurl list 靠它发现服务。
    let descriptor_path = format!("{}/catalog_descriptor.bin", std::env::var("OUT_DIR")?);

    tonic_prost_build::configure()
        .file_descriptor_set_path(descriptor_path)
        .build_server(true)
        .build_client(false)
        .compile_protos(&["../../proto/catalog.proto"], &["../../proto"])?;

    Ok(())
}
