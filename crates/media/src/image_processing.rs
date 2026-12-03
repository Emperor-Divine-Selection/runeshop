use std::io::Cursor;

use image::{
    DynamicImage, ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder, imageops::FilterType,
};

use crate::MediaError;

/// 源图最大边长；超过直接拒绝，避免解码耗尽内存。
const MAX_SOURCE_SIDE: u32 = 8192;
/// 解码期间允许的最大内存分配。
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;

/// 输出规格，由 [`crate::MediaKind`] 决定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImageSpec {
    pub(crate) max_side: u32,
    pub(crate) output: OutputFormat,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum OutputFormat {
    Png,
    Jpeg { quality: u8 },
}

impl OutputFormat {
    pub(crate) fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg { .. } => "image/jpeg",
        }
    }
}

/// 解码 → 缩放 → 按 `spec` 重新编码。
///
/// 重新编码会丢掉 EXIF 等元数据，也保证输出一定是位图。
pub(crate) fn process_image(bytes: Vec<u8>, spec: ImageSpec) -> Result<Vec<u8>, MediaError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|err| MediaError::InvalidImage(format!("这个文件不是支持的图片格式：{err}")))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    reader.limits(limits);

    let image = reader
        .decode()
        .map_err(|err| MediaError::InvalidImage(format!("图片内容损坏，无法读取：{err}")))?;

    let (target_width, target_height) = fit_within(image.width(), image.height(), spec.max_side);
    let resized = image.resize_exact(target_width, target_height, FilterType::Lanczos3);

    encode(&resized, spec.output)
}

fn encode(image: &DynamicImage, output: OutputFormat) -> Result<Vec<u8>, MediaError> {
    let mut buffer = Cursor::new(Vec::new());
    match output {
        OutputFormat::Png => image.write_to(&mut buffer, ImageFormat::Png),
        OutputFormat::Jpeg { quality } => {
            JpegEncoder::new_with_quality(&mut buffer, quality).encode_image(image)
        }
    }
    .map_err(|err| MediaError::InvalidImage(format!("图片转换失败：{err}")))?;

    Ok(buffer.into_inner())
}

/// 等比缩放到 `max_side` 以内；小于上限时保持原尺寸，不放大。
fn fit_within(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    if width <= max_side && height <= max_side {
        return (width, height);
    }

    if width >= height {
        let scaled_height =
            (u64::from(height) * u64::from(max_side) / u64::from(width)).max(1) as u32;
        (max_side, scaled_height)
    } else {
        let scaled_width =
            (u64::from(width) * u64::from(max_side) / u64::from(height)).max(1) as u32;
        (scaled_width, max_side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    const AVATAR_SPEC: ImageSpec = ImageSpec {
        max_side: 512,
        output: OutputFormat::Png,
    };
    const PRODUCT_SPEC: ImageSpec = ImageSpec {
        max_side: 1600,
        output: OutputFormat::Jpeg { quality: 85 },
    };

    fn png_fixture(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_pixel(width, height, Rgba([10, 20, 30, 255]));
        let mut output = Cursor::new(Vec::new());
        image
            .write_to(&mut output, ImageFormat::Png)
            .expect("编码测试图片");
        output.into_inner()
    }

    fn decode(bytes: Vec<u8>) -> DynamicImage {
        ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .expect("识别输出格式")
            .decode()
            .expect("解码输出")
    }

    #[test]
    fn fit_within_keeps_small_images() {
        assert_eq!(fit_within(100, 80, 512), (100, 80));
    }

    #[test]
    fn fit_within_limits_long_side() {
        assert_eq!(fit_within(1024, 512, 512), (512, 256));
        assert_eq!(fit_within(512, 1024, 512), (256, 512));
    }

    #[test]
    fn process_avatar_shrinks_to_512_png() {
        let output = process_image(png_fixture(1024, 256), AVATAR_SPEC).expect("处理成功");
        assert_eq!(
            image::guess_format(&output).expect("识别格式"),
            ImageFormat::Png
        );

        let image = decode(output);
        assert_eq!((image.width(), image.height()), (512, 128));
    }

    #[test]
    fn process_product_shrinks_to_1600_jpeg() {
        let output = process_image(png_fixture(3200, 800), PRODUCT_SPEC).expect("处理成功");
        assert_eq!(
            image::guess_format(&output).expect("识别格式"),
            ImageFormat::Jpeg
        );

        let image = decode(output);
        assert_eq!((image.width(), image.height()), (1600, 400));
    }

    #[test]
    fn process_image_rejects_non_image() {
        let error = process_image(b"not an image".to_vec(), AVATAR_SPEC).expect_err("应当拒绝");
        assert!(matches!(error, MediaError::InvalidImage(_)));
    }
}
