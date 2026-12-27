//! The pixel work of jsPDF and fast-png, done by the host.
//!
//! An image in a PDF is a PNG whose pixels jsPDF unpacks, splits into color and alpha, filters and
//! packs again, one byte at a time. In the sandbox that takes minutes for a page with a few
//! photographs. [`EDITS`] puts a question to the host in front of those functions; the host answers
//! with exactly what the function would return, or not at all, and then the vendored code runs as
//! it is written. Damaged and unusual images always go that way, so their errors stay jsPDF's.

use std::borrow::Cow;
use std::io::Read as _;
use std::sync::OnceLock;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use js_sandbox::HostValue;
use serde_json::json;

/// The vendored function each question comes first in: the line that opens it, and the question.
pub(crate) const EDITS: [(&str, &str); 10] = [
    (
        "  function decodePng(data, options) {\n",
        r#"    var fast = __host_bytes('png', data, [])
    if (fast) {
      var size = new DataView(fast.buffer, fast.byteOffset).getUint32(0)
      var png = JSON.parse(String.fromCharCode.apply(null, fast.subarray(4, 4 + size)))
      png.data = fast.slice(4 + size)
      if (png.depth === 16) png.data = new Uint16Array(png.data.buffer)
      return png
    }
"#,
    ),
    (
        "  function zlibSync(data, opts) {\n",
        r#"    var plain = !opts || (!opts.dictionary && opts.mem == null)
    var fast = plain ? __host_bytes('zlib', data, [opts && opts.level != null ? opts.level : 6]) : null
    if (fast) return fast
"#,
    ),
    (
        "  function Yt(t, r, n, i, a) {\n",
        r#"    var speeds = E.API.image_compression
    var fast = __host_bytes('filter', t, [
      r,
      Math.ceil((n * i) / 8),
      a === speeds.FAST ? 1 : a === speeds.MEDIUM ? 3 : a === speeds.SLOW ? 4 : 2
    ])
    if (fast !== null) return fast
"#,
    ),
    (
        "      }(u) : h === 2 || h === 4 ? function(t) {\n",
        r#"        if (t.depth === 8 || t.depth === 16) {
          var count = t.width * t.height * (t.channels - 1) * (t.depth / 8)
          var fast = __host_bytes('split', new Uint8Array(t.data.buffer), [
            t.width * t.height, t.channels, t.depth / 8
          ])
          if (fast)
            return {
              colorSpace: t.channels === 2 ? 'DeviceGray' : 'DeviceRGB',
              colorsPerPixel: t.channels - 1,
              sMaskBitsPerComponent: fast[0] ? t.depth : undefined,
              colorBytes: fast.slice(1, 1 + count),
              alphaBytes: fast.slice(1 + count),
              needSMask: !!fast[0]
            }
        }
"#,
    ),
    (
        "    }, S = e.__addimage__.binaryStringToUint8Array = function(t) {\n",
        r#"      var fast = typeof t === 'string' ? __host_bytes('bytes', t, []) : null
      if (fast) return fast
"#,
    ),
    (
        "    }, _ = e.__addimage__.arrayBufferToBinaryString = function(t) {\n",
        r#"      var fast = __host_bytes('binary', t instanceof ArrayBuffer ? new Uint8Array(t) : t, [])
      if (fast !== null) return fast
"#,
    ),
    (
        "N = e.__addimage__.sHashCode = function(t) {\n",
        r#"      var fast = typeof t === 'string' ? __host_bytes('hash', t, []) : null
      if (fast !== null) return fast
"#,
    ),
    (
        "      return r;\n    }, o = function(t) {\n",
        r#"      var fast = typeof t === 'string' ? __host_bytes('zlib', t, [6]) : null
      if (fast) return __host_bytes('binary', fast, [])
"#,
    ),
    (
        "          l = new Uint8Array(y);\n",
        r#"          var fast = __host_bytes('alpha', i, [y, o].concat(a.map(function (color) {
            return color.length > 3 ? color[3] : 0
          })))
          if (fast) (l = fast), (y = 0)
"#,
    ),
    (
        "ft = y.__private__.getArrayBuffer = function(t) {\n",
        r#"      var fast = __host_bytes('bytes', t, [])
      if (fast) return fast.buffer
"#,
    ),
];

