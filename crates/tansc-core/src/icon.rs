//! Icon preparation: resize to the key LCD, orient it, and encode it.

use image::codecs::bmp::BmpEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, ImageError};

use crate::kind::{Encoding, Kind, Rotation};

/// Renders `image` as key-ready bytes for `kind` (BMP or JPEG).
///
/// The image is scaled to fill the key without distortion (aspect ratio is
/// preserved and the overflow is cropped), then rotated/flipped as the deck
/// expects.
pub fn render(kind: Kind, image: DynamicImage) -> Result<Vec<u8>, ImageError> {
    let spec = kind.image_spec();

    let image = match spec.rotation {
        Rotation::None => image,
        Rotation::Cw90 => image.rotate90(),
    };

    let (width, height) = spec.size;
    let mut image = image.resize_to_fill(width, height, FilterType::Triangle);

    if spec.flip_horizontal {
        image = image.fliph();
    }
    if spec.flip_vertical {
        image = image.flipv();
    }

    let pixels = image.into_rgb8();
    let mut out = Vec::new();

    match spec.encoding {
        Encoding::Bmp => {
            BmpEncoder::new(&mut out).encode(
                pixels.as_raw(),
                width,
                height,
                ExtendedColorType::Rgb8,
            )?;
        }
        Encoding::Jpeg => {
            JpegEncoder::new_with_quality(&mut out, 90).encode(
                pixels.as_raw(),
                width,
                height,
                ExtendedColorType::Rgb8,
            )?;
        }
    }

    Ok(out)
}

/// Convenience wrapper around [`image::open`] for loading an icon file.
pub fn load(path: impl AsRef<std::path::Path>) -> Result<DynamicImage, ImageError> {
    image::open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    fn solid() -> DynamicImage {
        DynamicImage::new_rgb8(300, 200)
    }

    #[test]
    fn renders_jpeg_for_mk2() {
        let data = render(Kind::Mk2, solid()).unwrap();
        assert_eq!(&data[..2], &[0xff, 0xd8]);
        assert_eq!(
            image::load_from_memory(&data).unwrap().dimensions(),
            (72, 72)
        );
    }

    #[test]
    fn renders_bmp_for_original() {
        let data = render(Kind::Original, solid()).unwrap();
        assert_eq!(&data[..2], b"BM");
        assert_eq!(
            image::load_from_memory(&data).unwrap().dimensions(),
            (72, 72)
        );
    }

    #[test]
    fn renders_rotated_bmp_for_mini() {
        let data = render(Kind::Mini, solid()).unwrap();
        assert_eq!(&data[..2], b"BM");
        assert_eq!(
            image::load_from_memory(&data).unwrap().dimensions(),
            (80, 80)
        );
    }
}
