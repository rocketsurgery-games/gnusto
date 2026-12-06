//! Image handling: the whole of what Python's `filfre` used Pillow for.
//!
//! Reference images are opened, turned upright by their EXIF orientation,
//! flattened to RGB (the alpha channel is dropped, never composited) and
//! optionally resized. Generated images are decoded and written as RGB JPEG at
//! quality 90. There is no compositing.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};

/// The JPEG quality of every saved asset.
pub const JPEG_QUALITY: u8 = 90;

/// Opens `path` as an upright RGB image, resized to `size` x `size` if given.
///
/// # Errors
/// A message naming the file when it cannot be read or decoded.
pub fn load_reference_image(path: &Path, size: Option<u32>) -> Result<RgbImage, String> {
    let fail = |e: &dyn std::fmt::Display| format!("cannot read image {}: {e}", path.display());
    let reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| fail(&e))?;
    let mut decoder = reader.into_decoder().map_err(|e| fail(&e))?;
    let orientation = decoder.orientation().map_err(|e| fail(&e))?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| fail(&e))?;
    img.apply_orientation(orientation);
    let rgb = img.into_rgb8();
    Ok(match size {
        // Pillow's default resampling for `resize` is bicubic (Catmull-Rom).
        Some(side) => image::imageops::resize(&rgb, side, side, FilterType::CatmullRom),
        None => rgb,
    })
}

/// [`load_reference_image`] for each path, in order.
///
/// # Errors
/// The first image that cannot be loaded.
pub fn load_reference_images<P: AsRef<Path>>(
    paths: &[P],
    size: Option<u32>,
) -> Result<Vec<RgbImage>, String> {
    paths
        .iter()
        .map(|p| load_reference_image(p.as_ref(), size))
        .collect()
}

/// The PNG file bytes of `img`: how a reference image travels to the model.
///
/// # Errors
/// If PNG encoding fails.
pub fn png_bytes(img: &RgbImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|e| format!("cannot encode PNG: {e}"))?;
    Ok(out)
}

/// The JPEG file bytes of `img` at [`JPEG_QUALITY`].
///
/// # Errors
/// If JPEG encoding fails.
pub fn jpeg_bytes(img: &RgbImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(img)
        .map_err(|e| format!("cannot encode JPEG: {e}"))?;
    Ok(out)
}

/// Decodes an image file's bytes into RGB (alpha dropped).
///
/// # Errors
/// If the bytes are not a supported image.
pub fn decode_rgb(bytes: &[u8]) -> Result<RgbImage, String> {
    image::load_from_memory(bytes)
        .map(DynamicImage::into_rgb8)
        .map_err(|e| format!("cannot decode the generated image: {e}"))
}

