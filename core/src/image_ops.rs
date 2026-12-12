//! Pixels written as files and read back, cut and scaled (doc/scap_impl.md#images): PNG (what a
//! capture is kept as, nothing lost), JPEG (smaller, for photographs), BMP (written at once, for the
//! frozen screen a region is chosen on).

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

use crate::capture::{Frame, Rect};
use crate::error::{Result, external, invalid};

/// a PNG of the pixels; `is_fast` when it is written while a person waits (a capture kept), small
/// otherwise (a file saved)
pub fn png_encode(frame: &Frame, is_fast: bool) -> Result<Vec<u8>> {
    let rgb = rgb_of(frame);
    let mut out = Vec::new();
    let (compression, filter) = if is_fast { (CompressionType::Fast, FilterType::Adaptive) } else { (CompressionType::Best, FilterType::Adaptive) };
    PngEncoder::new_with_quality(&mut out, compression, filter).write_image(&rgb, frame.width, frame.height, ExtendedColorType::Rgb8).map_err(|error| external(format!("the PNG could not be written: {error}")))?;
    Ok(out)
}

/// a JPEG of the pixels at a quality of 1 to 100
pub fn jpeg_encode(frame: &Frame, quality: u8) -> Result<Vec<u8>> {
    let rgb = rgb_of(frame);
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100)).write_image(&rgb, frame.width, frame.height, ExtendedColorType::Rgb8).map_err(|error| external(format!("the JPEG could not be written: {error}")))?;
    Ok(out)
}

fn rgb_of(frame: &Frame) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(frame.width as usize * frame.height as usize * 3);
    for pixel in frame.bgra.chunks_exact(4) {
        rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
    }
    rgb
}

/// a BMP of the pixels (24 bits, rows from the bottom): no work but copying, read by every browser
pub fn bmp_encode(frame: &Frame) -> Vec<u8> {
    let (width, height) = (frame.width as usize, frame.height as usize);
    let row_length = (width * 3 + 3) & !3;
    let data_length = row_length * height;
    let mut out = Vec::with_capacity(54 + data_length);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + data_length) as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_length as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let pad = [0u8; 3];
    for row in (0..height).rev() {
        let line = &frame.bgra[row * width * 4..(row + 1) * width * 4];
        for pixel in line.chunks_exact(4) {
            out.extend_from_slice(&pixel[..3]);
        }
        out.extend_from_slice(&pad[..row_length - width * 3]);
    }
    out
}

/// the pixels of an image file (PNG, JPEG, BMP)
pub fn decode(bytes: &[u8]) -> Result<Frame> {
    let image = image::load_from_memory(bytes).map_err(|error| invalid(format!("the image could not be read: {error}")))?.to_rgba8();
    let (width, height) = image.dimensions();
    Ok(Frame::from_rgba(width, height, image.into_raw()))
}

/// the width and height an image file says it has, without reading its pixels
pub fn size_of(bytes: &[u8]) -> Result<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|reader| reader.into_dimensions().ok()).ok_or_else(|| invalid("the image could not be read"))
}

/// the part of an image inside a rectangle of its own pixels
pub fn crop(frame: &Frame, rect: &Rect) -> Result<Frame> {
    let Some(inside) = rect.clip(&Rect::new(0, 0, frame.width, frame.height)) else { return Err(invalid("the rectangle holds no pixel of the image")) };
    let mut bgra = Vec::with_capacity(inside.width as usize * inside.height as usize * 4);
    for row in inside.y as usize..inside.bottom() as usize {
        let start = (row * frame.width as usize + inside.x as usize) * 4;
        bgra.extend_from_slice(&frame.bgra[start..start + inside.width as usize * 4]);
    }
    Ok(Frame { width: inside.width, height: inside.height, bgra })
}

/// an image at another size (Lanczos: sharp when made smaller)
pub fn resize(frame: &Frame, width: u32, height: u32) -> Result<Frame> {
    if width == 0 || height == 0 || width > 30_000 || height > 30_000 {
        return Err(invalid("an image is 1 to 30000 pixels wide and high"));
    }
    let Some(image) = RgbaImage::from_raw(frame.width, frame.height, frame.rgba()) else { return Err(invalid("the image is broken")) };
    let resized = image::imageops::resize(&image, width, height, image::imageops::FilterType::Lanczos3);
    Ok(Frame::from_rgba(width, height, resized.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        let mut bgra = Vec::new();
        for y in 0..6u8 {
            for x in 0..8u8 {
                bgra.extend_from_slice(&[x * 10, y * 10, 200, 255]);
            }
        }
        Frame { width: 8, height: 6, bgra }
    }

    #[test]
    fn a_png_keeps_every_pixel() {
        let read = decode(&png_encode(&frame(), true).unwrap()).unwrap();
        assert_eq!((read.width, read.height), (8, 6));
        assert_eq!(read.bgra, frame().bgra);
        assert_eq!(size_of(&png_encode(&frame(), false).unwrap()).unwrap(), (8, 6));
        assert_eq!(decode(&bmp_encode(&frame())).unwrap().bgra, frame().bgra);
        assert_eq!(size_of(&jpeg_encode(&frame(), 90).unwrap()).unwrap(), (8, 6));
    }

    #[test]
    fn a_crop_is_clipped_to_the_image() {
        let cut = crop(&frame(), &Rect::new(6, 4, 10, 10)).unwrap();
        assert_eq!((cut.width, cut.height), (2, 2));
        assert_eq!(&cut.bgra[..4], &[60, 40, 200, 255]);
        assert!(crop(&frame(), &Rect::new(8, 0, 4, 4)).is_err());
        assert_eq!(resize(&frame(), 4, 3).unwrap().bgra.len(), 4 * 3 * 4);
    }
}
