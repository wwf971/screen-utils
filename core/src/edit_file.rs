//! The drawing of a capture kept in the PNG it is saved as, so the file opened again, even by an app
//! that has forgotten the capture, is edited again: its shapes moved, changed, removed
//! (doc/scap_core.md#a-drawing-kept-in-its-file). Done as Excalidraw keeps its scene in a PNG and draw.io
//! its diagram: a text chunk of the PNG (`iTXt`, compressed), named by the type of what it holds,
//! `application/vnd.screen-capture.edit+json`, which any reader of PNG skips and `exiftool` lists.
//!
//! What it holds, a JSON document:
//!
//! ```text
//! format: screen-capture.edit     formatVersion: 1
//! id, name, time, mode, width, height    the capture it was saved from
//! annotationList                  the shapes drawn, as the capture keeps them (draw/shape.js)
//! image: { type: image/png, data }       the picture they are drawn over (base64): the shapes are
//!                                 drawn into the pixels of the file, so what is under them is here
//! pictureHash                     sha256: of the pixels saved (RGB): a file changed since by
//!                                 another program no longer matches, and opens as a plain picture
//! ```
//!
//! **The file then holds the picture as it was before the shapes**: what a shape covers can be read
//! from it. So it is chosen (`save.isEditKept`, off by default), and the setting says so.

use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::capture::Frame;
use crate::error::{Result, invalid};

pub const KEYWORD: &str = "application/vnd.screen-capture.edit+json";
pub const FORMAT: &str = "screen-capture.edit";
pub const FORMAT_VERSION: u64 = 1;

/// the hash of the pixels of a picture, as the document keeps it: `sha256:` and hex, of its RGB
pub fn picture_hash(frame: &Frame) -> String {
    let mut hasher = Sha256::new();
    let mut row = Vec::with_capacity(frame.width as usize * 3);
    for line in frame.bgra.chunks(frame.width.max(1) as usize * 4) {
        row.clear();
        for pixel in line.chunks_exact(4) {
            row.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        hasher.update(&row);
    }
    let digest = hasher.finalize();
    format!("sha256:{}", digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>())
}

/// the document of a drawing: the capture, its shapes, the picture under them (PNG bytes), the hash of
/// the picture saved
pub fn document_make(capture: &Value, annotation_list: &[Value], image_png: &[u8], picture: &Frame) -> Value {
    json!({
        "format": FORMAT,
        "formatVersion": FORMAT_VERSION,
        "id": capture["id"],
        "name": capture["name"],
        "time": capture["time"],
        "mode": capture["mode"],
        "width": capture["width"],
        "height": capture["height"],
        "annotationList": annotation_list,
        "image": { "type": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(image_png) },
        "pictureHash": picture_hash(picture),
    })
}

/// A PNG with a drawing put in: its chunks as they are, a compressed `iTXt` of the document before
/// `IEND` (one of the same name there before is left out). rust-common's `common-png-text`
pub fn png_with_edit(png: &[u8], document: &Value) -> Result<Vec<u8>> {
    Ok(common_png_text::png_text_put(png, KEYWORD, &document.to_string())?)
}

/// The document of a drawing a PNG holds: None when it holds none (or is no PNG); an error when it holds
/// one that cannot be read
pub fn edit_of_png(png: &[u8]) -> Result<Option<Value>> {
    let Some(text) = common_png_text::png_text_of(png, KEYWORD).map_err(|error| invalid(format!("the drawing in the file could not be read: {}", error.message)))? else { return Ok(None) };
    let document: Value = serde_json::from_str(&text).map_err(|error| invalid(format!("the drawing in the file could not be read: {error}")))?;
    if document.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(invalid("the drawing in the file is of another kind"));
    }
    Ok(Some(document))
}

/// the picture the shapes of a document are drawn over: its PNG bytes
pub fn image_of(document: &Value) -> Result<Vec<u8>> {
    let data = document["image"]["data"].as_str().ok_or_else(|| invalid("the drawing in the file holds no picture"))?;
    base64::engine::general_purpose::STANDARD.decode(data).map_err(|error| invalid(format!("the picture of the drawing could not be read: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_ops;

    #[test]
    fn a_drawing_put_in_a_png_is_read_back_and_the_png_stays_a_png() {
        let base = Frame::from_rgba(4, 2, [10, 10, 10, 255].repeat(4 * 2));
        let picture = Frame::from_rgba(4, 2, [200, 200, 200, 255].repeat(4 * 2));
        let png = image_ops::png_encode(&picture, false).unwrap();
        let shape = json!({ "id": "s1", "kind": "rect", "x": 0, "y": 0, "w": 3, "h": 1, "color": "#e7000b", "width": 1 });
        let document = document_make(&json!({ "id": "c1", "name": "shot", "time": "2026-12-13T05:00:00.000+09:00", "mode": "region", "width": 4, "height": 2 }), &[shape.clone()], &image_ops::png_encode(&base, true).unwrap(), &picture);
        let kept = png_with_edit(&png, &document).unwrap();
        // still a picture of the same pixels, its hash the one kept
        let read = image_ops::decode(&kept).unwrap();
        assert_eq!(picture_hash(&read), document["pictureHash"].as_str().unwrap());
        let back = edit_of_png(&kept).unwrap().unwrap();
        assert_eq!(back["annotationList"], json!([shape]));
        assert_eq!(image_ops::decode(&image_of(&back).unwrap()).unwrap().bgra, base.bgra);
        // put in twice: one chunk
        let twice = png_with_edit(&kept, &document).unwrap();
        assert_eq!(common_png_text::chunk_list(&twice).unwrap().iter().filter(|(kind, _)| kind == b"iTXt").count(), 1);
        // a PNG without one, and what is no PNG
        assert!(edit_of_png(&png).unwrap().is_none());
        assert!(edit_of_png(b"not a png").unwrap().is_none());
        // another picture: another hash
        assert_ne!(picture_hash(&base), picture_hash(&picture));
    }
}
