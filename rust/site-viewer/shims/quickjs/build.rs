//! Writes the one macro `src/lib.rs` includes; there is no C library to build.
fn main() {
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    let text = format!("macro_rules! bindings_env {{ (\"TARGET\") => {{ \"{target}\" }}; }}");
    std::fs::write(format!("{out}/bindings.rs"), text).expect("OUT_DIR can be written");
}