/// Writes generated image bytes as an RGB JPEG (`fill`'s asset format: JPG
/// everywhere, no alpha), creating no directories.
///
/// # Errors
/// If the bytes do not decode or the file cannot be written.
pub fn write_jpeg(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let jpeg = jpeg_bytes(&decode_rgb(bytes)?)?;
    fs::write(path, jpeg).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// The bytes to write for `filfre generate -o path`: what the model returned
/// (as Python writes it), unless `path` names PNG or JPEG and the image is the
/// other one, in which case it is converted so the extension tells the truth.
///
/// # Errors
/// If a needed conversion fails.
pub fn bytes_for_output(path: &Path, generated: &[u8]) -> Result<Vec<u8>, String> {
    let wanted = match path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => ImageFormat::Jpeg,
        Some("png") => ImageFormat::Png,
        _ => return Ok(generated.to_vec()),
    };
    if image::guess_format(generated).is_ok_and(|have| have == wanted) {
        return Ok(generated.to_vec());
    }
    match wanted {
        ImageFormat::Jpeg => jpeg_bytes(&decode_rgb(generated)?),
        _ => {
            let img = image::load_from_memory(generated)
                .map_err(|e| format!("cannot decode the generated image: {e}"))?;
            let mut out = Vec::new();
            img.write_to(&mut Cursor::new(&mut out), wanted)
                .map_err(|e| format!("cannot encode {wanted:?}: {e}"))?;
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, Rgba, RgbaImage};

    fn save(dir: &Path, name: &str, img: &RgbImage) -> std::path::PathBuf {
        let path = dir.join(name);
        img.save(&path).unwrap();
        path
    }

    #[test]
    fn a_reference_image_loads_as_rgb() {
        let dir = tempfile::tempdir().unwrap();
        let path = save(
            dir.path(),
            "test.png",
            &RgbImage::from_pixel(100, 100, Rgb([255, 0, 0])),
        );
        let img = load_reference_image(&path, None).unwrap();
        assert_eq!(img.dimensions(), (100, 100));
        assert_eq!(*img.get_pixel(0, 0), Rgb([255, 0, 0]));
    }

    #[test]
    fn a_reference_image_resizes_to_a_square() {
        let dir = tempfile::tempdir().unwrap();
        let path = save(
            dir.path(),
            "test.png",
            &RgbImage::from_pixel(200, 120, Rgb([0, 0, 255])),
        );
        let img = load_reference_image(&path, Some(64)).unwrap();
        assert_eq!(img.dimensions(), (64, 64));
        assert_eq!(*img.get_pixel(30, 30), Rgb([0, 0, 255]));
    }

    #[test]
    fn several_reference_images_load_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (1..=3)
            .map(|w| save(dir.path(), &format!("test{w}.png"), &RgbImage::new(w, 1)))
            .collect();
        let widths: Vec<u32> = load_reference_images(&paths, None)
            .unwrap()
            .iter()
            .map(RgbImage::width)
            .collect();
        assert_eq!(widths, [1, 2, 3]);
    }

    #[test]
    fn a_missing_reference_image_names_the_file() {
        let err = load_reference_image(Path::new("nope/missing.png"), None).unwrap_err();
        assert!(
            err.starts_with("cannot read image nope/missing.png"),
            "{err}"
        );
    }

    #[test]
    fn alpha_is_dropped_not_composited() {
        let png = {
            let img = RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 0]));
            let mut out = Vec::new();
            img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
                .unwrap();
            out
        };
        assert_eq!(
            *decode_rgb(&png).unwrap().get_pixel(0, 0),
            Rgb([10, 20, 30])
        );
    }

    /// A JPEG of a 4x2 picture whose EXIF says "rotate 90 degrees clockwise to
    /// view" (orientation 6), written by hand: SOI, an APP1 `Exif` segment,
    /// then the rest of the encoded file.
    fn rotated_jpeg() -> Vec<u8> {
        let plain = jpeg_bytes(&RgbImage::from_pixel(4, 2, Rgb([200, 200, 200]))).unwrap();
        let mut tiff = b"MM\0\x2a\0\0\0\x08".to_vec();
        tiff.extend([0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0]);
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(tiff);
        let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
        out.extend(u16::try_from(app1.len() + 2).unwrap().to_be_bytes());
        out.extend(app1);
        out.extend(&plain[2..]);
        out
    }

    #[test]
    fn exif_orientation_turns_the_image_upright() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("phone.jpg");
        fs::write(&path, rotated_jpeg()).unwrap();
        let img = load_reference_image(&path, None).unwrap();
        assert_eq!(img.dimensions(), (2, 4));
    }

    #[test]
    fn saved_assets_are_rgb_jpegs() {
        let png = png_bytes(&RgbImage::from_pixel(8, 4, Rgb([1, 2, 3]))).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        write_jpeg(&path, &png).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(image::guess_format(&bytes).unwrap(), ImageFormat::Jpeg);
        assert_eq!(
            image::load_from_memory(&bytes)
                .unwrap()
                .into_rgb8()
                .dimensions(),
            (8, 4)
        );
    }

    #[test]
    fn output_bytes_are_kept_unless_the_extension_contradicts_them() {
        let png = png_bytes(&RgbImage::new(3, 3)).unwrap();
        let keep = |name: &str| bytes_for_output(Path::new(name), &png).unwrap() == png;
        assert!(keep("a.png") && keep("a.PNG") && keep("a.webp") && keep("a") && keep("a.bin"));
        let jpeg = bytes_for_output(Path::new("a.jpeg"), &png).unwrap();
        assert_eq!(image::guess_format(&jpeg).unwrap(), ImageFormat::Jpeg);
        let back = bytes_for_output(Path::new("a.png"), &jpeg).unwrap();
        assert_eq!(image::guess_format(&back).unwrap(), ImageFormat::Png);
    }
}
