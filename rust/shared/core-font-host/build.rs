//! Compiles:
//! 1. `src/shim.cpp` against the HarfBuzz bundled with the Skia checkout (`rust/target/skia-src`,
//!    ADR-013) for glyph outlines, glyph coverage and segment shaping.
//! 2. `src/hb1500_shim.cc` against the vendored HarfBuzz 15.0.0 subsetter (matching harfbuzzjs
//!    1.6.4's `harfbuzz-subset.wasm` with `HB_TINY`, `HB_USE_INTERNAL_QSORT`, and
//!    `config-override-subset.h`), with all internal symbols localized so zero symbols collide
//!    with Skia's HarfBuzz 14.5.1.
use std::env;
use std::path::PathBuf;
use std::process::Command;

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
    let config_h = hb1500.join("config-override-subset.h");
    println!("cargo:rerun-if-changed={}", shim_cc.display());
    println!("cargo:rerun-if-changed={}", config_h.display());

    let mut sub = cc::Build::new();
    sub.cpp(true)
        .std("c++17")
        .warnings(false)
        .include(&hb1500)
        .include(&hb1500_src)
        .file(&shim_cc);

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "msvc" {
        sub.flag("-fno-exceptions")
            .flag("-fno-rtti")
            .flag("-fno-threadsafe-statics")
            .flag("-fvisibility=hidden")
            .flag("-fvisibility-inlines-hidden");
    }

    if target_os == "macos" || target_os == "linux" {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
        let objs = sub.compile_intermediates();
        let raw_obj = &objs[0];
        let localized_obj = out_dir.join("pd_hb1500_localized.o");

        let status = if target_os == "macos" {
            Command::new("ld")
                .args([
                    "-r",
                    "-exported_symbol",
                    "_pd_hb1500_static_font_instance",
                    "-exported_symbol",
                    "_pd_hb1500_free",
                ])
                .arg(raw_obj)
                .arg("-o")
                .arg(&localized_obj)
                .status()
        } else {
            Command::new("objcopy")
                .args([
                    "--keep-global-symbol=pd_hb1500_static_font_instance",
                    "--keep-global-symbol=pd_hb1500_free",
                ])
                .arg(raw_obj)
                .arg(&localized_obj)
                .status()
        };
        assert!(
            status.is_ok_and(|s| s.success()),
            "failed to localize HarfBuzz 15.0.0 symbols"
        );

        let lib_path = out_dir.join("libpd_hb1500.a");
        let _ = std::fs::remove_file(&lib_path);
        let ar_status = Command::new("ar")
            .arg("rcs")
            .arg(&lib_path)
            .arg(&localized_obj)
            .status();
        assert!(
            ar_status.is_ok_and(|s| s.success()),
            "failed to archive libpd_hb1500.a"
        );
        println!("cargo:rustc-link-search=native={}", out_dir.display());
        println!("cargo:rustc-link-lib=static=pd_hb1500");
        if target_os == "macos" {
            println!("cargo:rustc-link-lib=c++");
        } else {
            println!("cargo:rustc-link-lib=stdc++");
        }
    } else {
        sub.compile("pd_hb1500");
    }
}
