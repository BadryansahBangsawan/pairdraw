//! Compiles `src/text/shim.cpp` against the HarfBuzz bundled with the Skia checkout
//! (`rust/target/skia-src`, ADR-013), whose glyph outlines the decoration ink reads.
use std::{env, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let harfbuzz = manifest
        .join("../target/skia-src/rust-skia/skia-bindings/skia/third_party/externals/harfbuzz/src");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(&harfbuzz)
        .file("src/text/shim.cpp");
    build.compile("text_shim");
    println!("cargo:rerun-if-changed=src/text/shim.cpp");
}
