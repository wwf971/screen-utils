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

/// the grid drawn on a blank picture: dots or lines a `spacing` apart, in a color of their own
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    Dots,
    Lines,
}

/// A picture of one color, with a grid drawn on it when asked (a whiteboard): the grid's color a little
/// darker than the ground on a light one, a little lighter on a dark one; a dot is two pixels, a line one
pub fn blank(width: u32, height: u32, rgb: [u8; 3], grid: Option<(Grid, u32)>) -> Frame {
    let mut bgra = [rgb[2], rgb[1], rgb[0], 255].repeat(width as usize * height as usize);
    if let Some((kind, spacing)) = grid.filter(|(_, spacing)| *spacing >= 4) {
        let light = u32::from(rgb[0]) * 299 + u32::from(rgb[1]) * 587 + u32::from(rgb[2]) * 114 > 128_000;
        let mix = |channel: u8| -> u8 { if light { (f32::from(channel) * 0.82) as u8 } else { (f32::from(channel) + (255.0 - f32::from(channel)) * 0.22) as u8 } };
        let ink = [mix(rgb[2]), mix(rgb[1]), mix(rgb[0]), 255];
        let mut put = |x: u32, y: u32| {
            if x < width && y < height {
                let at = (y as usize * width as usize + x as usize) * 4;
                bgra[at..at + 4].copy_from_slice(&ink);
            }
        };
        match kind {
            Grid::Lines => {
                for y in 0..height {
                    for x in 0..width {
                        if x % spacing == spacing / 2 || y % spacing == spacing / 2 {
                            put(x, y);
                        }
                    }
                }
            }
            Grid::Dots => {
                for y in (spacing / 2..height).step_by(spacing as usize) {
                    for x in (spacing / 2..width).step_by(spacing as usize) {
                        put(x, y);
                        put(x + 1, y);
                        put(x, y + 1);
                        put(x + 1, y + 1);
                    }
                }
            }
        }
    }
    Frame { width, height, bgra }
}

/// A PNG of a palette of at most `color_count` colors (2 to 256), and how many it holds: the colors of the
/// image themselves when it has no more (nothing lost), else as many learnt from it (NeuQuant), each
/// pixel the nearest of them, never dithered (the edges of letters stay sharp, a gradient bands); the
/// indices packed in as few bits as the palette needs. Small for screenshots of text and windows.
pub fn png_palette_encode(frame: &Frame, color_count: usize) -> Result<(Vec<u8>, usize)> {
    let color_count = color_count.clamp(2, 256);
    let rgba = frame.rgba();
    // the colors themselves, when they are few enough
    let mut exact: std::collections::HashMap<[u8; 3], u8> = std::collections::HashMap::new();
    let mut palette: Vec<u8> = Vec::new();
    let mut is_exact = true;
    for pixel in rgba.chunks_exact(4) {
        let key = [pixel[0], pixel[1], pixel[2]];
        if exact.contains_key(&key) {
            continue;
        }
        if exact.len() == color_count {
            is_exact = false;
            break;
        }
        exact.insert(key, exact.len() as u8);
        palette.extend_from_slice(&key);
    }
    let mut index_list = Vec::with_capacity(rgba.len() / 4);
    if is_exact {
        index_list.extend(rgba.chunks_exact(4).map(|pixel| exact[&[pixel[0], pixel[1], pixel[2]]]));
    } else {
        let learnt = color_quant::NeuQuant::new(10, color_count, &rgba);
        palette = learnt.color_map_rgb();
        // a screenshot repeats its colors: each is looked up once
        let mut index_by_color: std::collections::HashMap<u32, u8> = std::collections::HashMap::new();
        for pixel in rgba.chunks_exact(4) {
            let key = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], 0]);
            let index = *index_by_color.entry(key).or_insert_with(|| learnt.index_of(pixel) as u8);
            index_list.push(index);
        }
    }
    let used = palette.len() / 3;
    let (depth, bits) = match used {
        0..=2 => (png::BitDepth::One, 1usize),
        3..=4 => (png::BitDepth::Two, 2),
        5..=16 => (png::BitDepth::Four, 4),
        _ => (png::BitDepth::Eight, 8),
    };
    let (width, height) = (frame.width as usize, frame.height as usize);
    let row_bytes = (width * bits).div_ceil(8);
    let mut packed = vec![0u8; row_bytes * height];
    for row in 0..height {
        for column in 0..width {
            let index = index_list[row * width + column];
            let bit = column * bits;
            packed[row * row_bytes + bit / 8] |= index << (8 - bits - bit % 8);
        }
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, frame.width, frame.height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(depth);
        encoder.set_palette(palette);
        encoder.set_compression(png::Compression::High);
        // a palette's indices compress best unfiltered
        encoder.set_filter(png::Filter::NoFilter);
        let mut writer = encoder.write_header().map_err(|error| external(format!("the PNG could not be written: {error}")))?;
        writer.write_image_data(&packed).map_err(|error| external(format!("the PNG could not be written: {error}")))?;
    }
    Ok((out, used))
}

