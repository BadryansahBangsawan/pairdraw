//! Raster export parity harness for `core-raster-export` (lane RX, ADR-040).
//!
//! Reads `<dir>/manifest.tsv` (from `rust/parity/render/capture.sh` or `rust/parity/render/rx/`),
//! feeds `<name>.direct.rgba` through `core_raster_export`, and compares the decoded PNG against
//! `<name>.export.png`.
//!
//! Usage:
//!   cargo run --release --example check -- [capture-dir ...]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use core_raster_export::{
    DocumentColorSpace, RasterExportOptions, RasterFormat, ThumbnailExportOptions, decode_png,
    finish_raster_export, finish_thumbnail_export,
};

const ADR040_MAX_CHANNEL_DIFF: u8 = 2;

struct Entry {
    name: String,
    class: String,
    render_w: u32,
    render_h: u32,
    output_w: u32,
    output_h: u32,
    trim_transparent: bool,
    color_space: DocumentColorSpace,
    is_thumbnail: bool,
}

fn parse_entry(dir: &Path, line: &str) -> Result<Entry, String> {
    let fields: Vec<&str> = line.split('\t').collect();
    if fields.len() != 4 && fields.len() != 8 {
        return Err(format!("bad manifest line (expected 4 or 8 cols): {line}"));
    }
    let name = fields[0].to_string();
    let class = fields[1].to_string();
    let render_w: u32 = fields[2]
        .parse()
        .map_err(|e| format!("{name}: bad render_w: {e}"))?;
    let render_h: u32 = fields[3]
        .parse()
        .map_err(|e| format!("{name}: bad render_h: {e}"))?;

    if fields.len() == 8 {
        let output_w: u32 = fields[4]
            .parse()
            .map_err(|e| format!("{name}: bad output_w: {e}"))?;
        let output_h: u32 = fields[5]
            .parse()
            .map_err(|e| format!("{name}: bad output_h: {e}"))?;
        let trim_transparent = match fields[6] {
            "true" | "1" => true,
            "false" | "0" => false,
            other => return Err(format!("{name}: bad trim flag: {other}")),
        };
        let color_space = DocumentColorSpace::from_profile(Some(fields[7]));
        let is_thumbnail = class == "thumbnail";
        return Ok(Entry {
            name,
            class,
            render_w,
            render_h,
            output_w,
            output_h,
            trim_transparent,
            color_space,
            is_thumbnail,
        });
    }

    // 4-column manifest from `capture.ts`: infer supersampling from `.scene.json` when present.
    let mut supersampled = true;
    let scene_path = dir.join(format!("{name}.scene.json"));
    if let Ok(scene_text) = fs::read_to_string(&scene_path)
        && scene_text.contains("\"supersampledOutput\": null")
    {
        supersampled = false;
    }
    let (output_w, output_h) = if supersampled {
        (render_w / 2, render_h / 2)
    } else {
        (render_w, render_h)
    };
    // `capture.ts:95` reads `<name>.direct.rgba` in sRGB (`ck.ColorSpace.SRGB`).
    Ok(Entry {
        name,
        class,
        render_w,
        render_h,
        output_w,
        output_h,
        trim_transparent: false,
        color_space: DocumentColorSpace::Srgb,
        is_thumbnail: false,
    })
}

