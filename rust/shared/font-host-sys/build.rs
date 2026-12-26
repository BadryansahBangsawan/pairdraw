//! Compiles:
//! 1. `src/shim.cpp` against the HarfBuzz bundled with the Skia checkout (`rust/target/skia-src`,
//!    ADR-013) for glyph outlines, glyph coverage and segment shaping.
//! 2. `src/hb1500_shim.cc` against the vendored HarfBuzz 15.0.0 subsetter (matching harfbuzzjs
//!    1.6.4's `harfbuzz-subset.wasm` with `HB_TINY`, `HB_USE_INTERNAL_QSORT`, and
//!    `config-override-subset.h`). Its objects define no symbol Skia's HarfBuzz 14.5.1 does:
//!    every C++ symbol is inside `namespace pd_hb1500`, the C API is `HB_EXTERN static`, and
//!    `vendor/harfbuzz-15.0.0/symbol_prefix.h` renames the `extern "C"` internals a namespace
//!    cannot, so no target needs `ld -r`/`objcopy`/`ar` localization.
use std::env;
use std::path::PathBuf;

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

    // Vendored HarfBuzz 15.0.0 subsetter (`staticFontInstance`).
    let hb1500 = manifest.join("vendor/harfbuzz-15.0.0");
    let hb1500_src = hb1500.join("src");
    let shim_cc = manifest.join("src/hb1500_shim.cc");
    let prefix_h = hb1500.join("symbol_prefix.h");
    let config_h = hb1500.join("config-override-subset.h");
    println!("cargo:rerun-if-changed={}", shim_cc.display());
    println!("cargo:rerun-if-changed={}", prefix_h.display());
    println!("cargo:rerun-if-changed={}", config_h.display());

    let mut sub = cc::Build::new();
    sub.cpp(true)
        .std("c++17")
        .warnings(false)
        .include(&hb1500)
        .include(&hb1500_src)
        .file(&shim_cc);

    // MSVC has none of these flags and needs none: the namespace and `HB_EXTERN static` do the
    // isolation, not visibility. Its own compiler refuses the functions of the C API that the subsetter
    // declares and leaves out; Clang, which Skia is built with there too, takes them as elsewhere.
    if env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "msvc" {
        println!("cargo:rerun-if-env-changed=LLVM_HOME");
        let clang = env::var("LLVM_HOME").map_or_else(
            |_| PathBuf::from("clang-cl"),
            |home| PathBuf::from(home).join("bin/clang-cl.exe"),
        );
        sub.compiler(clang);
    } else {
        sub.flag("-fno-exceptions")
            .flag("-fno-rtti")
            .flag("-fno-threadsafe-statics")
            .flag("-fvisibility=hidden")
            .flag("-fvisibility-inlines-hidden");
    }

    // The shim exports only `pd_hb1500_static_font_instance` and `pd_hb1500_free`. cc reports the
    // C++ standard library for `cpp(true)`, so no extra link flag is needed on any target.
    sub.compile("pd_hb1500");
}
