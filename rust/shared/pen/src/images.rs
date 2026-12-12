//! The images the `.pen` adapter reads and writes: the store of the files one read draws
//! (`createImageStore`), whose bytes go to `Graph::images`, and the js-base64 conversions. Hashes
//! and headers come from `sg_images`.

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::types::JsString;
pub use sg_images::{compute_image_hash, image_header, image_mime_type};

/// `{hash, size}` of a stored image (`PenImage`); `size` is None when the header declares no
/// pixels or cannot be read.
#[derive(Clone, Debug, PartialEq)]
pub struct PenImage {
    /// The image's hash as the document gave it: a plain `image` may name none.
    pub hash: JsValue,
    pub size: Option<(f64, f64)>,
}

/// The images one read draws (`createImageStore(graph, files)`): the files the host loaded, by
/// URL, and what each URL gave. Stored bytes go to `graph.images`.
#[derive(Default)]
pub struct ImageStore {
    files: Vec<(String, Vec<u8>)>,
    by_url: Vec<(String, Option<PenImage>)>,
}

impl ImageStore {
    pub fn new(files: Vec<(String, Vec<u8>)>) -> Self {
        ImageStore {
            files,
            by_url: Vec::new(),
        }
    }

    /// `images.get(url)`, storing the bytes in `graph_images` under their hash the first time.
    pub fn get(
        &mut self,
        graph_images: &mut IndexMap<JsString, Vec<u8>>,
        url: &str,
    ) -> Option<PenImage> {
        if let Some((_, image)) = self.by_url.iter().find(|(u, _)| u == url) {
            return image.clone();
        }
        let image = self.files.iter().find(|(u, _)| u == url).map(|(_, bytes)| {
            let hash = compute_image_hash(bytes);
            let size = image_header(bytes)
                .map(|(_, w, h)| (w, h))
                .filter(|(w, h)| *w > 0.0 && *h > 0.0);
            graph_images.insert(JsString::from(hash.as_str()), bytes.clone());
            PenImage {
                hash: JsValue::String(hash.encode_utf16().collect()),
                size,
            }
        });
        self.by_url.push((url.to_owned(), image.clone()));
        image
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `fromUint8Array(bytes)` of `js-base64`: padded standard Base64.
pub fn encode_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(BASE64[(n >> shift & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `toUint8Array(text)` of `js-base64` under Node: `-` and `_` read as `+` and `/`, every other
/// character outside the alphabet dropped, and a trailing lone base64 character throws `SyntaxError`.
pub fn decode_base64(text: &[u16]) -> Result<Vec<u8>, String> {
    let values: Vec<u32> = text
        .iter()
        .filter_map(|&unit| {
            let c = u8::try_from(unit).ok()?;
            let c = match c {
                b'-' => b'+',
                b'_' => b'/',
                other => other,
            };
            BASE64
                .iter()
                .position(|&a| a == c)
                .and_then(|p| u32::try_from(p).ok())
        })
        .collect();
    if values.len() % 4 == 1 {
        return Err(
            "SyntaxError: The base64 input terminates with a single character, excluding padding (=)."
                .to_owned(),
        );
    }
    let mut out = Vec::with_capacity(values.len() * 3 / 4);
    for group in values.chunks(4) {
        let n = group
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, v)| acc | v << (18 - 6 * i));
        let bytes = n.to_be_bytes();
        let count = match group.len() {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => 0,
        };
        out.extend_from_slice(&bytes[1..=count]);
    }
    Ok(out)
}
