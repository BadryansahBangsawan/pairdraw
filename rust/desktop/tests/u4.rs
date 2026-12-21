//! Integration tests covering slice U4 pass 2 behaviors:
//! - Variables Inspector (CSS name, scopes, description), type filter, and live Stylesheet CSS.
//! - Component panel Documentation (link validation), Annotations, Properties, and Behaviour.
//! - Prototype Overflow scrolling, Scroll behavior, and PlayWindow preview Escape handling.
//! - Comments generated guest author identity, card order, and reply count.
//! - Design check (Lint) tab switching and severity filtering.

use pairdraw_desktop::{Panels, PointerKind, U4, headless_app, headless_shell, headless_window};
use slint::{ComponentHandle as _, Model as _};

#[test]
fn u4_pass2_behaviors_end_to_end() {
    let dir = std::env::temp_dir().join(format!("pairdraw-u4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");
    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    let panels = window.global::<Panels>();
    let u4 = window.global::<U4>();

    let drag = |tool: &str, x1: f64, y1: f64, x2: f64, y2: f64| {
        let mut s = shell.borrow_mut();
        s.choose_tool(tool);
        let mods = pairdraw_desktop::Modifiers::default();
        s.canvas_pointer(PointerKind::Down, x1, y1, 0, mods);
        s.canvas_pointer(PointerKind::Move, x2, y2, 0, mods);
        s.canvas_pointer(PointerKind::Up, x2, y2, 0, mods);
        s.choose_tool("SELECT");
    };

    // 1. Variables: collection, modes (via CollectionInspector), variable, CSS name (--color-...), scope, description, filter, stylesheet.
    drag("RECTANGLE", 200.0, 200.0, 320.0, 280.0);
    shell.borrow_mut().dispatch("variables");
    assert!(u4.get_variables_open());
    u4.invoke_variables_create_collection();
    assert_eq!(
        u4.get_var_selected_id().as_str(),
        "",
        "collection inspector shows when no variable selected"
    );
    u4.invoke_variables_add_mode();
    assert_eq!(
        u4.get_var_modes()
            .row_data(1)
            .expect("mode 2")
            .condition
            .as_str(),
        "[data-new-collection=\"mode-2\"]"
    );
    u4.invoke_variables_create_variable("COLOR".into());
    let vid = u4.get_var_selected_id();
    assert!(
        !vid.is_empty(),
        "created variable auto-selected for Inspector"
    );
    u4.invoke_variables_rename_variable(vid.clone(), "brand-primary".into());
    // Regression guard: TS derives `--color-brand-primary` for COLOR variables (not `--brand-primary`).
    assert_eq!(
        u4.get_var_rows()
            .row_data(0)
            .expect("row")
            .css_name
            .as_str(),
        "color-brand-primary"
    );
    assert_eq!(u4.get_var_sel_css_name().as_str(), "color-brand-primary");
    assert_eq!(
        u4.get_var_sel_cells()
            .row_data(0)
            .expect("mode 1")
            .mode_name
            .as_str(),
        "Mode 1"
    );
    assert_eq!(
        u4.get_var_sel_cells()
            .row_data(1)
            .expect("mode 2")
            .mode_name
            .as_str(),
        "Mode 2"
    );
    u4.invoke_variables_set_css_name(vid.clone(), "--brand-accent".into());
    assert_eq!(u4.get_var_sel_css_name().as_str(), "brand-accent");
    u4.invoke_variables_toggle_scope(vid.clone(), "ALL_FILLS".into());
    assert!(
        u4.get_var_sel_scopes()
            .iter()
            .any(|s| s.id == "ALL_FILLS" && s.checked)
    );
    u4.invoke_variables_set_description(vid.clone(), "Main CTA color".into());
    assert_eq!(u4.get_var_sel_description().as_str(), "Main CTA color");
    let css = u4.get_var_stylesheet_css();
    assert!(css.contains("--"), "stylesheet CSS emitted: {css}");
    u4.invoke_variables_set_type_filter("FLOAT".into());
    assert_eq!(u4.get_var_rows().row_count(), 0);
    u4.invoke_variables_set_type_filter("ALL".into());
    assert_eq!(u4.get_var_rows().row_count(), 1);
    u4.invoke_variables_close();

    // 2. Component panel: Description, Documentation link validation, Annotations, Properties, Behaviour.
    shell.borrow_mut().dispatch("selection.createComponent");
    assert!(u4.get_comp_show_docs());
    u4.invoke_comp_set_description("Reusable button".into());
    assert_eq!(u4.get_comp_description().as_str(), "Reusable button");
    u4.invoke_comp_set_doc_link("not-a-url".into());
    assert!(u4.get_comp_doc_link_invalid());
    u4.invoke_comp_set_doc_link("https://example.com/docs".into());
    assert!(!u4.get_comp_doc_link_invalid());
    assert_eq!(u4.get_comp_doc_link().as_str(), "https://example.com/docs");
    assert!(u4.get_comp_show_annotations());
    u4.invoke_comp_set_annotation("Check spacing".into());
    assert_eq!(u4.get_comp_annotation_text().as_str(), "Check spacing");
    u4.invoke_comp_remove_annotation();
    assert_eq!(u4.get_comp_annotation_text().as_str(), "");
    assert!(u4.get_comp_show_props());
    u4.invoke_comp_add_property("TEXT".into());
    u4.invoke_comp_add_property("BOOLEAN".into());
    assert_eq!(u4.get_comp_props().row_count(), 2);
    let pid = u4.get_comp_props().row_data(0).expect("prop").id;
    u4.invoke_comp_rename_property(pid.clone(), "Label".into());
    u4.invoke_comp_set_property_default(pid.clone(), "Submit".into());
    let updated = u4.get_comp_props().row_data(0).expect("prop");
    assert_eq!(updated.name.as_str(), "Label");
    assert_eq!(updated.value.as_str(), "Submit");
    u4.invoke_comp_delete_property(pid);
    assert_eq!(u4.get_comp_props().row_count(), 1);
    assert!(u4.get_comp_show_behaviour());
    u4.invoke_comp_set_behaviour("switch".into());
    assert_eq!(u4.get_comp_behaviour_kind().as_str(), "switch");
    assert_eq!(u4.get_comp_behaviour_label().as_str(), "Switch");
    u4.invoke_comp_remove_behaviour();
    assert_eq!(u4.get_comp_behaviour_kind().as_str(), "");

    // 3. Prototype: Overflow scrolling + PlayWindow live preview open/Escape preserves selection.
    drag("FRAME", 420.0, 200.0, 620.0, 360.0);
    assert!(u4.get_proto_show_overflow());
    panels.invoke_open_menu("proto-overflow:0".into(), 100.0, 400.0, 140.0);
    panels.invoke_menu_pick(1); // Vertical
    assert_eq!(u4.get_proto_overflow_label().as_str(), "Vertical");
    u4.invoke_preview_open_requested();
    assert!(u4.get_preview_open());
    let sel_before = headless_app()
        .expect("app")
        .borrow()
        .editor
        .state
        .selected_ids
        .clone();
    shell.borrow_mut().escape_or_deselect();
    assert!(!u4.get_preview_open());
    let sel_after = headless_app()
        .expect("app")
        .borrow()
        .editor
        .state
        .selected_ids
        .clone();
    assert_eq!(
        sel_before, sel_after,
        "Escape closes preview without deselecting"
    );

    // 4. Comments: generated guest author identity (two words, not "You") and reply count.
    shell.borrow_mut().choose_tool("COMMENT");
    shell.borrow_mut().canvas_pointer(
        PointerKind::Down,
        500.0,
        260.0,
        0,
        pairdraw_desktop::Modifiers::default(),
    );
    shell.borrow_mut().canvas_pointer(
        PointerKind::Up,
        500.0,
        260.0,
        0,
        pairdraw_desktop::Modifiers::default(),
    );
    u4.invoke_comment_submit_draft("Hello from pass 2".into());
    let author = u4.get_comment_card_author().to_string();
    assert_ne!(author, "You");
    assert_eq!(
        author.split_whitespace().count(),
        2,
        "expected guest name: {author}"
    );
    let tid = u4.get_comment_card_id();
    u4.invoke_comment_submit_reply(tid, "Reply one".into());
    assert_eq!(
        u4.get_comment_threads()
            .row_data(0)
            .expect("thread")
            .reply_count,
        1
    );

    // 5. Design check (Lint): tab switches cleanly and severity toggle works.
    shell.borrow_mut().choose_tool("SELECT");
    panels.invoke_choose_view("design".into());
    panels.invoke_choose_properties_tab("lint".into());
    assert_eq!(panels.get_properties_tab().as_str(), "lint");
    assert!(u4.get_lint_groups().row_count() > 0);
    u4.invoke_lint_toggle_severity("info".into());
    assert!(!u4.get_lint_show_info());
    u4.invoke_lint_toggle_severity("info".into());
    assert!(u4.get_lint_show_info());
}