fn check_dir(dir: &Path) -> Result<(usize, usize, usize, u8), String> {
    let manifest_path = dir.join("manifest.tsv");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;

    let mut total = 0usize;
    let mut exact_pixels = 0usize;
    let mut identical_png = 0usize;
    let mut failed = 0usize;
    let mut worst_diff = 0u8;

    for line in manifest.lines().filter(|l| !l.trim().is_empty()) {
        let entry = parse_entry(dir, line)?;
        total += 1;

        let direct_path = dir.join(format!("{}.direct.rgba", entry.name));
        let export_path = dir.join(format!("{}.export.png", entry.name));
        let direct =
            fs::read(&direct_path).map_err(|e| format!("{}: {e}", direct_path.display()))?;
        let ts_png =
            fs::read(&export_path).map_err(|e| format!("{}: {e}", export_path.display()))?;

        let rust_png = if entry.is_thumbnail {
            finish_thumbnail_export(
                &direct,
                entry.render_w,
                entry.render_h,
                entry.output_w,
                entry.output_h,
                entry.color_space,
                ThumbnailExportOptions::default(),
            )
        } else {
            finish_raster_export(
                &direct,
                entry.render_w,
                entry.render_h,
                entry.output_w,
                entry.output_h,
                entry.color_space,
                RasterExportOptions {
                    format: RasterFormat::Png,
                    quality: 100,
                    trim_transparent: entry.trim_transparent,
                },
            )
        }
        .map_err(|e| format!("{}: rust export failed: {e}", entry.name))?;

        let png_identical = rust_png == ts_png;
        if png_identical {
            identical_png += 1;
        }

        let ts_decoded =
            decode_png(&ts_png).map_err(|e| format!("{}: decode TS PNG: {e}", entry.name))?;
        let rust_decoded =
            decode_png(&rust_png).map_err(|e| format!("{}: decode Rust PNG: {e}", entry.name))?;

        if (ts_decoded.width, ts_decoded.height) != (rust_decoded.width, rust_decoded.height) {
            println!(
                "{}\t{}\t{}x{} vs {}x{}\tmax_diff=SIZE_MISMATCH\tpng_identical={}\tFAIL",
                entry.name,
                entry.class,
                rust_decoded.width,
                rust_decoded.height,
                ts_decoded.width,
                ts_decoded.height,
                png_identical
            );
            failed += 1;
            continue;
        }

        let mut max_diff = 0u8;
        let mut diff_pixels = 0usize;
        let mut over_adr040 = 0usize;
        for (a, b) in rust_decoded
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(ts_decoded.data.as_chunks::<4>().0.iter())
        {
            let d = a[0]
                .abs_diff(b[0])
                .max(a[1].abs_diff(b[1]))
                .max(a[2].abs_diff(b[2]))
                .max(a[3].abs_diff(b[3]));
            if d > 0 {
                diff_pixels += 1;
                if d > max_diff {
                    max_diff = d;
                }
                if d > ADR040_MAX_CHANNEL_DIFF {
                    over_adr040 += 1;
                }
            }
        }

        if max_diff > worst_diff {
            worst_diff = max_diff;
        }
        let status = if max_diff == 0 {
            exact_pixels += 1;
            "EXACT"
        } else if max_diff <= ADR040_MAX_CHANNEL_DIFF {
            "OK_ADR040"
        } else {
            failed += 1;
            "FAIL"
        };

        println!(
            "{}\t{}\t{}x{}\tmax_diff={}\tdiff_px={}\tover_2={}\tpng_identical={}\t{}",
            entry.name,
            entry.class,
            rust_decoded.width,
            rust_decoded.height,
            max_diff,
            diff_pixels,
            over_adr040,
            png_identical,
            status
        );
    }

    println!(
        "# dir={} total={} exact_pixels={} png_identical={} worst_max_diff={} failed={}",
        dir.display(),
        total,
        exact_pixels,
        identical_png,
        worst_diff,
        failed
    );

    if failed > 0 {
        Err(format!(
            "{failed} fixture(s) exceeded ADR-040 in {}",
            dir.display()
        ))
    } else {
        Ok((total, exact_pixels, identical_png, worst_diff))
    }
}

fn main() -> ExitCode {
    let args: Vec<PathBuf> = env::args().skip(1).map(PathBuf::from).collect();
    let dirs = if args.is_empty() {
        vec![PathBuf::from("rust/target/render-parity/capture")]
    } else {
        args
    };

    let mut had_error = false;
    for dir in &dirs {
        if let Err(err) = check_dir(dir) {
            eprintln!("error: {err}");
            had_error = true;
        }
    }

    if had_error {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
