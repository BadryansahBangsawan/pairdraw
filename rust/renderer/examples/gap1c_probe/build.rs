//! Compiles `shim.cpp` against the Skia checkout skia-bindings builds, with the definitions
//! `skia-bindings` recorded (`skia-defines.txt`, the same file `renderer-parity` reads).

use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("a manifest dir"));
    let skia = manifest.join("../../../target/skia-src/rust-skia/skia-bindings/skia");
    let mut build = cc::Build::new();
    build.cpp(true).std("c++20").include(&skia).file("shim.cpp");
    match defines_file() {
        Some(file) => {
            for line in fs::read_to_string(&file).unwrap_or_default().lines() {
                let Some(define) = line.strip_prefix("-D") else {
                    continue;
                };
                match define.split_once('=') {
                    Some((name, value)) => {
                        build.define(name, value);
                    }
                    None => {
                        build.define(define, None);
                    }
                }
            }
        }
        None => println!(
            "cargo:warning=no skia-defines.txt in the target directory; compiling the shim \
             without Skia's recorded definitions"
        ),
    }
    build.compile("gap1c_probe_shim");
    println!("cargo:rerun-if-changed=shim.cpp");
    println!("cargo:rerun-if-env-changed=CALIB_SKIA_DEFINES");
}

/// `skia-defines.txt` as `skia-bindings` wrote it: the one `CALIB_SKIA_DEFINES` names, else the
/// newest under the target directory's build folder.
fn defines_file() -> Option<PathBuf> {
    if let Ok(named) = env::var("CALIB_SKIA_DEFINES") {
        let path = PathBuf::from(named);
        if path.is_file() {
            return Some(path);
        }
    }
    let out = PathBuf::from(env::var("OUT_DIR").ok()?);
    let build = out.parent()?.parent()?;
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(build)
        .ok()?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("skia-bindings-")
        })
        .filter_map(|entry| {
            let file = entry.path().join("out/skia/skia-defines.txt");
            let modified = fs::metadata(&file).ok()?.modified().ok()?;
            Some((modified, file))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, file)| file)
}
