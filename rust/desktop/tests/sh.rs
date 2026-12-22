//! Integration tests covering lane SH cross-screen shell parity behaviors:
//! - Default Pairdraw accent (`#ff5b2e`) instead of blue.
//! - Layers panel toggle, Place image action, Keyboard shortcuts dialog (`?` / Escape).
//! - Bottom-right Zoom dropdown pill (zoom presets, editable zoom input, pixel grid/snap/rulers/comments).
//! - AppearanceSection (independent corners + corner smoothing) and LayoutGridSection.
//! - Left panel Slides tab absent (ADR-007).
//! - Settings › Fonts and Diagnostics enabled and interactive.

use i_slint_backend_testing::AccessibleRole;
use pairdraw_desktop::{
    Modifiers, Panels, PointerKind, SH, Theme, headless_app, headless_shell, headless_window,
};
use slint::{ComponentHandle as _, Model as _};

#[test]
fn lane_sh_shell_parity_end_to_end() {
    let dir = std::env::temp_dir().join(format!("pairdraw-sh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");

    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let panels = window.global::<Panels>();
    let sh = window.global::<SH>();
    let theme = window.global::<Theme>();

    // 1. Default accent is Pairdraw orange (#ff5b2e), not blue.
    let accent = theme.get_accent();
    assert_eq!(
        (accent.red(), accent.green(), accent.blue()),
        (0xff, 0x5b, 0x2e),
        "default accent must be Pairdraw #ff5b2e"
    );
    let sel = pairdraw_desktop::render::selection_theme();
    assert!(
        sel.color.r > 0.95 && sel.color.g < 0.45 && sel.color.b < 0.25,
        "canvas selection outline must use Pairdraw orange, got {:?}",
        sel.color
    );

    // 2. Slides tab is absent (ADR-007).
    let find_role = |label: &str| {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&*window, label)
            .filter_map(|el| el.accessible_role())
            .find(|r| *r != AccessibleRole::None)
    };
    assert_eq!(
        find_role("Slides"),
        None,
        "Slides tab must be absent (ADR-007)"
    );

    // 3. Toolbar buttons: Toggle layers panel, Place image, Keyboard shortcuts.
    assert_eq!(
        find_role("Toggle layers panel"),
        Some(AccessibleRole::Button)
    );
    assert_eq!(find_role("Place image"), Some(AccessibleRole::Button));
    assert_eq!(
        find_role("Keyboard shortcuts"),
        Some(AccessibleRole::Button)
    );

    // Toggle layers panel off and back on.
    assert!(panels.get_open());
    panels.set_open(false);
    assert!(!panels.get_open());
    panels.set_open(true);
    assert!(panels.get_open());

    // 4. Draw a frame so Appearance + Layout guide + Zoom + Shortcuts can be exercised.
    {
        let mut s = shell.borrow_mut();
        s.choose_tool("FRAME");
        let mods = Modifiers::default();
        s.canvas_pointer(PointerKind::Down, 120.0, 120.0, 0, mods);
        s.canvas_pointer(PointerKind::Move, 420.0, 340.0, 0, mods);
        s.canvas_pointer(PointerKind::Up, 420.0, 340.0, 0, mods);
        s.choose_tool("SELECT");
    }
    let app = headless_app().expect("app");
    assert_eq!(app.borrow().editor.state.selected_ids.len(), 1);

    // 5. Shortcut sheet opens, searches, and Escape closes without deselecting.
    sh.invoke_shortcuts_toggle();
    assert!(sh.get_shortcuts_open());
    assert!(sh.get_shortcuts_groups().row_count() >= 4);
    sh.invoke_shortcuts_query_edited("zoom".into());
    assert!(sh.get_shortcuts_groups().row_count() >= 1);
    assert!(shell.borrow_mut().escape_or_deselect());
    assert!(!sh.get_shortcuts_open());
    assert_eq!(
        app.borrow().editor.state.selected_ids.len(),
        1,
        "Escape closed shortcut sheet without deselecting canvas"
    );

    // 6. Zoom dropdown pill: edit zoom to 200%, toggle pixel grid, snap, rulers, comments.
    sh.invoke_zoom_toggle();
    assert!(sh.get_zoom_open());
    sh.invoke_zoom_commit_edit("200".into());
    assert!(!sh.get_zoom_open());
    assert!((app.borrow().viewport.zoom - 2.0).abs() < 1e-6);
    assert_eq!(sh.get_zoom_percent(), 200);
    assert_eq!(sh.get_zoom_preset(), 3);

    sh.invoke_zoom_action("toggle-pixel-grid".into());
    assert!(!app.borrow().show_pixel_grid);
    sh.invoke_zoom_action("toggle-rulers".into());
    assert!(app.borrow().show_rulers);
    let snap_before = sh.get_snap_pixel_grid();
    sh.invoke_zoom_action("toggle-snap-pixel-grid".into());
    assert_eq!(sh.get_snap_pixel_grid(), !snap_before);

    // 7. AppearanceSection: corner smoothing + independent corners.
    panels.invoke_choose_view("design".into());
    panels.invoke_field("corner-smoothing".into(), "60".into());
    assert_eq!(panels.get_corner_smoothing().as_str(), "60");
    panels.invoke_action("toggle-independent-corners".into());
    assert!(panels.get_independent_corners());
    panels.invoke_field("radius-tl".into(), "12".into());
    assert_eq!(panels.get_radius_tl().as_str(), "12");

    // 8. LayoutGridSection: add, expand, change pattern, edit count, toggle visibility, remove.
    panels.invoke_action("grid-add".into());
    assert_eq!(panels.get_layout_grids().row_count(), 1);
    assert_eq!(
        panels
            .get_layout_grids()
            .row_data(0)
            .expect("row")
            .summary
            .as_str(),
        "Grid 10px"
    );
    panels.invoke_action("grid-expand:0".into());
    assert!(panels.get_layout_grids().row_data(0).expect("row").expanded);
    panels.invoke_action("grid-pattern:0:COLUMNS".into());
    assert_eq!(
        panels
            .get_layout_grids()
            .row_data(0)
            .expect("row")
            .summary
            .as_str(),
        "5 columns"
    );
    panels.invoke_field("grid-count:0".into(), "12".into());
    assert_eq!(
        panels
            .get_layout_grids()
            .row_data(0)
            .expect("row")
            .summary
            .as_str(),
        "12 columns"
    );
    panels.invoke_action("grid-visible:0".into());
    assert!(!panels.get_layout_grids().row_data(0).expect("row").visible);
    panels.invoke_action("grid-remove:0".into());
    assert_eq!(panels.get_layout_grids().row_count(), 0);

    // 9. Settings › Fonts and Diagnostics are enabled and interactive.
    shell.borrow_mut().dispatch("settings");
    let nav = window.get_settings_nav();
    let fonts_item = nav.iter().find(|n| n.id == "fonts").expect("fonts nav");
    assert!(fonts_item.enabled, "Fonts must be enabled");
    let diag_item = nav
        .iter()
        .find(|n| n.id == "diagnostics")
        .expect("diagnostics nav");
    assert!(diag_item.enabled, "Diagnostics must be enabled");

    shell.borrow_mut().settings_section_chosen("fonts");
    assert_eq!(window.get_settings_section().as_str(), "fonts");
    assert!(sh.get_fonts_online_enabled());
    sh.invoke_fonts_toggle_online();
    assert!(!sh.get_fonts_online_enabled());

    shell
        .borrow_mut()
        .record_diagnostic("error", "test", "boom");
    shell.borrow_mut().settings_section_chosen("diagnostics");
    assert_eq!(window.get_settings_section().as_str(), "diagnostics");
    assert_eq!(sh.get_diag_events().row_count(), 1);
    // 9b. The event filters (`recent.ts`): level, category, pages of 20.
    {
        let mut shell = shell.borrow_mut();
        for i in 0..25 {
            shell.record_diagnostic("info", "document", &format!("saved {i}"));
        }
        shell.record_diagnostic("warning", "sync", "slow");
        shell.refresh_sh_diagnostics();
    }
    let labels = |sh: &SH| -> Vec<String> {
        sh.get_diag_category_options()
            .iter()
            .map(Into::into)
            .collect()
    };
    assert_eq!(labels(&sh), ["All categories", "Sync", "Document", "test"]);
    assert_eq!(sh.get_diag_events().row_count(), 20);
    assert!(sh.get_diag_has_more());
    assert_eq!(sh.get_diag_showing_label(), "20 of 27");
    sh.invoke_diag_show_more();
    assert_eq!(sh.get_diag_events().row_count(), 27);
    assert!(!sh.get_diag_has_more());
    // A new filter starts from the first page.
    sh.invoke_diag_category_chosen(2);
    assert_eq!(sh.get_diag_category_index(), 2);
    assert_eq!(sh.get_diag_showing_label(), "20 of 25");
    sh.invoke_diag_level_chosen(true);
    assert_eq!(sh.get_diag_events().row_count(), 0);
    assert!(sh.get_diag_has_events());
    sh.invoke_diag_category_chosen(0);
    let shown: Vec<String> = sh
        .get_diag_events()
        .iter()
        .map(|e| format!("{}:{}", e.level, e.message))
        .collect();
    assert_eq!(shown, ["warning:slow", "error:boom"]);
    // A cleared log drops the chosen category, so later events stay visible.
    sh.invoke_diag_category_chosen(1);
    sh.invoke_diag_clear_request();
    assert!(sh.get_diag_clear_confirm_open());
    sh.invoke_diag_clear_confirm();
    assert_eq!(sh.get_diag_events().row_count(), 0);
    assert_eq!(sh.get_diag_category_index(), 0);
    assert_eq!(labels(&sh), ["All categories"]);

    let _ = std::fs::remove_dir_all(&dir);
}
