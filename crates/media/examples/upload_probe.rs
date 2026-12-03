//! 手动验证媒体库：上传一张测试 PNG，或按 key 删除。
//!
//! ```bash
//! set -a; . ./.env; set +a
//! cargo run -q -p media --example upload_probe
//! cargo run -q -p media --example upload_probe -- delete <key>
//! ```

use std::{env, io::Cursor};

use image::{ImageFormat, Rgba, RgbaImage};
use media::{MediaConfig, MediaKind, MediaStore};
use uuid::Uuid;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let store = MediaStore::new(MediaConfig::from_env()?)?;

    match env::args().nth(1).as_deref() {
        None => upload(&store).await?,
        Some("delete") => {
            let key = env::args().nth(2).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "用法：delete <key>")
            })?;
            store.delete(&key).await?;
            println!("deleted={key}");
        }
        Some(command) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("未知命令：{command}"),
            )
            .into());
        }
    }

    Ok(())
}

async fn upload(store: &MediaStore) -> Result<(), Box<dyn std::error::Error>> {
    let image = RgbaImage::from_fn(1024, 768, |x, y| {
        Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
    });
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png)?;

    let key = store
        .upload_image(MediaKind::avatar("probe", Uuid::now_v7()), png.into_inner())
        .await?;

    println!("key={key}");
    println!("url={}", store.public_url(&key));
    Ok(())
}
