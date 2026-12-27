//! The previews of Home's recent `.fig` files (`src/app/recent-files/thumbnails.ts`,
//! `packages/fig/src/thumbnail.ts`): Figma's `thumbnail.png` read out of the archive through a few
//! bounded reads, on a worker thread. A preview is kept until the file is saved or opened again.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex};

use slint::{ComponentHandle as _, Rgba8Pixel, SharedPixelBuffer};

use super::Shell;
use crate::UI5;

const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const EOCD_MIN_SIZE: usize = 22;
const MAX_ZIP_COMMENT: u64 = 65_535;
const MAX_CENTRAL: u64 = 4 * 1024 * 1024;
const MAX_COMPRESSED: u64 = 8 * 1024 * 1024;
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
const THUMBNAIL_NAME: &[u8] = b"thumbnail.png";

/// A file and when it was last used: a changed file is read again.
pub(super) type Key = (String, String);
pub(super) type Pixels = SharedPixelBuffer<Rgba8Pixel>;

#[derive(Default)]
pub struct Thumbnails {
    images: HashMap<Key, slint::Image>,
    asked: HashSet<Key>,
    /// What the worker read, until the next refresh of Home takes it.
    read: Arc<Mutex<Vec<(Key, Pixels)>>>,
}

impl Thumbnails {
    /// Keeps the preview of `key` in place of those of the same file as it was before: every save
    /// gives a file a new time, and only its latest picture is ever shown.
    fn keep(&mut self, key: Key, image: slint::Image) {
        self.images.retain(|(path, _), _| *path != key.0);
        self.asked.retain(|asked| asked.0 != key.0 || *asked == key);
        self.images.insert(key, image);
    }
}

impl Shell {
    /// The preview of the recent file at `path`, once it is read.
    pub(super) fn recent_thumbnail(&self, path: &str, updated_at: &str) -> Option<slint::Image> {
        self.thumbnails
            .borrow()
            .images
            .get(&(path.to_owned(), updated_at.to_owned()))
            .cloned()
    }

    /// Takes the previews read since, and reads those of `files` not asked for yet.
    pub(super) fn load_recent_thumbnails(&self, files: &[Key]) {
        let mut state = self.thumbnails.borrow_mut();
        let read = state
            .read
            .lock()
            .map(|mut read| std::mem::take(&mut *read))
            .unwrap_or_default();
        for (key, pixels) in read {
            state.keep(key, slint::Image::from_rgba8(pixels));
        }
        let missing: Vec<Key> = files
            .iter()
            .filter(|(path, _)| app_documents::files::is_fig_archive_name(path))
            .filter(|key| state.asked.insert((*key).clone()))
            .cloned()
            .collect();
        if missing.is_empty() {
            return;
        }
        let read = Arc::clone(&state.read);
        let window = self.window.clone();
        // Without a thread the cards keep their icons.
        let _ = crate::end::spawn_drawing(move || {
            for key in missing {
                if crate::end::ending() {
                    return;
                }
                let Some(pixels) = std::fs::File::open(&key.0)
                    .ok()
                    .and_then(|mut file| extract_fig_thumbnail(&mut file))
                    .and_then(|png| decode(&png))
                else {
                    continue;
                };
                if let Ok(mut read) = read.lock() {
                    read.push((key, pixels));
                }
                let window = window.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(window) = window.upgrade() {
                        window.global::<UI5>().invoke_thumbnails_read();
                    }
                });
            }
        });
    }
}

/// The preview a document's bytes carry.
pub(super) fn bytes_thumbnail(bytes: &[u8]) -> Option<slint::Image> {
    let png = extract_fig_thumbnail(&mut std::io::Cursor::new(bytes))?;
    decode(&png).map(slint::Image::from_rgba8)
}