/// The vendored bundle with the questions in it.
pub(crate) fn asking_bundle(bundle: &'static str) -> &'static str {
    static ASKING: OnceLock<String> = OnceLock::new();
    ASKING.get_or_init(|| {
        let mut text = Cow::Borrowed(bundle);
        for (line, question) in EDITS {
            text = Cow::Owned(text.replacen(line, &format!("{line}{question}"), 1));
        }
        text.into_owned()
    })
}

/// The answer to one `__host_bytes` question.
pub(crate) fn answer(name: &str, data: &[u8], numbers: &[f64]) -> Option<HostValue> {
    let whole = |at: usize| {
        let number = *numbers.get(at)?;
        (number.fract() == 0.0 && (0.0..=4_294_967_295.0).contains(&number))
            .then_some(number as usize)
    };
    match name {
        "bytes" => Some(HostValue::Bytes(data.to_vec())),
        "binary" => Some(HostValue::Binary(data.to_vec())),
        "base64" => Some(HostValue::Binary(BASE64.encode(data).into_bytes())),
        "hash" => Some(HostValue::Number(f64::from(hash(data)))),
        "zlib" => fflate::zlib_sync(data, u8::try_from(whole(0)?).ok()?).map(HostValue::Bytes),
        "filter" => {
            let level = match whole(2)? {
                1 => 1,
                3 => 6,
                4 => 9,
                _ => 4,
            };
            let rows = filter(data, whole(0)?, whole(1)?, whole(2)?)?;
            fflate::zlib_sync(&rows, level).map(HostValue::Binary)
        }
        "split" => split_alpha(data, whole(0)?, whole(1)?, whole(2)?).map(HostValue::Bytes),
        "alpha" => {
            let alphas: Vec<u8> = numbers.get(2..)?.iter().map(|alpha| *alpha as u8).collect();
            palette_alpha(data, whole(0)?, whole(1)?, &alphas).map(HostValue::Bytes)
        }
        "png" => decode_png(data).map(HostValue::Bytes),
        _ => None,
    }
}

/// `sHashCode` of a binary string.
fn hash(data: &[u8]) -> i32 {
    data.iter().fold(0, |hash, byte| {
        (hash << 5)
            .wrapping_sub(hash)
            .wrapping_add(i32::from(*byte))
    })
}

/// fast-png's and jsPDF's Paeth predictor: they choose alike on every input.
fn paeth(left: u8, above: u8, corner: u8) -> u8 {
    let (a, b, c) = (i32::from(left), i32::from(above), i32::from(corner));
    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - c - c).abs());
    if pa <= pb && pa <= pc {
        left
    } else if pb <= pc {
        above
    } else {
        corner
    }
}

/// The rows of `data` as jsPDF filters them (`Yt`): every row starts with its filter's number, 1
/// to 4. Rows that do not come out even stay with jsPDF.
fn filter(data: &[u8], row: usize, pixel: usize, kind: usize) -> Option<Vec<u8>> {
    if row == 0 || pixel == 0 || !data.len().is_multiple_of(row) {
        return None;
    }
    let zeros = vec![0; row];
    let mut out = Vec::with_capacity(data.len() + data.len() / row);
    let mut above = zeros.as_slice();
    for line in data.chunks_exact(row) {
        out.push(u8::try_from(kind).ok()?);
        let before = |of: &[u8], at: usize| if at < pixel { 0 } else { of[at - pixel] };
        for (at, byte) in line.iter().enumerate() {
            let guess = match kind {
                1 => before(line, at),
                2 => above[at],
                3 => ((u16::from(before(line, at)) + u16::from(above[at])) >> 1) as u8,
                4 => paeth(before(line, at), above[at], before(above, at)),
                _ => return None,
            };
            out.push(byte.wrapping_sub(guess));
        }
        above = line;
    }
    Some(out)
}

/// One byte that says whether any alpha is less than full, the colors, then the alphas.
fn split_alpha(data: &[u8], pixels: usize, channels: usize, sample: usize) -> Option<Vec<u8>> {
    let size = channels.checked_mul(sample)?;
    if channels < 2 || sample == 0 || pixels.checked_mul(size)? != data.len() {
        return None;
    }
    let colors = pixels * (size - sample);
    let mut out = vec![0; 1 + data.len()];
    let (color, alpha) = out[1..].split_at_mut(colors);
    let mut clear = false;
    for (at, pixel) in data.chunks_exact(size).enumerate() {
        let (rgb, a) = pixel.split_at(size - sample);
        color[at * rgb.len()..][..rgb.len()].copy_from_slice(rgb);
        alpha[at * sample..][..sample].copy_from_slice(a);
        clear |= a.iter().any(|byte| *byte != 255);
    }
    out[0] = u8::from(clear);
    Some(out)
}

