//! Compiles `ui/app.slint`. The native menu's markup (`pairdraw-menu.slint`) is generated first from the
//! `ui-commands` schema by `src/menu.rs`, because Slint lowers a `MenuBar` at compile time.

#[path = "src/menu.rs"]
#[allow(dead_code)]
mod menu;

fn main() {
    // `MouseCursor.custom`: the canvas shows Pairdraw's own cursors, turned with the layer.
    // SAFETY: the build script has one thread, and nothing has read the environment yet.
    unsafe { std::env::set_var("SLINT_ENABLE_EXPERIMENTAL_FEATURES", "custom-mouse-cursor") };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let generated = out.join("menu-ui");
    std::fs::create_dir_all(&generated).expect("create menu-ui");
    let source = menu::generated_menu_source();
    let path = generated.join("pairdraw-menu.slint");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(source.as_str()) {
        std::fs::write(&path, source).expect("write pairdraw-menu.slint");
    }
    let accessors = menu::checked_accessors_source(&menu::native_entries(
        ui_commands::ShortcutPlatform::Mac,
        &menu::NATIVE_FEATURES,
    ));
    std::fs::write(generated.join("menu_checked.rs"), accessors).expect("write menu_checked.rs");
    println!("cargo:rerun-if-changed=src/menu.rs");
    println!("cargo:rerun-if-changed=../shared/ui-commands/src");
    // Debug info names the elements, so the testing backend's search API (the flow harness and
    // `tests/shell.rs`) finds controls by their accessible role and label.
    let config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![generated])
        .with_debug_info(true);
    slint_build::compile_with_config("ui/app.slint", config).expect("compile ui/app.slint");
}
