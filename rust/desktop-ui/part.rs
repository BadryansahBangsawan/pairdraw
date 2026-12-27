//! Tells a part of the interface where `code` left the generated code.

fn main() {
    println!("cargo:rerun-if-changed=../part.rs");
    let code = std::env::var("DEP_PAIRDRAW_DESKTOP_UI_CODE").expect("the folder of the code");
    println!("cargo:rustc-env=PAIRDRAW_UI_CODE={code}");
}
