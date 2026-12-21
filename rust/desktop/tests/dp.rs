//! Integration tests for lane DP (Design panel parity across every selection kind).
//! Covers each section family and verifies edits reach the document graph (and undo).

use i_slint_backend_testing::AccessibleRole;
use pairdraw_desktop::{
    Modifiers, Panels, PointerKind, U4, headless_app, headless_shell, headless_window,
};
use scene_graph::types::{
    ConstraintType, Effect, JsString, LayoutDirection, LayoutWrap, MaskType,
    SceneNodeStrokeAlign as StrokeAlign, SceneNodeTextTruncation as TextTruncation, StrokeCap,
    StrokeJoin, TextAlignVertical, TextCase, TextDecoration, TextDirection,
};
use slint::{ComponentHandle as _, Model as _};

fn drag_tool(
    shell: &std::rc::Rc<std::cell::RefCell<pairdraw_desktop::shell::Shell>>,
    tool: &str,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) {
    let mut s = shell.borrow_mut();
    s.choose_tool(tool);
    let mods = Modifiers::default();
    s.canvas_pointer(PointerKind::Down, x0, y0, 0, mods);
    s.canvas_pointer(PointerKind::Move, x1, y1, 0, mods);
    s.canvas_pointer(PointerKind::Up, x1, y1, 0, mods);
    s.choose_tool("SELECT");
}

fn find_role(window: &pairdraw_desktop::MainWindow, label: &str) -> Option<AccessibleRole> {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(window, label)
        .filter_map(|el| el.accessible_role())
        .find(|r| *r != AccessibleRole::None)
}