pub(in crate::shell) fn decode(png: &[u8]) -> Option<Pixels> {
    if !is_usable_png(png) {
        return None;
    }
    let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(png))?;
    let (width, height) = (image.width(), image.height());
    let info = skia_safe::ImageInfo::new(
        (width, height),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    let mut pixels = Pixels::new(u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    let row_bytes = usize::try_from(width).ok()? * 4;
    image
        .read_pixels(
            &info,
            pixels.make_mut_bytes(),
            row_bytes,
            (0, 0),
            skia_safe::image::CachingHint::Disallow,
        )
        .then_some(pixels)
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u64> {
    let bytes = bytes.get(at..at + 2)?;
    Some(u64::from(u16::from_le_bytes(bytes.try_into().ok()?)))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn read_range(reader: &mut (impl Read + Seek), start: u64, length: u64) -> Option<Vec<u8>> {
    reader.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = vec![0; usize::try_from(length).ok()?];
    reader.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// `hasUsablePNGDimensions(bytes)`: a PNG larger than one pixel. One whose header claims more
/// pixels than `MAX_OUTPUT` holds decoded (2048 x 2048, some five times what a card on Home shows
/// at scale 2) is refused here, before anything is allocated for them.
fn is_usable_png(bytes: &[u8]) -> bool {
    let side = |at: usize| {
        bytes
            .get(at..at + 4)
            .and_then(|side| side.try_into().ok())
            .map_or(0, u32::from_be_bytes)
    };
    let (width, height) = (side(16), side(20));
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && width > 1
        && height > 1
        && u64::from(width) * u64::from(height) <= MAX_OUTPUT / 4
}

/// `extractFigThumbnailFromReader(reader)`: the archive's `thumbnail.png`, without reading the
/// rest of the document.
pub(super) fn extract_fig_thumbnail(reader: &mut (impl Read + Seek)) -> Option<Vec<u8>> {
    let size = reader.seek(SeekFrom::End(0)).ok()?;
    let tail_size = size.min(EOCD_MIN_SIZE as u64 + MAX_ZIP_COMMENT);
    let tail = read_range(reader, size - tail_size, tail_size)?;
    let eocd = (0..=tail.len().checked_sub(EOCD_MIN_SIZE)?)
        .rev()
        .find(|at| u32_at(&tail, *at) == Some(EOCD_SIGNATURE))?;
    let central_size = u64::from(u32_at(&tail, eocd + 12)?);
    let central_offset = u64::from(u32_at(&tail, eocd + 16)?);
    if central_size > MAX_CENTRAL || central_offset + central_size > size {
        return None;
    }
    let central = read_range(reader, central_offset, central_size)?;
    let mut at = 0;
    while u32_at(&central, at) == Some(CENTRAL_SIGNATURE) {
        let name_length = u16_at(&central, at + 28)? as usize;
        let name = central.get(at + 46..at + 46 + name_length)?;
        if name != THUMBNAIL_NAME {
            let extra = u16_at(&central, at + 30)? + u16_at(&central, at + 32)?;
            at += 46 + name_length + extra as usize;
            continue;
        }
        let method = u16_at(&central, at + 10)?;
        let compressed_size = u64::from(u32_at(&central, at + 20)?);
        let output_size = u64::from(u32_at(&central, at + 24)?);
        if compressed_size > MAX_COMPRESSED || output_size > MAX_OUTPUT {
            return None;
        }
        let local = u64::from(u32_at(&central, at + 42)?);
        let header = read_range(reader, local, 30)?;
        if u32_at(&header, 0) != Some(LOCAL_SIGNATURE) {
            return None;
        }
        let start = local + 30 + u16_at(&header, 26)? + u16_at(&header, 28)?;
        if start + compressed_size > size {
            return None;
        }
        let stored = read_range(reader, start, compressed_size)?;
        let png = match method {
            0 => stored,
            8 => {
                let mut output = Vec::new();
                flate2::read::DeflateDecoder::new(stored.as_slice())
                    .take(MAX_OUTPUT + 1)
                    .read_to_end(&mut output)
                    .ok()?;
                output
            }
            _ => return None,
        };
        return (png.len() as u64 == output_size && is_usable_png(&png)).then_some(png);
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write as _};

    use super::*;

    /// A ZIP of one entry, as `extract_fig_thumbnail` reads it.
    fn archive(name: &str, method: u16, stored: &[u8], output_size: usize) -> Cursor<Vec<u8>> {
        let sizes = [stored.len() as u32, output_size as u32].map(u32::to_le_bytes);
        let name_length = (name.len() as u16).to_le_bytes();
        let mut zip = Vec::new();
        zip.extend(LOCAL_SIGNATURE.to_le_bytes());
        zip.extend([20, 0, 0, 0]);
        zip.extend(method.to_le_bytes());
        zip.extend([0; 8]);
        zip.extend(sizes.concat());
        zip.extend(name_length);
        zip.extend([0; 2]);
        zip.extend(name.as_bytes());
        zip.extend(stored);
        let central = zip.len() as u32;
        zip.extend(CENTRAL_SIGNATURE.to_le_bytes());
        zip.extend([20, 0, 20, 0, 0, 0]);
        zip.extend(method.to_le_bytes());
        zip.extend([0; 8]);
        zip.extend(sizes.concat());
        zip.extend(name_length);
        zip.extend([0; 16]);
        zip.extend(name.as_bytes());
        let central_size = zip.len() as u32 - central;
        zip.extend(EOCD_SIGNATURE.to_le_bytes());
        zip.extend([0, 0, 0, 0, 1, 0, 1, 0]);
        zip.extend(central_size.to_le_bytes());
        zip.extend(central.to_le_bytes());
        zip.extend([0; 2]);
        Cursor::new(zip)
    }

    fn png(width: i32, height: i32) -> Vec<u8> {
        let mut surface = skia_safe::surfaces::raster_n32_premul((width, height)).expect("surface");
        surface.canvas().clear(skia_safe::Color::RED);
        surface
            .image_snapshot()
            .encode(None, skia_safe::EncodedImageFormat::PNG, None)
            .expect("png")
            .to_vec()
    }

    #[test]
    fn a_saved_file_keeps_one_preview() {
        let mut kept = Thumbnails::default();
        let key = |at: &str| ("a.fig".to_owned(), at.to_owned());
        for at in ["1", "2", "3"] {
            kept.asked.insert(key(at));
            kept.keep(key(at), slint::Image::default());
        }
        assert_eq!(kept.images.keys().collect::<Vec<_>>(), [&key("3")]);
        assert_eq!(kept.asked.len(), 1);
    }

    #[test]
    fn reads_a_stored_and_a_deflated_thumbnail() {
        let png = png(40, 30);
        let stored = extract_fig_thumbnail(&mut archive("thumbnail.png", 0, &png, png.len()));
        assert_eq!(stored.as_ref(), Some(&png));
        let mut deflate =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        deflate.write_all(&png).expect("deflate");
        let deflated = deflate.finish().expect("deflate");
        let read = extract_fig_thumbnail(&mut archive("thumbnail.png", 8, &deflated, png.len()));
        assert_eq!(read.as_ref(), Some(&png));
        let pixels = decode(&png).expect("pixels");
        assert_eq!((pixels.width(), pixels.height()), (40, 30));
        assert_eq!(&pixels.as_bytes()[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn refuses_what_is_not_a_usable_thumbnail() {
        let png = png(40, 30);
        let read = |mut zip: Cursor<Vec<u8>>| extract_fig_thumbnail(&mut zip);
        assert_eq!(read(Cursor::new(Vec::new())), None);
        assert_eq!(read(Cursor::new(vec![7; 4000])), None);
        assert_eq!(read(archive("canvas.fig", 0, &png, png.len())), None);
        assert_eq!(read(archive("thumbnail.png", 0, &png, png.len() + 1)), None);
        assert_eq!(read(archive("thumbnail.png", 8, &png, png.len())), None);
        assert_eq!(read(archive("thumbnail.png", 0, b"text", 4)), None);
        let dot = self::png(1, 1);
        assert_eq!(read(archive("thumbnail.png", 0, &dot, dot.len())), None);
    }

    #[test]
    fn refuses_a_header_that_claims_too_many_pixels() {
        let claiming = |width: u32, height: u32| {
            let mut png = png(40, 30);
            png[16..20].copy_from_slice(&width.to_be_bytes());
            png[20..24].copy_from_slice(&height.to_be_bytes());
            png
        };
        for (width, height) in [(60_000, 60_000), (u32::MAX, u32::MAX), (2, 60_000_000)] {
            let png = claiming(width, height);
            let mut zip = archive("thumbnail.png", 0, &png, png.len());
            assert_eq!(extract_fig_thumbnail(&mut zip), None);
            assert!(decode(&png).is_none());
        }
        assert!(is_usable_png(&claiming(2048, 2048)));
        assert!(!is_usable_png(&claiming(2048, 2049)));
    }
}
