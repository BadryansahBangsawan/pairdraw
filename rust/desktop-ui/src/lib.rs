//! The window Slint generates from `rust/desktop/ui/app.slint`: some 150 MB of Rust that changes only with the
//! markup. `pairdraw_desktop` re-exports it, so the app and its tests keep their paths. The components the
//! window is made of stand in the parts beside this crate, because one crate of them took 14 to 21 GB to compile.

include!(concat!(env!("PAIRDRAW_UI_CODE"), "/window.rs"));

/// The check states of the native menu's checkboxes, by the index of their entry.
pub mod menu_checked {
    use super::MenuModel;

    include!(concat!(
        env!("PAIRDRAW_UI_CODE"),
        "/menu-ui/menu_checked.rs"
    ));
}
