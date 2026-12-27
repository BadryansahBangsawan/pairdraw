//! Compiles `rust/desktop/ui/app.slint`. The native menu's markup (`pairdraw-menu.slint`) is generated first
//! from the `ui-commands` schema by the app's `src/menu.rs`, because Slint lowers a `MenuBar` at compile time.

#[path = "../desktop/src/menu.rs"]
#[allow(dead_code)]
mod menu;

fn main() {
    // `MouseCursor.custom`: the canvas shows Pairdraw's own cursors, turned with the layer.
    // SAFETY: the build script has one thread, and nothing has read the environment yet.
    unsafe { std::env::set_var("SLINT_ENABLE_EXPERIMENTAL_FEATURES", "custom-mouse-cursor") };
    let live = std::env::var_os("CARGO_FEATURE_LIVE").is_some();
    if live {
        // SAFETY: as above.
        unsafe { std::env::set_var("SLINT_LIVE_PREVIEW", "1") };
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let generated = out.join("menu-ui");
    std::fs::create_dir_all(&generated).expect("create menu-ui");
    let target = std::env::var("CARGO_CFG_TARGET_OS").expect("CARGO_CFG_TARGET_OS");
    let platform = menu::platform_of(&target);
    let source = menu::menu_source_for(platform);
    let path = generated.join("pairdraw-menu.slint");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(source.as_str()) {
        std::fs::write(&path, source).expect("write pairdraw-menu.slint");
        // Slint names this file to cargo as an input: written after the script started it would be newer
        // than the run, and the next build would compile the whole interface again.
        std::fs::File::options()
            .write(true)
            .open(&path)
            .and_then(|file| file.set_modified(std::time::SystemTime::UNIX_EPOCH))
            .expect("date pairdraw-menu.slint");
    }
    let accessors =
        menu::checked_accessors_source(&menu::native_entries(platform, &menu::NATIVE_FEATURES));
    std::fs::write(generated.join("menu_checked.rs"), accessors).expect("write menu_checked.rs");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../desktop/src/menu.rs");
    println!("cargo:rerun-if-changed=../shared/ui-commands/src");
    // Debug info names the elements, so the testing backend's search API (the flow harness and
    // `tests/shell.rs`) finds controls by their accessible role and label.
    let config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![generated])
        .with_debug_info(true);
    slint_build::compile_with_config("../desktop/ui/app.slint", config)
        .expect("compile rust/desktop/ui/app.slint");
    if live {
        read_markup_of_env(&out.join("app.rs"));
    }
}

/// The stub names the markup it was built from; `PAIRDRAW_UI` names another worktree's, so that one
/// program shows the markup of every lane.
fn read_markup_of_env(generated: &std::path::Path) {
    let code = std::fs::read_to_string(generated).expect("read app.rs");
    let markup = std::path::absolute("../desktop/ui/app.slint").expect("absolute path");
    let at = code
        .find("/app.slint\"")
        .expect("the stub names its markup");
    let start = code[..at].rfind('"').expect("the start of the path");
    let stop = at + "/app.slint\"".len();
    let literal = code[start..stop].to_owned();
    let by_env = format!(
        "std::env::var(\"PAIRDRAW_UI\").unwrap_or_else(|_| {:?}.to_owned())",
        markup.display().to_string()
    );
    std::fs::write(generated, code.replace(&literal, &by_env)).expect("write app.rs");
}
