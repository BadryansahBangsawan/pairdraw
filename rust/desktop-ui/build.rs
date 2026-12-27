//! Compiles `rust/desktop/ui/app.slint`. The native menu's markup (`pairdraw-menu.slint`) is generated first
//! from the `ui-commands` schema by the app's `src/menu.rs`, because Slint lowers a `MenuBar` at compile time.
//!
//! The generated code is far too much for one run of rustc, which keeps all of a crate in memory until it is
//! checked. Slint writes every component as a module of its own, each after the ones it uses. So the types and
//! globals go into `code`, whose build script this is, the components in their order into the crates `part-1`
//! to `part-7`, each of which sees the one before it, and the window into `pairdraw-desktop-ui`.

#[path = "../desktop/src/menu.rs"]
#[allow(dead_code)]
mod menu;

/// As many as there are `part-` crates: each then takes about 3 GB to compile. The last one is named in
/// `Cargo.toml`, and all of them in `rust/tools/quick.toml`.
const PARTS: usize = 7;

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
    println!("cargo:rerun-if-changed=../build.rs");
    println!("cargo:rerun-if-changed=../../desktop/src/menu.rs");
    println!("cargo:rerun-if-changed=../../shared/ui-commands/src");
    // Debug info names the elements, so the testing backend's search API (the flow harness and
    // `tests/shell.rs`) finds controls by their accessible role and label.
    let mut config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![generated])
        .with_debug_info(true);
    if !live {
        config = config.as_library("Pairdraw");
    }
    slint_build::compile_with_config("../../desktop/ui/app.slint", config)
        .expect("compile rust/desktop/ui/app.slint");
    let generated = out.join("app.rs");
    if live {
        read_markup_of_env(&generated);
    }
    let code = std::fs::read_to_string(&generated).expect("read app.rs");
    // Cargo gives it to the parts as `DEP_PAIRDRAW_DESKTOP_UI_CODE`.
    println!("cargo:code={}", out.display());
    let files = if live {
        // The stub is small, and its window is not made of modules.
        let mut files = vec![code];
        files.resize(PARTS + 1, String::new());
        files.push("pub use pairdraw_desktop_ui_code::*;\n".to_owned());
        files
    } else {
        std::fs::remove_file(&generated).expect("remove app.rs");
        divide(&code)
    };
    let names = std::iter::once("first.rs".to_owned())
        .chain((1..=PARTS).map(|part| format!("part-{part}.rs")))
        .chain(std::iter::once("window.rs".to_owned()));
    for (name, code) in names.zip(files) {
        std::fs::write(out.join(name), code).expect("write a part");
    }
}

/// The code of `code`, of each part and of the window. Any other shape of the generated code than the one this
/// was written for ends the build here or in the compiler: nothing is dropped, only moved and made public.
fn divide(code: &str) -> Vec<String> {
    const COMPONENT: &str = "\n     mod sc_";
    const IMPLEMENTS: &str = "\n     impl < 'a > slint :: Global < 'a , ";
    const GLOBALS: &str = "\n     pub struct SharedGlobals {";

    // `mod slint_generatedMainWindow { <allow> <uses> <types and globals> <components> <window> <shared globals> }`,
    // then what the module exports.
    let body = code.find('{').expect("the module") + 1;
    let exports = code
        .find("\n # [allow (unused_imports)] pub use slint_generated")
        .expect("the exports");
    let end = code[..exports].rfind('}').expect("the end of the module");
    let types = code
        .find("\n     # [derive (Default")
        .expect("the first type");
    let first = code.find(COMPONENT).expect("the first component");
    let last = code.rfind(COMPONENT).expect("the last component");
    // `use sc_Name :: * ;` closes a component.
    let window = last + code[last..].find("\n     use sc_").expect("a last use") + 1;
    let window = window + code[window..].find('\n').expect("a line") + 1;
    let shared = code.find(GLOBALS).expect("the shared globals");
    assert!(body < types && types < first && last < window && window < shared && shared < end);

    let open = |code: &str| {
        code.replace("pub (super)", "pub")
            .replace("(super)", "")
            .replace("\n     mod sc_", "\n     pub mod sc_")
            .replace("\n     use sc_", "\n     pub use sc_")
    };
    let uses = "use slint::private_unstable_api::re_exports as sp;\n\
        use sp::{ItemTree as _, Model as _, ModelExt as _, RepeatedItemTree as _};\n";

    // How the window gives a global: it has to stand where the window does.
    let mut globals = String::new();
    let mut window_code = String::new();
    let mut rest = &code[types..first];
    while let Some(at) = rest.find(IMPLEMENTS) {
        globals.push_str(&rest[..at]);
        // The next item starts at the same depth, one line after the brace that closes this one.
        let item = &rest[at + 1..];
        let stop = item
            .match_indices("\n     ")
            .map(|(next, _)| next)
            .find(|next| !item[next + 6..].starts_with([' ', '}', '{', ';']))
            .unwrap_or(item.len());
        window_code.push_str(&item[..stop]);
        window_code.push('\n');
        rest = &item[stop..];
    }
    globals.push_str(rest);

    let first_part = format!(
        "{uses}{}{}",
        open(&globals),
        open(&code[shared..end])
            .replace("\n     static ", "\n     pub static ")
            .replace("\n         fn ", "\n         pub fn ")
    );
    let mut files = vec![first_part];

    let starts: Vec<usize> = code[first..window]
        .match_indices(COMPONENT)
        .map(|(at, _)| first + at)
        .chain([window])
        .collect();
    let size = (window - first) / PARTS + 1;
    let mut from = first;
    for part in 1..=PARTS {
        let wanted = if part == PARTS {
            window
        } else {
            first + size * part
        };
        // The border nearest to an equal share.
        let to = starts
            .iter()
            .copied()
            .min_by_key(|start| start.abs_diff(wanted))
            .expect("a border")
            .max(from);
        files.push(format!("{uses}{}", open(&code[from..to])));
        from = to;
    }

    files.push(format!(
        "{}\n    pub use pairdraw_desktop_ui_code::*;\n    pub use pairdraw_desktop_ui_part_{PARTS}::*;\n\
         {window_code}{}}}{}",
        &code[..types],
        &code[window..shared],
        &code[exports..],
    ));
    files
}

/// The stub names the markup it was built from; `PAIRDRAW_UI` names another worktree's, so that one
/// program shows the markup of every lane.
fn read_markup_of_env(generated: &std::path::Path) {
    let code = std::fs::read_to_string(generated).expect("read app.rs");
    let markup = std::path::absolute("../../desktop/ui/app.slint").expect("absolute path");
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
