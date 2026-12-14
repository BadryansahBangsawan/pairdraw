//! Compiles `src/shim.cpp` against the Skia checkout skia-bindings builds, with the definitions
//! that build recorded (`skia-defines.txt`, named by `CALIB_SKIA_DEFINES`).
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let skia = manifest.join("../../../../target/skia-src/rust-skia/skia-bindings/skia");
    let defines =
        env::var("CALIB_SKIA_DEFINES").expect("CALIB_SKIA_DEFINES names skia-defines.txt");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++20")
        .include(&skia)
        .file("src/shim.cpp");
    for line in fs::read_to_string(&defines)
        .expect("skia-defines.txt")
        .lines()
    {
        let Some(define) = line.strip_prefix("-D") else {
            continue;
        };
        match define.split_once('=') {
            Some((name, value)) => build.define(name, value),
            None => build.define(define, None),
        };
    }
    build.compile("calib_shim");
    println!("cargo:rerun-if-changed=src/shim.cpp");
    println!("cargo:rerun-if-env-changed=CALIB_SKIA_DEFINES");
}
