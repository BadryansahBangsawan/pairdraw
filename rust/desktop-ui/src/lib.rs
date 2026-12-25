//! The window Slint generates from `rust/desktop/ui/app.slint`: 42 MB of Rust that changes only with the
//! markup. `pairdraw_desktop` re-exports it, so the app and its tests keep their paths.

slint::include_modules!();

/// The check states of the native menu's checkboxes, by the index of their entry.
pub mod menu_checked {
    use super::MenuModel;

    include!(concat!(env!("OUT_DIR"), "/menu-ui/menu_checked.rs"));
}
