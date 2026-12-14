//! Plays every calibration SkPicture (`capture.ts`) with this crate's Skia and writes the pixels
//! as `<name>.<suffix>.rgba`: premultiplied RGBA in sRGB, the surface CanvasKit's replay uses.
//!
//!     calib-player-m150 <capture-dir> <suffix>

use std::{env, fs, path::Path, process::ExitCode};

use skia_safe::{AlphaType, Color, ColorSpace, ColorType, ImageInfo, Picture, surfaces};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let (Some(dir), Some(suffix)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: calib-player <capture-dir> <suffix>");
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
        let (Ok(width), Ok(height)) = (width.parse::<i32>(), height.parse::<i32>()) else {
            eprintln!("{name}: bad size");
            return ExitCode::FAILURE;
        };
        match play(dir, name, width, height) {
            Ok(pixels) => {
                if let Err(err) = fs::write(dir.join(format!("{name}.{suffix}.rgba")), pixels) {
                    eprintln!("{name}: {err}");
                    failed = true;
                } else {
                    eprintln!("{name} {width}x{height}");
                }
            }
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

fn play(dir: &Path, name: &str, width: i32, height: i32) -> Result<Vec<u8>, String> {
    let bytes = fs::read(dir.join(format!("{name}.skp"))).map_err(|err| err.to_string())?;
    let picture = Picture::from_bytes(&bytes).ok_or("Skia could not read the picture")?;
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let mut surface = surfaces::raster(&info, None, None).ok_or("no raster surface")?;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    canvas.draw_picture(&picture, None, None);
    let row = usize::try_from(width).map_err(|err| err.to_string())? * 4;
    let rows = usize::try_from(height).map_err(|err| err.to_string())?;
    let mut pixels = vec![0u8; row * rows];
    if !surface.read_pixels(&info, &mut pixels, row, (0, 0)) {
        return Err("read_pixels failed".into());
    }
    Ok(pixels)
}
