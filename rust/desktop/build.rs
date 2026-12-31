//! Windows and macOS take the size of the first thread's stack from the program file; see `src/stack.rs`. On Linux the
//! libraries of the system are not to take the functions of the C libraries in the program; see `tests/own_symbols.rs`.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:{}", 120 << 20);
        // The tests that run the app on their first thread go as deep as it does.
        println!("cargo:rustc-link-arg-tests=/STACK:{}", 120 << 20);
    }
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos") {
        // The linker of a Mac wants it in hexadecimal and in whole pages, which are 16 KB there.
        println!("cargo:rustc-link-arg-bins=-Wl,-stack_size,{:#x}", 120 << 20);
    }
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo:rustc-link-arg=-Wl,--exclude-libs,ALL");
    }
}
