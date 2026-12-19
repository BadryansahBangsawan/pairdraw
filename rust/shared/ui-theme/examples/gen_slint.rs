//! Writes `ui/theme.slint` from the crate's token tables.
//! Run from the worktree root: `cargo run --release --manifest-path rust/shared/ui-theme/Cargo.toml --example gen_slint`.

use std::path::Path;

fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(ui_theme::slint_gen::SLINT_FILE);
    if let Some(parent) = path.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        eprintln!("cannot create {}: {error}", parent.display());
        std::process::exit(1);
    }
    if let Err(error) = std::fs::write(&path, ui_theme::slint_gen::slint_source()) {
        eprintln!("cannot write {}: {error}", path.display());
        std::process::exit(1);
    }
    println!("wrote {}", path.display());
}