/// The alpha of each pixel that is a number into a palette, read as jsPDF reads them (`ee`): as if
/// the pixels were one row.
fn palette_alpha(data: &[u8], pixels: usize, depth: usize, alphas: &[u8]) -> Option<Vec<u8>> {
    if !matches!(depth, 1 | 2 | 4 | 8) || pixels > data.len().checked_mul(8 / depth)? {
        return None;
    }
    (0..pixels)
        .map(|at| {
            let bit = at * depth;
            let shift = 8 - (bit % 8 + depth);
            let index = usize::from(data[bit / 8] >> shift) & ((1 << depth) - 1);
            alphas.get(index).copied()
        })
        .collect()
}

/// The most bytes of pixels the host unpacks.
const MOST: usize = 512 << 20;

/// A PNG as `decodePng` gives it: the length of its JSON, the JSON, then the pixels. Only a whole,
/// ordinary image gets an answer: every checksum right, nothing interlaced, no pixel missing.
fn decode_png(data: &[u8]) -> Option<Vec<u8>> {
    let mut rest = data.strip_prefix(&[137, 80, 78, 71, 13, 10, 26, 10])?;
    let mut header: Option<Header> = None;
    let mut palette: Option<Vec<Vec<u8>>> = None;
    let mut packed: Vec<u8> = Vec::new();
    loop {
        let length = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let end = length.checked_add(8)?;
        let checked = rest.get(4..end)?;
        let sum = u32::from_be_bytes(rest.get(end..end.checked_add(4)?)?.try_into().ok()?);
        if crc32fast::hash(checked) != sum {
            return None;
        }
        let (kind, body) = checked.split_at(4);
        rest = &rest[end + 4..];
        if header.is_none() != (kind == b"IHDR") {
            return None;
        }
        match kind {
            b"IHDR" => header = Some(Header::read(body)?),
            b"PLTE" => {
                if palette.is_some() || !body.len().is_multiple_of(3) {
                    return None;
                }
                palette = Some(
                    body.as_chunks::<3>()
                        .0
                        .iter()
                        .map(|rgb| rgb.to_vec())
                        .collect(),
                );
            }
            b"IDAT" => packed.extend_from_slice(body),
            b"IEND" if body.is_empty() => break,
            b"tRNS" => transparency(header.as_ref()?, palette.as_mut(), body)?,
            b"iCCP" => {
                let (method, profile) = after_keyword(body)?.split_first()?;
                if *method != 0 {
                    return None;
                }
                unpack(profile, 32 << 20)?;
            }
            b"tEXt" => {
                after_keyword(body)?;
            }
            b"pHYs" if body.len() != 9 => return None,
            b"IEND" => return None,
            _ => {}
        }
    }
    let header = header?;
    let pixels = header.pixels(&packed)?;
    let mut about = json!({
        "width": header.width,
        "height": header.height,
        "channels": header.channels,
        "depth": header.depth,
    });
    if let Some(palette) = palette {
        about["palette"] = json!(palette);
    }
    let about = about.to_string();
    let mut out = Vec::with_capacity(4 + about.len() + pixels.len());
    out.extend(u32::try_from(about.len()).ok()?.to_be_bytes());
    out.extend(about.as_bytes());
    out.extend(pixels);
    Some(out)
}

/// What follows a chunk's keyword of 1 to 79 characters and the zero that ends it.
fn after_keyword(body: &[u8]) -> Option<&[u8]> {
    let end = body.iter().position(|byte| *byte == 0)?;
    (1..=79).contains(&end).then(|| &body[end + 1..])
}

/// The `tRNS` rules of fast-png. The colors a grey or RGB image leaves out are not used by jsPDF.
fn transparency(header: &Header, palette: Option<&mut Vec<Vec<u8>>>, body: &[u8]) -> Option<()> {
    match header.color {
        0 | 2 => (body.len().is_multiple_of(2)
            && body.len() / 2 <= header.width.checked_mul(header.height)?)
        .then_some(()),
        3 => {
            let palette = palette?;
            if body.len() > palette.len() || palette.iter().any(|color| color.len() > 3) {
                return None;
            }
            for (at, color) in palette.iter_mut().enumerate() {
                color.push(body.get(at).copied().unwrap_or(255));
            }
            Some(())
        }
        _ => None,
    }
}