/// a WebP of the pixels, nothing lost (what Save writes over a .webp file; a smaller one with loss is
/// made by the page, as a browser makes it)
pub fn webp_encode(frame: &Frame) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(&frame.rgba(), frame.width, frame.height, ExtendedColorType::Rgba8).map_err(|error| external(format!("the WebP could not be written: {error}")))?;
    Ok(out)
}

/// A rectangle of a plane cut out of pictures placed on it (each at its own rectangle of the plane, as the
/// screens of a desktop stand side by side): the part of each picture inside it copied where it stands,
/// what no picture covers black. A rectangle no picture reaches is refused.
pub fn compose(part_list: &[(Rect, &Frame)], rect: &Rect) -> Result<Frame> {
    if !part_list.iter().any(|(place, _)| place.clip(rect).is_some()) {
        return Err(invalid("the rectangle holds no pixel of any screen"));
    }
    let (width, height) = (rect.width as usize, rect.height as usize);
    let mut bgra = [0u8, 0, 0, 255].repeat(width * height);
    for (place, frame) in part_list {
        // what of the picture is inside the rectangle (a picture smaller than its place is read as far as it goes)
        let Some(inside) = place.clip(rect).and_then(|inside| inside.clip(&Rect::new(place.x, place.y, frame.width, frame.height))) else { continue };
        let row_bytes = inside.width as usize * 4;
        for row in 0..inside.height as usize {
            let from = ((inside.y - place.y) as usize + row) * frame.width as usize * 4 + (inside.x - place.x) as usize * 4;
            let to = ((inside.y - rect.y) as usize + row) * width * 4 + (inside.x - rect.x) as usize * 4;
            bgra[to..to + row_bytes].copy_from_slice(&frame.bgra[from..from + row_bytes]);
        }
    }
    Ok(Frame { width: rect.width, height: rect.height, bgra })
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

    #[test]
    fn a_blank_picture_is_its_color_with_its_grid() {
        let plain = blank(5, 4, [255, 255, 255], None);
        assert!(plain.bgra.chunks_exact(4).all(|pixel| pixel == [255, 255, 255, 255]));
        // lines 10 apart, the first at 5: darker than the white ground
        let lined = blank(20, 20, [255, 255, 255], Some((Grid::Lines, 10)));
        let at = |frame: &Frame, x: usize, y: usize| frame.bgra[(y * 20 + x) * 4];
        assert_eq!((at(&lined, 5, 0), at(&lined, 0, 15), at(&lined, 1, 1)), (209, 209, 255));
        // dots on a black ground: lighter than it, two pixels a side
        let dotted = blank(20, 20, [0, 0, 0], Some((Grid::Dots, 10)));
        let at = |x: usize, y: usize| dotted.bgra[(y * 20 + x) * 4];
        assert_eq!((at(5, 5), at(6, 6), at(7, 5), at(0, 0)), (56, 56, 0, 0));
    }

    #[test]
    fn a_picture_of_few_colors_keeps_them_and_one_of_many_is_given_fewer() {
        // 8 x 6 of 48 colors: kept whole within 64, learnt within 16
        let (whole, used) = png_palette_encode(&frame(), 64).unwrap();
        assert_eq!(used, 48);
        assert_eq!(decode(&whole).unwrap().bgra, frame().bgra);
        let (fewer, used) = png_palette_encode(&frame(), 16).unwrap();
        assert!(used <= 16);
        let read = decode(&fewer).unwrap();
        assert_eq!((read.width, read.height), (8, 6));
        // two colors: a bit a pixel, read back as they were
        let two = Frame { width: 9, height: 2, bgra: (0..18).flat_map(|at| if at % 3 == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] }).collect() };
        let (packed, used) = png_palette_encode(&two, 2).unwrap();
        assert_eq!(used, 2);
        assert_eq!(decode(&packed).unwrap().bgra, two.bgra);
        assert_eq!(decode(&webp_encode(&frame()).unwrap()).unwrap().bgra, frame().bgra);
    }

    #[test]
    fn a_rectangle_across_two_pictures_takes_a_part_of_each() {
        // two screens of 8 x 6, the second at the right of the first and 2 lower
        let (left, right) = (frame(), frame());
        let part_list = [(Rect::new(0, 0, 8, 6), &left), (Rect::new(8, 2, 8, 6), &right)];
        let cut = compose(&part_list, &Rect::new(6, 0, 4, 4)).unwrap();
        assert_eq!((cut.width, cut.height), (4, 4));
        let at = |x: usize, y: usize| &cut.bgra[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        // the first screen's pixel (6, 0), (7, 3)
        assert_eq!(at(0, 0), &[60, 0, 200, 255]);
        assert_eq!(at(1, 3), &[70, 30, 200, 255]);
        // above the second screen: black
        assert_eq!(at(2, 0), &[0, 0, 0, 255]);
        // the second screen's pixel (0, 0) at the plane's (8, 2), (1, 1) at (9, 3)
        assert_eq!(at(2, 2), &[0, 0, 200, 255]);
        assert_eq!(at(3, 3), &[10, 10, 200, 255]);
        // nowhere near a picture
        assert!(compose(&part_list, &Rect::new(40, 40, 4, 4)).is_err());
    }
}
