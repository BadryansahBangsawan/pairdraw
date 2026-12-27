//! Integration tests covering lane SH cross-screen shell parity behaviors:
//! - Default Pairdraw accent (`#ff5b2e`) instead of blue.
//! - Layers panel toggle, Place image action, Keyboard shortcuts dialog (`?` / Escape).
//! - Bottom-right Zoom dropdown pill (zoom presets, editable zoom input, pixel grid/rulers/comments).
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
        sel.color.r < 0.1 && sel.color.g < 0.1 && sel.color.b < 0.1,
        "the selection on a light page is ink, got {:?}",
        sel.color
    );
    let look = sel.look.expect("the own look of the selection");
    assert!(
        look.on_dark.0.r > 0.9,
        "and light on a dark page, got {:?}",
        look.on_dark.0
    );
    let held = look.accent;
    assert!(
        held.r > 0.95 && held.g < 0.45 && held.b < 0.25,
        "the point a person holds must use Pairdraw orange, got {held:?}"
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

    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    // 3. The frame's buttons: Toggle layers panel, Place image, and More, which holds Keyboard shortcuts.
    assert_eq!(
        find_role("Toggle layers panel"),
        Some(AccessibleRole::Button)
    );
    assert_eq!(find_role("Place image"), Some(AccessibleRole::Button));
    window.set_show_actions(true);
    let more = i_slint_backend_testing::ElementHandle::find_by_accessible_label(&*window, "More")
        .next()
        .expect("More");
    more.invoke_accessible_default_action();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    assert_eq!(
        find_role("Keyboard shortcuts"),
        Some(AccessibleRole::ListItem)
    );
    more.invoke_accessible_default_action();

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

    // 6. Zoom dropdown pill: edit zoom to 200%, toggle pixel grid, rulers, comments.
    sh.invoke_zoom_toggle();
    assert!(sh.get_zoom_open());
    sh.invoke_zoom_commit_edit("200".into());
    assert!(!sh.get_zoom_open());
    assert!((app.borrow().viewport.zoom - 2.0).abs() < 1e-6);
    assert_eq!(sh.get_zoom_percent(), 200);
    assert_eq!(sh.get_zoom_preset(), 3);
    // The wheel moves the camera without the menu; the pill follows it.
    app.borrow_mut().viewport.zoom = 1.5;
    shell.borrow().refresh_panes();
    assert_eq!(sh.get_zoom_percent(), 150);
    assert_eq!(sh.get_zoom_preset(), 0);

    sh.invoke_zoom_action("toggle-pixel-grid".into());
    assert!(!app.borrow().show_pixel_grid);
    sh.invoke_zoom_action("toggle-rulers".into());
    assert!(app.borrow().show_rulers);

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

    let _ = std::fs::remove_dir_all(&dir);
}