/// A whole zlib stream with nothing behind it, of at most `limit` bytes when unpacked.
fn unpack(packed: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut reader = flate2::bufread::ZlibDecoder::new(packed).take(limit as u64 + 1);
    reader.read_to_end(&mut out).ok()?;
    let decoder = reader.into_inner();
    (out.len() <= limit && decoder.total_in() == packed.len() as u64).then_some(out)
}

struct Header {
    width: usize,
    height: usize,
    depth: u8,
    color: u8,
    channels: usize,
}

impl Header {
    fn read(body: &[u8]) -> Option<Self> {
        let body: &[u8; 13] = body.try_into().ok()?;
        let number = |at: usize| {
            body[at..at + 4]
                .iter()
                .fold(0, |sum, byte| sum << 8 | usize::from(*byte))
        };
        let [depth, color, 0, 0, 0] = body[8..] else {
            return None;
        };
        let channels = match color {
            0 | 3 => 1,
            2 => 3,
            4 => 2,
            6 => 4,
            _ => return None,
        };
        let (width, height) = (number(0), number(4));
        (matches!(depth, 1 | 2 | 4 | 8 | 16) && width > 0 && height > 0).then_some(Self {
            width,
            height,
            depth,
            color,
            channels,
        })
    }

    /// The pixels without their filters, two-byte samples turned into the machine's order.
    fn pixels(&self, packed: &[u8]) -> Option<Vec<u8>> {
        let bits = usize::from(self.depth) * self.channels;
        let row = self.width.checked_mul(bits)?.div_ceil(8);
        let pixel = usize::from(self.depth).div_ceil(8) * self.channels;
        let size = row.checked_add(1)?.checked_mul(self.height)?;
        if size > MOST {
            return None;
        }
        let rows = unpack(packed, size)?;
        if rows.len() != size {
            return None;
        }
        let mut out = vec![0; row * self.height];
        for (at, line) in rows.chunks_exact(row + 1).enumerate() {
            let (kind, line) = line.split_first()?;
            let (done, now) = out.split_at_mut(at * row);
            let above = done.len().checked_sub(row).map(|from| &done[from..]);
            let now = &mut now[..row];
            now.copy_from_slice(line);
            unfilter(*kind, now, above, pixel)?;
        }
        if self.depth == 16 {
            for sample in out.as_chunks_mut::<2>().0 {
                *sample = u16::from_be_bytes(*sample).to_ne_bytes();
            }
        }
        Some(out)
    }
}