#[test]
fn lane_dp_design_panel_sections_end_to_end() {
    let dir = std::env::temp_dir().join(format!("pairdraw-dp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");

    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let app = headless_app().expect("app");
    let panels = window.global::<Panels>();
    let u4 = window.global::<U4>();

    panels.invoke_choose_view("design".into());

    // 1. Empty state: Document compression reaches root plugin data (and undo).
    assert_eq!(panels.get_design_mode(), 0);
    assert_eq!(panels.get_doc_compression().as_str(), "Fast");
    panels.invoke_open_menu("doc-compression".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(2); // Smallest
    assert_eq!(panels.get_doc_compression().as_str(), "Smallest");
    {
        let a = app.borrow();
        let g = a.document.graph();
        let entries = g
            .node(g.root_id())
            .and_then(|n| n.plugin_data.value())
            .map(Vec::as_slice);
        let got = scene_graph::scene::plugin_data::read_plugin_data(
            entries,
            &scene_graph::scene::plugin_data::fields::FIG_COMPRESSION,
        );
        assert!(
            matches!(got, Some(js_value::JsValue::String(s)) if String::from_utf16_lossy(&s) == "smallest")
        );
    }
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(panels.get_doc_compression().as_str(), "Fast");

    // 2. Frame preset + freeform frame shows Flow and Clip content.
    drag_tool(&shell, "FRAME", 100.0, 100.0, 340.0, 300.0);
    let frame_id = app.borrow().editor.state.selected_ids[0].clone();
    assert!(
        panels.get_show_frame_preset(),
        "frame must show Frame preset"
    );
    assert!(panels.get_show_flow(), "freeform frame must show Flow");
    assert!(
        panels.get_show_clip(),
        "freeform frame must show Clip content"
    );
    assert_eq!(panels.get_frame_preset().as_str(), "Custom");
    panels.invoke_open_menu("frame-preset".into(), 0.0, 0.0, 180.0);
    let preset_idx = (0..panels.get_menu_items().row_count())
        .find(|&i| {
            panels
                .get_menu_items()
                .row_data(i)
                .is_some_and(|s| s.starts_with("iPhone 16 ("))
        })
        .expect("iPhone 16 preset");
    panels.invoke_menu_pick(preset_idx as i32);
    {
        let a = app.borrow();
        let f = a.document.graph().node(&frame_id).expect("frame");
        assert_eq!(f.width.value().copied(), Some(393.0));
        assert_eq!(f.height.value().copied(), Some(852.0));
    }
    shell.borrow_mut().dispatch("edit.undo");
    {
        let a = app.borrow();
        let f = a.document.graph().node(&frame_id).expect("frame");
        assert_eq!(f.width.value().copied(), Some(240.0));
    }

    // 3. Size limits (add Min W, edit, remove).
    panels.invoke_open_menu("size-limit-add".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(0); // minWidth
    assert!(panels.get_has_min_w());
    panels.invoke_field("min-w".into(), "120".into());
    assert_eq!(
        app.borrow()
            .document
            .graph()
            .node(&frame_id)
            .expect("frame")
            .min_width
            .value()
            .and_then(|o| *o),
        Some(120.0)
    );
    panels.invoke_open_menu("size-limit-menu:minWidth".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(1); // Remove
    assert!(!panels.get_has_min_w());

    // 4. Child inside freeform frame -> Constraints.
    drag_tool(&shell, "RECTANGLE", 140.0, 140.0, 220.0, 200.0);
    let child_id = app.borrow().editor.state.selected_ids[0].clone();
    assert!(
        panels.get_show_constraints(),
        "child of freeform frame must show Constraints"
    );
    panels.invoke_open_menu("constraint-h".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(3); // Stretch
    panels.invoke_open_menu("constraint-v".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(1); // Center
    {
        let a = app.borrow();
        let c = a.document.graph().node(&child_id).expect("child");
        assert_eq!(
            c.horizontal_constraint.value().copied(),
            Some(ConstraintType::Stretch)
        );
        assert_eq!(
            c.vertical_constraint.value().copied(),
            Some(ConstraintType::Center)
        );
    }

    // 5. Auto layout flex: flow, wrap, direction, 3x3 align, individual padding, strokes-in-layout.
    {
        let mut a = app.borrow_mut();
        a.editor.set_selected_ids(vec![frame_id.clone()]);
    }
    shell.borrow_mut().refresh_panels(true);
    panels.invoke_action("flow:1".into()); // Vertical
    assert!(panels.get_is_flex_layout());
    panels.invoke_action("al-wrap".into());
    panels.invoke_open_menu("layout-dir".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(2); // RTL
    panels.invoke_action("al-align:4".into());
    panels.invoke_action("individual-padding".into());
    assert!(panels.get_individual_padding());
    panels.invoke_field("pad-t".into(), "8".into());
    panels.invoke_field("pad-r".into(), "16".into());
    panels.invoke_field("pad-b".into(), "12".into());
    panels.invoke_field("pad-l".into(), "20".into());
    panels.invoke_action("strokes-in-layout".into());
    panels.invoke_action("first-on-top".into());
    {
        let a = app.borrow();
        let f = a.document.graph().node(&frame_id).expect("frame");
        assert_eq!(f.layout_wrap.value().copied(), Some(LayoutWrap::Wrap));
        assert_eq!(
            f.layout_direction.value().copied(),
            Some(LayoutDirection::Rtl)
        );
        assert_eq!(f.padding_top.value().copied(), Some(8.0));
        assert_eq!(f.padding_right.value().copied(), Some(16.0));
        assert_eq!(f.padding_bottom.value().copied(), Some(12.0));
        assert_eq!(f.padding_left.value().copied(), Some(20.0));
        assert_eq!(f.strokes_included_in_layout.value().copied(), Some(true));
        assert_eq!(f.item_reverse_z_index.value().copied(), Some(true));
    }

    // 6. Auto layout grid: tracks add/edit/remove + gaps.
    panels.invoke_action("flow:3".into()); // Grid
    assert!(panels.get_is_grid_layout());
    let col_count_before = panels.get_grid_cols().row_count();
    panels.invoke_action("grid-track-add:col".into());
    assert_eq!(panels.get_grid_cols().row_count(), col_count_before + 1);
    panels.invoke_field("grid-col-gap".into(), "12".into());
    assert_eq!(
        app.borrow()
            .document
            .graph()
            .node(&frame_id)
            .expect("frame")
            .grid_column_gap
            .value()
            .copied(),
        Some(12.0)
    );
    panels.invoke_action(format!("grid-track-remove:col:{col_count_before}").into());
    assert_eq!(panels.get_grid_cols().row_count(), col_count_before);

    // 7. Selection colors on frame containing colored child.
    assert!(
        panels.get_show_selection_colors(),
        "frame with child fill must show Selection colors"
    );
    panels.invoke_field("sel-color-hex:0".into(), "11AA22".into());
    {
        let a = app.borrow();
        let c = a.document.graph().node(&child_id).expect("child");
        let fill = &c.fills.value().expect("fills")[0];
        assert!((fill.color.r - 0x11 as f64 / 255.0).abs() < 0.01);
        assert!((fill.color.g - 0xAA as f64 / 255.0).abs() < 0.01);
    }

    // 8. Fill style create & detach.
    panels.invoke_action("style-create-start:fill".into());
    panels.invoke_field("style-create-name".into(), "Surface Base".into());
    assert!(panels.get_fill_style_has());
    assert_eq!(panels.get_fill_style_label().as_str(), "Surface Base");
    panels.invoke_open_menu("style:fill".into(), 0.0, 0.0, 140.0);
    panels.invoke_menu_pick(0); // None
    assert!(!panels.get_fill_style_has());

    // 9. Stroke align, independent sides, dash/cap/join/miter.
    panels.invoke_action("stroke-add".into());
    panels.invoke_open_menu("stroke-align".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(0); // Inside
    panels.invoke_action("stroke-sides-toggle".into());
    panels.invoke_field("stroke-top".into(), "3".into());
    panels.invoke_action("stroke-settings-toggle".into());
    panels.invoke_field("stroke-dash".into(), "6".into());
    panels.invoke_field("stroke-gap".into(), "4".into());
    panels.invoke_open_menu("stroke-cap".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(1); // Round
    panels.invoke_open_menu("stroke-join".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(1); // Bevel
    panels.invoke_field("stroke-miter".into(), "8".into());
    {
        let a = app.borrow();
        let f = a.document.graph().node(&frame_id).expect("frame");
        assert_eq!(f.stroke_align.value().copied(), Some(StrokeAlign::Inside));
        assert_eq!(f.border_top_weight.value().copied(), Some(3.0));
        assert_eq!(
            f.dash_pattern.value().map(Vec::as_slice),
            Some(&[6.0, 4.0][..])
        );
        assert_eq!(f.stroke_cap.value().copied(), Some(StrokeCap::Round));
        assert_eq!(f.stroke_join.value().copied(), Some(StrokeJoin::Bevel));
        assert_eq!(f.stroke_miter_limit.value().copied(), Some(8.0));
    }

    // 10. Effects expand & edit shadow fields.
    panels.invoke_action("effect-add".into());
    panels.invoke_action("effect-expand:0".into());
    assert!(panels.get_effects().row_data(0).expect("eff").expanded);
    panels.invoke_field("eff-x:0".into(), "5".into());
    panels.invoke_field("eff-radius:0".into(), "10".into());
    panels.invoke_field("eff-opacity:0".into(), "50".into());
    {
        let a = app.borrow();
        let f = a.document.graph().node(&frame_id).expect("frame");
        let Effect::ShadowEffect(s) = &f.effects.value().expect("eff")[0] else {
            panic!("expected shadow effect");
        };
        assert_eq!(s.offset.x, 5.0);
        assert_eq!(s.radius, 10.0);
        assert!((s.color.a - 0.5).abs() < 0.01);
    }

    // 11. Mask section.
    panels.invoke_action("mask".into());
    assert!(panels.get_show_mask());
    panels.invoke_open_menu("mask-type".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(2); // Luminance
    assert_eq!(
        app.borrow()
            .document
            .graph()
            .node(&frame_id)
            .expect("frame")
            .mask_type
            .value()
            .copied(),
        Some(MaskType::Luminance)
    );
    panels.invoke_action("mask".into()); // toggle back off

    // 12. Ellipse arc controls.
    drag_tool(&shell, "ELLIPSE", 520.0, 100.0, 620.0, 200.0);
    let ellipse_id = app.borrow().editor.state.selected_ids[0].clone();
    assert!(panels.get_show_arc());
    panels.invoke_field("arc-start".into(), "45".into());
    panels.invoke_field("arc-ratio".into(), "50".into());
    {
        let a = app.borrow();
        let e = a.document.graph().node(&ellipse_id).expect("ellipse");
        let arc = e.arc_data.value().and_then(|o| o.as_ref()).expect("arc");
        assert!((arc.starting_angle.to_degrees() - 45.0).abs() < 0.1);
        assert!((arc.inner_radius - 0.5).abs() < 0.01);
    }

    // 13. Star point count & inner ratio.
    drag_tool(&shell, "STAR", 660.0, 100.0, 760.0, 200.0);
    let star_id = app.borrow().editor.state.selected_ids[0].clone();
    assert!(panels.get_show_point_count());
    assert!(panels.get_show_star_ratio());
    panels.invoke_field("point-count".into(), "7".into());
    panels.invoke_field("star-ratio".into(), "45".into());
    {
        let a = app.borrow();
        let s = a.document.graph().node(&star_id).expect("star");
        assert_eq!(s.point_count.value().copied(), Some(7.0));
        assert!((s.star_inner_radius.value().copied().unwrap_or(0.0) - 0.45).abs() < 0.01);
    }

    // 14. Typography extras.
    {
        let mut s = shell.borrow_mut();
        s.choose_tool("TEXT");
        s.canvas_pointer(PointerKind::Down, 520.0, 260.0, 0, Modifiers::default());
        s.canvas_pointer(PointerKind::Up, 520.0, 260.0, 0, Modifiers::default());
        s.choose_tool("SELECT");
    }
    let text_id = app.borrow().editor.state.selected_ids[0].clone();
    assert!(panels.get_show_text_content());
    panels.invoke_field("text-content".into(), "Hello DP".into());
    panels.invoke_open_menu("text-direction".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(2); // RTL
    panels.invoke_action("text-valign:1".into());
    panels.invoke_action("text-bold".into());
    panels.invoke_action("text-italic".into());
    panels.invoke_action("text-underline".into());
    panels.invoke_open_menu("text-case".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(1); // Uppercase
    panels.invoke_open_menu("text-truncation".into(), 0.0, 0.0, 120.0);
    panels.invoke_menu_pick(1); // Ending ellipsis
    panels.invoke_field("text-max-lines".into(), "2".into());
    panels.invoke_field("text-paragraph-spacing".into(), "14".into());
    panels.invoke_action("text-hanging-list".into());
    {
        let a = app.borrow();
        let t = a.document.graph().node(&text_id).expect("text");
        assert_eq!(
            t.text.value().map(JsString::spelled).as_deref(),
            Some("Hello DP")
        );
        assert_eq!(t.text_direction.value().copied(), Some(TextDirection::Rtl));
        assert_eq!(
            t.text_align_vertical.value().copied(),
            Some(TextAlignVertical::Center)
        );
        assert_eq!(t.font_weight.value().copied(), Some(700.0));
        assert_eq!(t.italic.value().copied(), Some(true));
        assert_eq!(
            t.text_decoration.value().copied(),
            Some(TextDecoration::Underline)
        );
        assert_eq!(t.text_case.value().copied(), Some(TextCase::Upper));
        assert_eq!(
            t.text_truncation.value().copied(),
            Some(TextTruncation::Ending)
        );
        assert_eq!(t.max_lines.value().and_then(|o| *o), Some(2.0));
        assert_eq!(t.paragraph_spacing.value().copied(), Some(14.0));
        assert_eq!(t.hanging_list.value().copied(), Some(true));
    }

    // 15. Numeric variable binding on opacity.
    {
        let mut a = app.borrow_mut();
        let g = a.document.graph_mut();
        let col_id = g.create_collection(JsString::from("Tokens")).expect("col");
        let mode_id = g
            .vars()
            .collections()
            .get(&col_id)
            .expect("col")
            .default_mode_id
            .clone();
        let _ = g
            .create_variable(
                JsString::from("dim-opacity"),
                scene_graph::scene::variables::VarType::Float,
                col_id,
                Some(scene_graph::scene::variables::VarValue::Num(0.6)),
            )
            .expect("var");
        let _ = mode_id;
        a.editor.set_selected_ids(vec![star_id.clone()]);
    }
    shell.borrow_mut().refresh_panels(true);
    u4.invoke_var_bind_open_for("num:opacity".into(), 200.0);
    assert!(u4.get_var_bind_open());
    assert_eq!(u4.get_var_bind_options().row_count(), 1);
    let vid = u4.get_var_bind_options().row_data(0).expect("opt").id;
    u4.invoke_var_bind_select(vid);
    assert!(panels.get_bound_opacity());

    // 16. Multi-selection spacing + boolean ops button.
    {
        let mut a = app.borrow_mut();
        a.editor
            .set_selected_ids(vec![ellipse_id.clone(), star_id.clone()]);
    }
    shell.borrow_mut().refresh_panels(true);
    assert!(panels.get_show_bool_ops());
    assert_eq!(
        find_role(&window, "Boolean operations"),
        Some(AccessibleRole::Button)
    );
    assert!(panels.get_sel_show_spacing());
    panels.invoke_field("sel-spacing".into(), "48".into());

    let _ = std::fs::remove_dir_all(&dir);
}
