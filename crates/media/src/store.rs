use s3::{Bucket, creds::Credentials, region::Region};
use tokio::task;
use uuid::Uuid;

use crate::image_processing::{ImageSpec, OutputFormat, process_image};
use crate::{MediaConfig, MediaError};

/// 头像输出最大边长。
const AVATAR_MAX_SIDE: u32 = 512;
/// 品牌 logo 输出最大边长。
const BRAND_LOGO_MAX_SIDE: u32 = 512;
/// 店铺 logo 输出最大边长。
const SHOP_LOGO_MAX_SIDE: u32 = 512;
/// 商品图输出最大边长。
const PRODUCT_IMAGE_MAX_SIDE: u32 = 1600;
/// 商品图 JPEG 质量。
const PRODUCT_IMAGE_JPEG_QUALITY: u8 = 85;

/// 图片用途，决定对象 key 和图片规格。
///
/// key 里的 owner 在构造时就确定，调用 `upload_image` 时不用再传。
#[derive(Debug, Clone, Copy)]
pub enum MediaKind {
    /// 账号头像：`avatars/{role}/{user_id}/{uuid}.png`
    Avatar { role: &'static str, user_id: Uuid },
    /// 商品图：`products/{shop_id}/{uuid}.jpg`
    ProductImage { shop_id: Uuid },
    /// 品牌 logo：`brands/{uuid}.png`
    BrandLogo,
    /// 店铺 logo：`shops/{shop_id}/{uuid}.png`
    ShopLogo { shop_id: Uuid },
}

impl MediaKind {
    pub fn avatar(role: &'static str, user_id: Uuid) -> Self {
        Self::Avatar { role, user_id }
    }

    pub fn product_image(shop_id: Uuid) -> Self {
        Self::ProductImage { shop_id }
    }

    pub fn brand_logo() -> Self {
        Self::BrandLogo
    }

    pub fn shop_logo(shop_id: Uuid) -> Self {
        Self::ShopLogo { shop_id }
    }

    fn object_key(self) -> String {
        match self {
            Self::Avatar { role, user_id } => {
                format!("avatars/{role}/{user_id}/{}.png", Uuid::now_v7())
            }
            Self::ProductImage { shop_id } => {
                format!("products/{shop_id}/{}.jpg", Uuid::now_v7())
            }
            Self::BrandLogo => format!("brands/{}.png", Uuid::now_v7()),
            Self::ShopLogo { shop_id } => {
                format!("shops/{shop_id}/{}.png", Uuid::now_v7())
            }
        }
    }

    fn image_spec(self) -> ImageSpec {
        match self {
            Self::Avatar { .. } => ImageSpec {
                max_side: AVATAR_MAX_SIDE,
                output: OutputFormat::Png,
            },
            Self::ProductImage { .. } => ImageSpec {
                max_side: PRODUCT_IMAGE_MAX_SIDE,
                output: OutputFormat::Jpeg {
                    quality: PRODUCT_IMAGE_JPEG_QUALITY,
                },
            },
            Self::BrandLogo => ImageSpec {
                max_side: BRAND_LOGO_MAX_SIDE,
                output: OutputFormat::Png,
            },
            Self::ShopLogo { .. } => ImageSpec {
                max_side: SHOP_LOGO_MAX_SIDE,
                output: OutputFormat::Png,
            },
        }
    }
}

/// 图片上传 / 删除 / 公开地址。
pub struct MediaStore {
    bucket: Box<Bucket>,
    public_base_url: String,
    max_upload_bytes: usize,
}

impl MediaStore {
    pub fn new(config: MediaConfig) -> Result<Self, MediaError> {
        let credentials = Credentials::new(
            Some(&config.access_key),
            Some(&config.secret_key),
            None,
            None,
            None,
        )
        .map_err(|err| MediaError::Config(format!("Garage 访问密钥配置失败：{err}")))?;

        // Garage 是自建 S3，用 path-style 地址（endpoint/bucket/key）。
        let region = Region::Custom {
            region: config.region,
            endpoint: config.endpoint,
        };
        let bucket = Bucket::new(&config.bucket, region, credentials)
            .map_err(|err| MediaError::Storage(format!("创建 Garage 客户端失败：{err}")))?
            .with_path_style();

        Ok(Self {
            bucket,
            public_base_url: config.public_base_url,
            max_upload_bytes: config.max_upload_bytes,
        })
    }

    /// 处理并上传一张图片，返回对象 key。
    ///
    /// 失败时不会留下半张图：图片处理在 PUT 之前完成。
    pub async fn upload_image(
        &self,
        kind: MediaKind,
        bytes: Vec<u8>,
    ) -> Result<String, MediaError> {
        if bytes.len() > self.max_upload_bytes {
            return Err(MediaError::TooLarge {
                limit: self.max_upload_bytes,
            });
        }

        // 解码 / 缩放是 CPU 活，放阻塞线程池，避免卡住 async runtime。
        let spec = kind.image_spec();
        let encoded = task::spawn_blocking(move || process_image(bytes, spec))
            .await
            .map_err(|err| MediaError::Storage(format!("图片处理失败：{err}")))??;

        let key = kind.object_key();
        self.bucket
            .put_object_with_content_type(&key, &encoded, spec.output.content_type())
            .await
            .map_err(|err| MediaError::Storage(format!("保存图片失败（内部编号 {key}）：{err}")))?;

        Ok(key)
    }

    /// 删除对象。S3 的 DELETE 幂等，对象不存在也返回成功。
    pub async fn delete(&self, key: &str) -> Result<(), MediaError> {
        self.bucket
            .delete_object(key)
            .await
            .map_err(|err| MediaError::Storage(format!("删除图片失败（内部编号 {key}）：{err}")))?;
        Ok(())
    }

    /// 拼接公开访问地址；只做字符串拼接，不发请求。
    pub fn public_url(&self, key: &str) -> String {
        format!(
            "{}/{}",
            self.public_base_url.trim_end_matches('/'),
            key.trim_start_matches('/')
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> MediaStore {
        MediaStore {
            bucket: Bucket::new(
                "media",
                Region::Custom {
                    region: "garage".to_string(),
                    endpoint: "http://127.0.0.1:3900".to_string(),
                },
                Credentials::new(Some("key"), Some("secret"), None, None, None).expect("测试凭据"),
            )
            .expect("测试 bucket"),
            public_base_url: "http://media.localhost:3902/".to_string(),
            max_upload_bytes: 5 * 1024 * 1024,
        }
    }

    #[test]
    fn avatar_key_has_role_and_user_id() {
        let user_id = Uuid::now_v7();
        let key = MediaKind::avatar("customer", user_id).object_key();
        assert!(key.starts_with(&format!("avatars/customer/{user_id}/")));
        assert!(key.ends_with(".png"));
    }

    #[test]
    fn product_key_has_shop_id() {
        let shop_id = Uuid::now_v7();
        let key = MediaKind::product_image(shop_id).object_key();
        assert!(key.starts_with(&format!("products/{shop_id}/")));
        assert!(key.ends_with(".jpg"));
    }

    #[test]
    fn public_url_joins_without_double_slash() {
        let store = test_store();
        assert_eq!(
            store.public_url("/avatars/customer/xxx.png"),
            "http://media.localhost:3902/avatars/customer/xxx.png"
        );
    }
}