fn unfilter(kind: u8, now: &mut [u8], above: Option<&[u8]>, pixel: usize) -> Option<()> {
    let up = |at: usize| above.map_or(0, |above| above[at]);
    match kind {
        0 => {}
        1 => {
            for at in pixel..now.len() {
                now[at] = now[at].wrapping_add(now[at - pixel]);
            }
        }
        2 => {
            for (at, byte) in now.iter_mut().enumerate() {
                *byte = byte.wrapping_add(up(at));
            }
        }
        3 | 4 => {
            for at in 0..now.len() {
                let (left, corner) = if at < pixel {
                    (0, 0)
                } else {
                    (now[at - pixel], up(at - pixel))
                };
                let guess = if kind == 3 {
                    ((u16::from(left) + u16::from(up(at))) >> 1) as u8
                } else {
                    paeth(left, up(at), corner)
                };
                now[at] = now[at].wrapping_add(guess);
            }
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use js_sandbox::{Limits, Sandbox};

    use super::*;
    use crate::export::BUNDLE;
    use crate::harness::PRELUDE;

    const DRAW: &str = r#"
      globalThis.__host_entry = async function (text) {
        Math.random = (function () { var at = 0; return function () { at += 1; return at / 1000 } })()
        return JSON.stringify(JSON.parse(text).map(function (image) {
          try {
            var pdf = new globalThis.__pdf_libs.jsPDF({ compress: true })
            pdf.setCreationDate(new Date(0))
            pdf.setFileId('00000000000000000000000000000000')
            pdf.addImage(image.url, '', 0, 0, 10, 10, undefined, image.speed)
            return btoa(pdf.output())
          } catch (error) { return 'error: ' + error.message }
        }))
      }"#;

    /// What jsPDF writes for each image, and how often the host answered each question.
    fn draw(bundle: &str, input: &str) -> (Vec<String>, BTreeMap<String, usize>) {
        let answered = Rc::new(RefCell::new(BTreeMap::new()));
        let count = Rc::clone(&answered);
        let reply = Sandbox::new(Limits::default())
            .expect("a sandbox")
            .run_host_entry_async_with_bytes(
                &format!("{PRELUDE}{bundle}{DRAW}"),
                input,
                Box::new(|name, args| {
                    let args: Vec<f64> = serde_json::from_str(args).expect("numbers");
                    assert_eq!(name, "tan");
                    Ok(args[0].tan().to_string())
                }),
                Box::new(move |name, data, numbers| {
                    let reply = answer(name, data, numbers)?;
                    *count.borrow_mut().entry(name.to_owned()).or_insert(0) += 1;
                    Some(reply)
                }),
                None,
            )
            .expect("a reply");
        let answered = answered.borrow().clone();
        (serde_json::from_str(&reply).expect(&reply), answered)
    }

    /// Bytes without a pattern, but the same in every run.
    fn noise(length: usize, seed: u32) -> Vec<u8> {
        let mut state = seed;
        std::iter::repeat_with(|| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // Mostly small numbers, so there is something to compress.
            if state >> 30 == 0 {
                (state >> 20) as u8
            } else {
                (state >> 28) as u8
            }
        })
        .take(length)
        .collect()
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        out.extend(u32::try_from(body.len()).expect("short").to_be_bytes());
        let from = out.len();
        out.extend(kind);
        out.extend(body);
        let sum = crc32fast::hash(&out[from..]);
        out.extend(sum.to_be_bytes());
    }

    struct Png {
        width: u32,
        height: u32,
        depth: u8,
        color: u8,
        interlace: u8,
        extra: Vec<([u8; 4], Vec<u8>)>,
        /// Alphas all full, so the image needs no mask.
        solid: bool,
    }

    impl Png {
        fn new(depth: u8, color: u8) -> Self {
            Self {
                width: 37,
                height: 23,
                depth,
                color,
                interlace: 0,
                extra: Vec::new(),
                solid: false,
            }
        }

        fn write(&self) -> Vec<u8> {
            let channels = [1, 0, 3, 1, 2, 0, 4][usize::from(self.color)];
            let row = (self.width as usize * channels * usize::from(self.depth)).div_ceil(8);
            let mut rows = Vec::new();
            for at in 0..self.height {
                rows.push((at % 5) as u8 * u8::from(!self.solid));
                let mut line = noise(row, at + 7 * u32::from(self.color));
                if self.solid {
                    let sample = usize::from(self.depth / 8);
                    for pixel in line.chunks_exact_mut(sample * channels) {
                        pixel[sample * (channels - 1)..].fill(255);
                    }
                }
                rows.extend(line);
            }
            let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
            let mut header = Vec::new();
            header.extend(self.width.to_be_bytes());
            header.extend(self.height.to_be_bytes());
            header.extend([self.depth, self.color, 0, 0, self.interlace]);
            chunk(&mut out, b"IHDR", &header);
            for (kind, body) in &self.extra {
                chunk(&mut out, kind, body);
            }
            let packed = fflate::zlib_sync(&rows, 6).expect("a level");
            let (first, second) = packed.split_at(packed.len() / 3);
            chunk(&mut out, b"IDAT", first);
            chunk(&mut out, b"IDAT", second);
            chunk(&mut out, b"IEND", &[]);
            out
        }
    }

    #[test]
    fn every_question_has_one_place() {
        for (line, _) in EDITS {
            assert_eq!(BUNDLE.matches(line).count(), 1, "{line}");
        }
    }

    #[test]
    fn the_host_writes_what_jspdf_writes() {
        let palette = |colors: usize| (*b"PLTE", noise(colors * 3, 5));
        let mut images: Vec<(String, Vec<u8>, &str)> = Vec::new();
        for (color, depths) in [
            (0, &[1, 2, 4, 8, 16][..]),
            (2, &[8, 16]),
            (3, &[1, 2, 4, 8]),
            (4, &[8, 16]),
            (6, &[8, 16]),
        ] {
            for depth in depths {
                let mut png = Png::new(*depth, color);
                if color == 3 {
                    png.extra.push(palette(1 << depth));
                }
                images.push((format!("color {color}, {depth} bits"), png.write(), "SLOW"));
            }
        }
        for speed in ["FAST", "MEDIUM", "NONE"] {
            images.push((speed.to_owned(), Png::new(8, 6).write(), speed));
        }
        for color in [4, 6] {
            for depth in [8, 16] {
                let png = Png {
                    solid: true,
                    ..Png::new(depth, color)
                };
                images.push((format!("solid {color}, {depth} bits"), png.write(), "SLOW"));
            }
        }
        for alphas in [
            vec![0],
            vec![255, 0],
            vec![3, 200, 0],
            noise(256, 9),
            vec![0; 300],
        ] {
            let mut png = Png::new(8, 3);
            let name = format!("{} clear colors", alphas.len());
            png.extra = vec![palette(256), (*b"tRNS", alphas)];
            images.push((name, png.write(), "SLOW"));
        }
        let mut profile = b"sRGB\0\0".to_vec();
        profile.extend(fflate::zlib_sync(&noise(500, 1), 9).expect("a level"));
        for (name, extra) in [
            ("a profile", vec![(*b"iCCP", profile)]),
            (
                "a broken profile",
                vec![(*b"iCCP", b"sRGB\0\0nothing".to_vec())],
            ),
            (
                "a text",
                vec![(*b"tEXt", b"Title\0Words".to_vec()), (*b"pHYs", vec![0; 9])],
            ),
            ("a wrong size", vec![(*b"pHYs", vec![0; 8])]),
            ("a clear color", vec![(*b"tRNS", vec![0; 6])]),
            ("an odd clear color", vec![(*b"tRNS", vec![0; 5])]),
            ("an unknown chunk", vec![(*b"eXIf", noise(40, 3))]),
        ] {
            let png = Png {
                extra,
                ..Png::new(8, 2)
            };
            images.push((name.to_owned(), png.write(), "SLOW"));
        }
        // Of one pixel, so its only pass is also its only row.
        let interlaced = Png {
            interlace: 1,
            width: 1,
            height: 1,
            ..Png::new(8, 6)
        };
        images.push(("interlaced".to_owned(), interlaced.write(), "SLOW"));
        let mut damaged = Png::new(8, 6).write();
        damaged[60] ^= 1;
        images.push(("damaged".to_owned(), damaged, "SLOW"));
        let mut short = Png::new(8, 6).write();
        short.truncate(200);
        images.push(("cut off".to_owned(), short, "SLOW"));

        let input = json!(
            images
                .iter()
                .map(|(_, png, speed)| json!({
                    "url": format!("data:image/png;base64,{}", BASE64.encode(png)),
                    "speed": speed,
                }))
                .collect::<Vec<_>>()
        )
        .to_string();
        let (vendored, none) = draw(BUNDLE, &input);
        let (asked, answered) = draw(asking_bundle(BUNDLE), &input);
        assert!(none.is_empty(), "{none:?}");
        for ((name, ..), (ours, theirs)) in images.iter().zip(asked.iter().zip(&vendored)) {
            let failed = [
                "a broken profile",
                "a wrong size",
                "an odd clear color",
                "damaged",
                "cut off",
                "300 clear colors",
            ]
            .contains(&name.as_str());
            assert_eq!(
                theirs.starts_with("error: "),
                failed,
                "{name}: {theirs:.80}"
            );
            assert!(
                ours == theirs,
                "{name}: the host writes something else ({ours:.80})"
            );
        }
        for question in [
            "png", "zlib", "filter", "split", "bytes", "binary", "hash", "alpha",
        ] {
            assert!(
                answered.contains_key(question),
                "{question} was never answered: {answered:?}"
            );
        }
        assert_eq!(answered["png"], images.len() - 7, "{answered:?}");
    }

    #[test]
    fn a_long_stream_is_packed_as_fflate_packs_it() {
        let data = noise(400_000, 11);
        for level in 1..=9 {
            let packed = fflate::zlib_sync(&data, level).expect("a level");
            assert_eq!(
                unpack(&packed, data.len()).as_deref(),
                Some(data.as_slice()),
                "{level}"
            );
        }
        assert!(fflate::zlib_sync(&data, 0).is_none());
    }
}
