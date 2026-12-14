//! Plays every calibration SkPicture (`capture.ts`) with Skia m158 and writes the pixels as
//! `<name>.<suffix>.rgba`: premultiplied RGBA in sRGB. The drawing is `src/shim.cpp`, which reads
//! the picture with an image-decoding proc; skia-safe links the Skia build it draws with.
//!
//!     calib-player-m158 <capture-dir> <suffix>

use std::{env, fs, path::Path, process::ExitCode};

// Links the Skia libraries the shim calls.
use skia_safe as _;

unsafe extern "C" {
    fn calib_play(
        data: *const u8,
        size: usize,
        width: i32,
        height: i32,
        pixels: *mut u8,
        row_bytes: usize,
    ) -> bool;
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let (Some(dir), Some(suffix)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: calib-player-m158 <capture-dir> <suffix>");
        return ExitCode::from(2);
    };
    let dir = Path::new(dir);
    let manifest = match fs::read_to_string(dir.join("manifest.tsv")) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("manifest.tsv: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    for line in manifest.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, _class, width, height] = fields[..] else {
            eprintln!("bad manifest line: {line}");
            return ExitCode::FAILURE;
        };
        let (Ok(width), Ok(height)) = (width.parse::<usize>(), height.parse::<usize>()) else {
            eprintln!("{name}: bad size");
            return ExitCode::FAILURE;
        };
        let result = fs::read(dir.join(format!("{name}.skp")))
            .map_err(|err| err.to_string())
            .and_then(|bytes| play(&bytes, width, height));
        match result.and_then(|pixels| {
            fs::write(dir.join(format!("{name}.{suffix}.rgba")), pixels).map_err(|e| e.to_string())
        }) {
            Ok(()) => eprintln!("{name} {width}x{height}"),
            Err(err) => {
                eprintln!("{name}: {err}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn play(bytes: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let row = width * 4;
    let mut pixels = vec![0u8; row * height];
    let (w, h) = (
        i32::try_from(width).map_err(|e| e.to_string())?,
        i32::try_from(height).map_err(|e| e.to_string())?,
    );
    // SAFETY: `pixels` holds `row * height` bytes, the size the shim draws into; it reads `bytes`
    // only during the call.
    let ok = unsafe { calib_play(bytes.as_ptr(), bytes.len(), w, h, pixels.as_mut_ptr(), row) };
    if ok {
        Ok(pixels)
    } else {
        Err("Skia could not read or draw the picture".into())
    }
}
