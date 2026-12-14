use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

fn collect_c_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)? {
        entries.push(entry?.path());
    }
    entries.sort();
    for path in entries {
        if path.extension().and_then(|ext| ext.to_str()) == Some("c") {
            out.push(path);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let vendor_root = manifest_dir.join("vendor").join("libwebp-1.6.0");
    let prefix_header = vendor_root.join("symbol_prefix.h");
    let shim_c = manifest_dir.join("src").join("webp160_shim.c");

    println!("cargo:rerun-if-changed={}", shim_c.display());
    println!("cargo:rerun-if-changed={}", prefix_header.display());

    let mut c_files = vec![shim_c];
    for sub in ["src/enc", "src/utils", "src/dsp", "sharpyuv"] {
        let dir = vendor_root.join(sub);
        println!("cargo:rerun-if-changed={}", dir.display());
        collect_c_files(&dir, &mut c_files)?;
    }

    let mut build = cc::Build::new();
    build
        .include(&vendor_root)
        .include(vendor_root.join("src"))
        .warnings(false);

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        build.flag(format!("/FI{}", prefix_header.display()));
    } else {
        build
            .flag("-include")
            .flag(prefix_header.to_string_lossy().as_ref());
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch == "aarch64" {
        build.define("WEBP_HAVE_NEON", None);
    }

    for file in &c_files {
        build.file(file);
    }

    build.compile("pd_webp160");
    Ok(())
}
