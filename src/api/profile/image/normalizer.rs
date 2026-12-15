use std::io::Cursor;

use axum::http::StatusCode;
use image::{DynamicImage, ExtendedColorType, codecs::webp::WebPEncoder};

use crate::storage::database::ImageType;

use super::validator::ValidatedImage;

#[derive(Debug)]
pub enum ImageNormalizationError {
    Encode,
}

impl ImageNormalizationError {
    pub fn status_code(&self) -> StatusCode {
        // These should generally be 500s because validation has already
        // established that the image is valid.
        StatusCode::INTERNAL_SERVER_ERROR
    }
}

/// An image in the canonical representation used by object storage.
///
/// Normalized images are always:
/// - WebP
/// - stripped of source metadata
/// - correctly oriented
/// - within the normalized dimension limits
///
/// The bytes in `data` are safe to upload directly to object storage.
pub struct NormalizedImage {
    pub image_type: ImageType,
    pub data: Vec<u8>,
    pub content_type: &'static str,
    pub width: u32,
    pub height: u32,
}

pub struct ImageNormalizer;

impl ImageNormalizer {
    pub fn normalize(image: ValidatedImage) -> Result<NormalizedImage, ImageNormalizationError> {
        let image_type = image.image_type;

        let image = Self::normalize_dimensions(image_type, image.image);

        let width = image.width();
        let height = image.height();
        let data = Self::encode_webp(&image)?;

        Ok(NormalizedImage { image_type, data, content_type: "image/webp", width, height })
    }

    fn normalize_dimensions(image_type: ImageType, image: DynamicImage) -> DynamicImage {
        let rules = image_type.rules();

        if image.width() <= rules.output_max_width && image.height() <= rules.output_max_height {
            return image;
        }

        image.resize(rules.output_max_width, rules.output_max_height, image::imageops::FilterType::Lanczos3)
    }

    fn encode_webp(image: &DynamicImage) -> Result<Vec<u8>, ImageNormalizationError> {
        let rgba = image.to_rgba8();
        let mut data = Cursor::new(Vec::new());

        WebPEncoder::new_lossless(&mut data).encode(rgba.as_raw(), rgba.width(), rgba.height(), ExtendedColorType::Rgba8).map_err(|_| ImageNormalizationError::Encode)?;

        Ok(data.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webp_encoder_preserves_rgba_pixels() {
        let image = DynamicImage::ImageRgba8(image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 127]).unwrap());

        let encoded = ImageNormalizer::encode_webp(&image).unwrap();
        let decoded = image::load_from_memory_with_format(&encoded, image::ImageFormat::WebP).unwrap();

        assert_eq!(decoded.to_rgba8(), image.to_rgba8());
    }
}
