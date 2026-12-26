//! `src/app/editor/place/files.ts`: the files Place image opens, and the media type a file read
//! from disk gets.

use sg_images::image_header;

/// What Place image offers to open: the raster images a layer can show, and SVG, which becomes
/// editable layers, as a dropped file does.
pub const PLACE_IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "webp", "gif", "avif", "svg"];

/// `IMPORTABLE_RASTER_TYPES` (`@pairdraw/scene-graph/images`), in order.
pub const IMPORTABLE_RASTER_TYPES: [&str; 5] = [
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/avif",
];

/// The browser file picker's `accept` list, by media type and by extension, since some systems
/// report an SVG file without a media type.
pub fn place_image_accept() -> String {
    let mut parts: Vec<String> = IMPORTABLE_RASTER_TYPES
        .iter()
        .map(|kind| (*kind).to_owned())
        .collect();
    parts.push("image/svg+xml".to_owned());
    parts.extend(PLACE_IMAGE_EXTENSIONS.iter().map(|ext| format!(".{ext}")));
    parts.join(",")
}

/// Media types read from the name alone, for formats whose header `imageHeader` does not name.
fn type_by_extension(extension: &str) -> Option<&'static str> {
    match extension {
        ".avif" => Some("image/avif"),
        ".svg" => Some("image/svg+xml"),
        _ => None,
    }
}

/// `pathe.basename(path)`: trailing slashes dropped, then the last segment.
fn basename(path: &str) -> &str {
    let separators: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    let trimmed = path.trim_end_matches(separators);
    trimmed.rsplit(separators).next().unwrap_or(trimmed)
}

/// `pathe.extname(name)`: from the last dot, none for a leading dot or no dot.
fn extname(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) if index > 0 => &name[index..],
        _ => "",
    }
}

/// A placed file: its name, its media type and its bytes (`File`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedFile {
    pub name: String,
    pub type_: String,
    pub bytes: Vec<u8>,
}

/// A file read from disk by path, as the desktop app's file dialog returns it, with the media
/// type placing needs: read from the bytes' header, or from the extension for AVIF and SVG.
pub fn place_image_file(path: &str, bytes: Vec<u8>) -> PlacedFile {
    let base = basename(path);
    let name = if base.is_empty() { "image" } else { base };
    let type_ = image_header(&bytes)
        .map(|(kind, _, _)| kind.to_owned())
        .or_else(|| type_by_extension(&extname(name).to_lowercase()).map(str::to_owned))
        .unwrap_or_default();
    PlacedFile {
        name: name.to_owned(),
        type_,
        bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_lists_types_then_extensions() {
        assert_eq!(
            place_image_accept(),
            "image/png,image/jpeg,image/webp,image/gif,image/avif,image/svg+xml,.png,.jpg,.jpeg,.webp,.gif,.avif,.svg"
        );
    }

    #[test]
    fn reads_a_placed_file() {
        let png = [
            0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0,
            0, 0, 2, 0, 0, 0, 3,
        ];
        let file = place_image_file("/tmp/thing.png", png.to_vec());
        assert_eq!(file.name, "thing.png");
        assert_eq!(file.type_, "image/png");
        assert_eq!(file.bytes, png);
        let svg = place_image_file("a/b/vector.SVG", b"<svg/>".to_vec());
        assert_eq!(svg.name, "vector.SVG");
        assert_eq!(svg.type_, "image/svg+xml");
        let avif = place_image_file("x.avif", Vec::new());
        assert_eq!(avif.type_, "image/avif");
        assert_eq!(place_image_file("", Vec::new()).name, "image");
    }
}
