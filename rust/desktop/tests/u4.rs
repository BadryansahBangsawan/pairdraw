//! Integration tests covering slice U4 pass 2 behaviors:
//! - Variables Inspector (CSS name, scopes, description), type filter, and live Stylesheet CSS.
//! - Component panel Documentation (link validation), Annotations, Properties, and Behaviour.
//! - Prototype Overflow scrolling, scroll behavior, and leaving play with Escape.
//! - Comments generated guest author identity, card order, and reply count.
//! - Design check (Lint) tab switching and severity filtering.

use pairdraw_desktop::{
    Panels, PointerKind, Proto, U4, Vars, headless_app, headless_shell, headless_window,
};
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
    let vars = window.global::<Vars>();
    assert!(vars.get_open());
    vars.invoke_action("add-collection".into(), "".into());
    assert_eq!(
        vars.get_inspector().as_str(),
        "collection",
        "collection inspector shows when no variable selected"
    );
    vars.invoke_action("add-mode".into(), "".into());
    assert_eq!(
        vars.get_modes()
            .row_data(1)
            .expect("mode 2")
            .condition
            .as_str(),
        "[data-new-collection=\"mode-2\"]"
    );
    vars.invoke_action("create".into(), "COLOR".into());
    assert_eq!(
        vars.get_inspector().as_str(),
        "token",
        "created variable auto-selected for Inspector"
    );
    let vid = vars.get_selected_id();
    assert!(!vid.is_empty());
    vars.invoke_field_edited("token-name".into(), "brand-primary".into());
    vars.invoke_field_accept("token-name".into(), "brand-primary".into());
    // Regression guard: TS derives `--color-brand-primary` for COLOR variables (not `--brand-primary`).
    let row = || {
        vars.get_rows()
            .iter()
            .find(|row| !row.heading)
            .expect("row")
    };
    assert_eq!(row().css_name.as_str(), "color-brand-primary");
    assert_eq!(
        vars.get_token_css_placeholder().as_str(),
        "color-brand-primary"
    );
    let labels: Vec<_> = vars.get_values().iter().map(|value| value.label).collect();
    assert_eq!(labels, ["Mode 1", "Mode 2"]);
    vars.invoke_field_edited("css-name".into(), "--brand-accent".into());
    vars.invoke_field_accept("css-name".into(), "--brand-accent".into());
    assert_eq!(row().css_name.as_str(), "brand-accent");
    vars.invoke_action("scope".into(), "ALL_FILLS".into());
    assert!(
        vars.get_scopes()
            .iter()
            .any(|s| s.id == "ALL_FILLS" && s.checked)
    );
    vars.invoke_field_edited("description".into(), "Main CTA color".into());
    vars.invoke_field_accept("description".into(), "Main CTA color".into());
    assert_eq!(vars.get_token_description().as_str(), "Main CTA color");
    let css = vars.get_stylesheet();
    assert!(css.contains("--"), "stylesheet CSS emitted: {css}");
    let rows = || vars.get_rows().iter().filter(|row| !row.heading).count();
    vars.invoke_open_menu("types".into(), "".into(), 0.0, 0.0, 0.0, true);
    vars.invoke_menu_pick("FLOAT".into());
    assert_eq!(rows(), 0);
    vars.invoke_menu_pick("FLOAT".into());
    assert_eq!(rows(), 1);
    vars.invoke_menu_close();
    vars.invoke_action("close".into(), "".into());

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

    // 3. Prototype: overflow scrolling, and Escape leaves play with the selection as it was.
    drag("FRAME", 420.0, 200.0, 620.0, 360.0);
    let overflow = || {
        window
            .global::<Proto>()
            .get_rows()
            .iter()
            .find(|row| row.id == "proto-overflow:0")
            .map(|row| row.value.to_string())
    };
    assert_eq!(overflow().as_deref(), Some("No scrolling"));
    panels.invoke_open_menu("proto-overflow:0".into(), 100.0, 400.0, 140.0);
    panels.invoke_menu_pick(1); // Vertical
    assert_eq!(overflow().as_deref(), Some("Vertical"));
    window.global::<Proto>().invoke_play();
    assert!(window.global::<Proto>().get_previewing());
    let sel_before = headless_app()
        .expect("app")
        .borrow()
        .editor
        .state
        .selected_ids
        .clone();
    shell.borrow_mut().escape_or_deselect();
    assert!(!window.global::<Proto>().get_previewing());
    let sel_after = headless_app()
        .expect("app")
        .borrow()
        .editor
        .state
        .selected_ids
        .clone();
    assert_eq!(
        sel_before, sel_after,
        "Escape leaves the preview without deselecting"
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
