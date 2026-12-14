//! Compiles `src/shim.cpp` against the HarfBuzz bundled with the Skia checkout
//! (`rust/target/skia-src`, ADR-013): the glyph outlines, glyph coverage and segment shaping of
//! `text/font/harfbuzz.ts` read through it, so the font host and the renderer share one HarfBuzz.
use std::{env, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let harfbuzz = manifest.join(
        "../../target/skia-src/rust-skia/skia-bindings/skia/third_party/externals/harfbuzz/src",
    );
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(&harfbuzz)
        .file("src/shim.cpp");
    build.compile("font_host_shim");
    println!("cargo:rerun-if-changed=src/shim.cpp");
}
