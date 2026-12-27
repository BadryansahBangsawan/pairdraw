//! End-to-end integration tests for slice U9 (Assets panel, component libraries, publish,
//! update review, instance update action, relink, drag-to-canvas, and undo).

use i_slint_backend_testing::AccessibleRole;
use pairdraw_desktop::{
    App, MainWindow, Modifiers, Panels, PointerKind, U9, headless_app, headless_shell,
    headless_window,
};
use scene_graph::scene::fields::PatchExt as _;
use slint::{ComponentHandle as _, Model as _};

fn find_role(window: &MainWindow, label: &str) -> Option<AccessibleRole> {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(window, label)
        .filter_map(|el| el.accessible_role())
        .find(|r| *r != AccessibleRole::None)
}

fn count_nodes_of_type(
    app: &std::rc::Rc<std::cell::RefCell<pairdraw_desktop::App>>,
    ty: &str,
) -> usize {
    app.borrow()
        .document
        .graph()
        .nodes()
        .filter(|n| n.type_.value().map(|t| t.as_str()) == Some(ty))
        .count()
}

fn enabled_binding(
    app: &std::rc::Rc<std::cell::RefCell<pairdraw_desktop::App>>,
    library_id: &str,
) -> Option<bool> {
    let app = app.borrow();
    app.editor
        .enabled_libraries(app.document.graph())
        .into_iter()
        .find(|b| String::from_utf16_lossy(&b.library_id.0) == library_id)
        .map(|b| b.enabled)
}

fn width_of(
    app: &std::rc::Rc<std::cell::RefCell<pairdraw_desktop::App>>,
    id: &scene_graph::types::JsString,
) -> f64 {
    app.borrow()
        .document
        .graph()
        .node(id)
        .and_then(|n| n.width.value().copied())
        .unwrap_or(0.0)
}

fn parent_of(
    app: &std::rc::Rc<std::cell::RefCell<pairdraw_desktop::App>>,
    id: &scene_graph::types::JsString,
) -> Option<scene_graph::types::JsString> {
    app.borrow()
        .document
        .graph()
        .node(id)
        .and_then(|n| n.parent_id.value().cloned().flatten())
}

fn selected(app: &std::rc::Rc<std::cell::RefCell<pairdraw_desktop::App>>) -> Vec<String> {
    app.borrow()
        .editor
        .state
        .selected_ids
        .iter()
        .map(|id| String::from_utf16_lossy(&id.0))
        .collect()
}

#[test]
fn u9_assets_panel_and_libraries_end_to_end() {
    let dir = std::env::temp_dir().join(format!("pairdraw-u9-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");

    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let app = headless_app().expect("app");
    let panels = window.global::<Panels>();
    let u9 = window.global::<U9>();

    // Use a fixed clock so published revisions are deterministic.
    shell
        .borrow()
        .u9
        .borrow_mut()
        .set_service_with_clock(app_libraries::store::Clock::fixed(
            "2026-06-01T00:00:00.000Z",
        ));

    // 1. Assets tab is enabled and exposes expected accessible roles/labels.
    // A window on screen has had its first frame, which tells the frame how wide it is.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    assert_eq!(find_role(&window, "Assets"), Some(AccessibleRole::Tab));
    panels.invoke_choose_view("assets".into());
    assert_eq!(panels.get_view().as_str(), "assets");
    assert_eq!(
        find_role(&window, "Search local components"),
        Some(AccessibleRole::TextInput)
    );
    assert_eq!(
        find_role(&window, "Manage libraries"),
        Some(AccessibleRole::Button)
    );

    // Empty state on a blank document with no enabled libraries.
    assert!(!u9.get_has_any_assets());
    assert_eq!(u9.get_asset_groups().row_count(), 0);

    // 2. ADR-003 / ADR-006: no dead Storage catalog switcher in desktop Library Manager.
    u9.invoke_open_libraries();
    assert!(u9.get_manager_open());
    assert_eq!(find_role(&window, "Storage"), None);

    // Built-in Pairdraw Basics library is listed and toggleable.
    let libs = u9.get_libraries();
    assert!(
        libs.iter()
            .any(|l| l.library_id.as_str() == "pairdraw-basics" && l.is_builtin),
        "expected Pairdraw Basics built-in library"
    );
    assert_eq!(enabled_binding(&app, "pairdraw-basics"), None);
    u9.invoke_toggle_library("pairdraw-basics".into());
    assert!(
        u9.get_libraries()
            .iter()
            .any(|l| l.library_id.as_str() == "pairdraw-basics" && l.enabled)
    );
    // Enabling writes the document's enabled-library binding (`service.enable`).
    assert_eq!(enabled_binding(&app, "pairdraw-basics"), Some(true));
    // Prefer library sets positive priority.
    u9.invoke_prefer_library("pairdraw-basics".into());
    assert!(
        u9.get_libraries()
            .iter()
            .any(|l| l.library_id.as_str() == "pairdraw-basics" && l.priority > 0)
    );

    // Escape closes Library Manager.
    assert!(shell.borrow_mut().escape_u9_overlay());
    assert!(!u9.get_manager_open());

    // Remote assets from Pairdraw Basics now appear in Assets panel.
    assert!(u9.get_has_any_assets());
    assert!(u9.get_asset_groups().row_count() >= 1);

    // One button over the components changes between the grid and the list, and says to which.
    let role = Some(AccessibleRole::Button);
    assert_eq!(find_role(&window, "List view"), role);
    assert_eq!(find_role(&window, "Grid view"), None);
    u9.invoke_set_view("list".into());
    assert_eq!(find_role(&window, "Grid view"), role);
    u9.invoke_set_view("grid".into());

    // Search with no match vs clear search.
    u9.invoke_query_edited("zzz-no-such-component".into());
    assert_eq!(u9.get_asset_groups().row_count(), 0);
    assert!(u9.get_has_any_assets());
    u9.invoke_clear_query();
    assert!(u9.get_asset_groups().row_count() >= 1);

    // Insert a remote built-in asset and undo.
    let first_remote_id = u9
        .get_asset_groups()
        .row_data(0)
        .expect("group")
        .items
        .row_data(0)
        .expect("item")
        .id
        .to_string();
    let inst_before = count_nodes_of_type(&app, "INSTANCE");
    u9.invoke_insert_asset(first_remote_id.clone().into());
    assert_eq!(count_nodes_of_type(&app, "INSTANCE"), inst_before + 1);
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(count_nodes_of_type(&app, "INSTANCE"), inst_before);

    // A library's component dropped on the canvas lands with its middle under the pointer, in one
    // step of undo; dropped beside the canvas it changes nothing.
    let inst_before_remote_drag = count_nodes_of_type(&app, "INSTANCE");
    let drop_remote = |x: f32, y: f32| {
        u9.invoke_drag_start(
            first_remote_id.clone().into(),
            "Remote".into(),
            100.0,
            200.0,
        );
        u9.invoke_drag_end(x, y);
    };
    drop_remote(window.get_canvas_x() - 20.0, window.get_canvas_y() + 100.0);
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_remote_drag
    );
    drop_remote(window.get_canvas_x() + 400.0, window.get_canvas_y() + 300.0);
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_remote_drag + 1
    );
    {
        let app = app.borrow();
        let selected = app.editor.state.selected_ids[0].clone();
        let node = app.document.graph().node(&selected).expect("instance");
        let middle = |at: f64, size: f64, pan: f64| (at + size / 2.0) * app.viewport.zoom + pan;
        let value = |number: Option<&f64>| number.copied().unwrap_or(0.0);
        let (width, height) = (value(node.width.value()), value(node.height.value()));
        let x = middle(value(node.x.value()), width, app.viewport.pan_x);
        let y = middle(value(node.y.value()), height, app.viewport.pan_y);
        assert!(
            (x - 400.0).abs() <= app.viewport.zoom && (y - 300.0).abs() <= app.viewport.zoom,
            "dropped at 400, 300, stands at {x}, {y}"
        );
    }
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_remote_drag
    );

    // Disable Pairdraw Basics and confirm remote assets leave.
    u9.invoke_toggle_library("pairdraw-basics".into());
    assert_eq!(enabled_binding(&app, "pairdraw-basics"), Some(false));
    assert!(
        !u9.get_libraries()
            .iter()
            .any(|l| l.library_id.as_str() == "pairdraw-basics" && l.enabled)
    );

    // 3. Create a local component, test grid/list toggle, details dialog, click-insert, and drag-insert.
    let comp_id = {
        let mut s = shell.borrow_mut();
        s.choose_tool("RECTANGLE");
        let mods = Modifiers::default();
        s.canvas_pointer(PointerKind::Down, 120.0, 120.0, 0, mods);
        s.canvas_pointer(PointerKind::Move, 260.0, 190.0, 0, mods);
        s.canvas_pointer(PointerKind::Up, 260.0, 190.0, 0, mods);
        s.choose_tool("SELECT");
        s.dispatch("selection.createComponent");
        let app_b = app.borrow();
        let cid = app_b.editor.state.selected_ids[0].clone();
        drop(app_b);
        let mut app_m = app.borrow_mut();
        let mut patch = scene_graph::types::NodePatch::default();
        patch.put(scene_graph::types::NodeField::Name(
            scene_graph::types::Slot::Value(scene_graph::types::JsString::from("Primary Button")),
        ));
        patch.put(scene_graph::types::NodeField::Symboldescription(
            scene_graph::types::Slot::Value(scene_graph::types::JsString::from(
                "Main action button",
            )),
        ));
        let _ = app_m.document.graph_mut().update_node(&cid, patch);
        app_m.dirty = true;
        cid
    };
    shell.borrow().refresh_panels(true);
    let comp_id_str = String::from_utf16_lossy(&comp_id.0);

    // Toggle to list view and back to grid.
    u9.invoke_set_view("list".into());
    assert_eq!(u9.get_asset_view().as_str(), "list");
    u9.invoke_set_view("grid".into());
    assert_eq!(u9.get_asset_view().as_str(), "grid");

    // Details dialog shows component metadata and preview.
    u9.invoke_open_details(comp_id_str.clone().into());
    assert!(u9.get_details_open());
    assert_eq!(u9.get_details_name().as_str(), "Primary Button");
    assert_eq!(u9.get_details_description().as_str(), "Main action button");
    assert!(u9.get_details_has_preview());
    u9.invoke_close_details();
    assert!(!u9.get_details_open());

    // Drag-to-canvas insertion creates an instance at drop coordinates, and undo removes it.
    let inst_before_drag = count_nodes_of_type(&app, "INSTANCE");
    u9.invoke_drag_start(
        comp_id_str.clone().into(),
        "Primary Button".into(),
        100.0,
        200.0,
    );
    assert!(u9.get_asset_dragging());
    u9.invoke_drag_move(520.0, 320.0);
    u9.invoke_drag_end(520.0, 320.0);
    assert!(!u9.get_asset_dragging());
    assert_eq!(count_nodes_of_type(&app, "INSTANCE"), inst_before_drag + 1);
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(count_nodes_of_type(&app, "INSTANCE"), inst_before_drag);

    // Details dialog "Insert instance" inserts at the canvas centre and closes; undo removes it.
    let inst_before_details = count_nodes_of_type(&app, "INSTANCE");
    u9.invoke_open_details(comp_id_str.clone().into());
    u9.invoke_insert_asset(u9.get_details_id());
    u9.invoke_close_details();
    assert!(!u9.get_details_open());
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_details + 1
    );
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(count_nodes_of_type(&app, "INSTANCE"), inst_before_details);

    // A drop onto a frame puts the instance inside it (`componentDropPlacement`); undo removes it.
    let frame_id = {
        let mut s = shell.borrow_mut();
        s.choose_tool("FRAME");
        let mods = Modifiers::default();
        s.canvas_pointer(PointerKind::Down, 600.0, 400.0, 0, mods);
        s.canvas_pointer(PointerKind::Move, 800.0, 600.0, 0, mods);
        s.canvas_pointer(PointerKind::Up, 800.0, 600.0, 0, mods);
        s.choose_tool("SELECT");
        app.borrow().editor.state.selected_ids[0].clone()
    };
    let inst_before_frame_drop = count_nodes_of_type(&app, "INSTANCE");
    u9.invoke_drag_start(
        comp_id_str.clone().into(),
        "Primary Button".into(),
        100.0,
        200.0,
    );
    u9.invoke_drag_end(window.get_canvas_x() + 700.0, window.get_canvas_y() + 500.0);
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_frame_drop + 1
    );
    let dropped = app.borrow().editor.state.selected_ids[0].clone();
    assert_eq!(parent_of(&app, &dropped), Some(frame_id.clone()));
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_frame_drop
    );
    // A drop outside the canvas inserts nothing.
    u9.invoke_drag_start(
        comp_id_str.clone().into(),
        "Primary Button".into(),
        100.0,
        200.0,
    );
    u9.invoke_drag_end(window.get_canvas_x() - 20.0, window.get_canvas_y() + 100.0);
    assert_eq!(
        count_nodes_of_type(&app, "INSTANCE"),
        inst_before_frame_drop
    );

    // "Go to main component" selects the component (`focusComponent`).
    {
        let mut app_m = app.borrow_mut();
        let pairdraw_desktop::App {
            document, editor, ..
        } = &mut *app_m;
        editor
            .select(document.graph(), &[], false)
            .expect("clear selection");
    }
    u9.invoke_focus_asset(comp_id_str.clone().into());
    assert_eq!(selected(&app), vec![comp_id_str.clone()]);

    // 4. Publish library v1, consume it, modify & republish v2, review, update, and undo!
    u9.invoke_open_publish();
    assert!(u9.get_publish_open());
    assert!(!u9.get_publish_existing());
    assert!(u9.get_publish_total_count() >= 1);
    u9.invoke_publish_id_edited("acme-ui".into());
    u9.invoke_publish_name_edited("Acme UI".into());
    u9.invoke_publish_description_edited("Initial release".into());
    let rev1 = shell
        .borrow_mut()
        .submit_publish()
        .expect("publish v1")
        .expect("rev1");
    assert!(!u9.get_publish_open());
    let rev1_id = rev1.revision_id();
    // Publishing writes the source publication into the document root.
    let publication = core_library::source_publication::read_source_library_publication(
        app.borrow().document.graph(),
    )
    .expect("source publication");
    let library_id_key: Vec<u16> = "libraryId".encode_utf16().collect();
    let published_id = match &publication {
        js_value::JsValue::Object(map) => map
            .iter()
            .find(|(k, _)| *k == library_id_key.as_slice())
            .and_then(|(_, v)| match v {
                js_value::JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            }),
        _ => None,
    };
    assert_eq!(published_id.as_deref(), Some("acme-ui"));

    // Consumer document in the same workspace (same library store) inserts v1 instance.
    let v1_instance_id = {
        let mut app_m = app.borrow_mut();
        let sh = shell.borrow();
        let mut st = sh.u9.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app_m;
        st.service
            .enable(editor, document.graph_mut(), "acme-ui", Some(&rev1_id))
            .expect("enable v1");
        let asset_key = rev1.asset_keys()[0].clone();
        let inserted = st
            .service
            .insert_component(
                editor,
                document.graph_mut(),
                &app_libraries::service::InsertComponentInput {
                    library_id: "acme-ui".to_owned(),
                    revision_id: Some(rev1_id.clone()),
                    asset_key,
                    x: Some(400.0),
                    y: Some(120.0),
                    ..Default::default()
                },
            )
            .expect("insert v1");
        scene_graph::types::JsString::from(inserted.id.as_str())
    };
    // Publish v2 directly into the same catalog with a modified width on the component.
    let rev2 = {
        let mut next_id = 0u64;
        let ids: scene_graph::scene::IdGen = std::rc::Rc::new(std::cell::RefCell::new(
            move |_: &scene_graph::scene::Graph| {
                next_id += 1;
                format!("src:{next_id}")
            },
        ));
        let mut src_graph = scene_graph::scene::Graph::new(ids).expect("src graph");
        let page = src_graph.get_pages(false)[0].clone();
        let mut patch = scene_graph::types::NodePatch::default();
        patch.put(scene_graph::types::NodeField::Name(
            scene_graph::types::Slot::Value(scene_graph::types::JsString::from("Primary Button")),
        ));
        patch.put(scene_graph::types::NodeField::Width(
            scene_graph::types::Slot::Value(220.0),
        ));
        patch.put(scene_graph::types::NodeField::Height(
            scene_graph::types::Slot::Value(60.0),
        ));
        let orig_key = app
            .borrow()
            .document
            .graph()
            .node(&comp_id)
            .and_then(|n| n.component_key.value().and_then(Option::as_ref))
            .cloned()
            .expect("comp key");
        patch.put(scene_graph::types::NodeField::Componentkey(
            scene_graph::types::Slot::Value(Some(orig_key)),
        ));
        let c2 = src_graph
            .create_node("COMPONENT", &page, &patch)
            .expect("c2");
        let sh = shell.borrow();
        let mut st = sh.u9.borrow_mut();
        st.service
            .publish(
                &mut src_graph,
                &app_libraries::service::PublishParams {
                    library_id: "acme-ui".to_owned(),
                    name: "Acme UI".to_owned(),
                    description: Some("Wider button".to_owned()),
                    previous_revision_id: Some(rev1_id.clone()),
                    asset_node_ids: Some(vec![String::from_utf16_lossy(&c2.0)]),
                    published_at: Some("2026-06-02T00:00:00.000Z".to_owned()),
                },
            )
            .expect("publish v2")
    };
    assert_ne!(rev1_id, rev2.revision_id());

    // Refresh detects the update!
    shell
        .borrow_mut()
        .refresh_u9_libraries()
        .expect("refresh updates");
    assert!(u9.get_update_count() >= 1);

    // Select the v1 instance -> InstanceUpdateAction becomes available.
    {
        let mut app_m = app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app_m;
        editor
            .select(
                document.graph(),
                std::slice::from_ref(&v1_instance_id),
                false,
            )
            .expect("select inst");
    }
    shell.borrow().refresh_panels(true);
    assert!(u9.get_instance_update_available());

    // Open review dialog from InstanceUpdateAction, check preview + Overlay mode + opacity slider.
    u9.invoke_instance_review_selected();
    assert!(u9.get_review_open());
    assert!(u9.get_review_has_current());
    assert!(u9.get_review_has_updated());
    u9.invoke_review_set_mode("overlay".into());
    assert_eq!(u9.get_review_mode().as_str(), "overlay");
    u9.invoke_review_set_opacity(75);
    assert_eq!(u9.get_review_opacity(), 75);
    // The review closes with its document: closing it later would move the one in front.
    shell.borrow_mut().dispatch("new");
    assert!(!u9.get_review_open());
    shell.borrow_mut().dispatch("previous-tab");
    shell.borrow().refresh_panels(true);
    u9.invoke_instance_review_selected();
    assert!(u9.get_review_open());

    // Apply update from review dialog -> instance width updates to 220.0; Undo reverts to 140.0!
    u9.invoke_review_update_instance();
    assert!(!u9.get_review_open());
    let width_after = app
        .borrow()
        .document
        .graph()
        .node(&v1_instance_id)
        .and_then(|n| n.width.value().copied())
        .unwrap_or(0.0);
    assert_eq!(width_after, 220.0);
    shell.borrow_mut().dispatch("edit.undo");
    let width_undone = app
        .borrow()
        .document
        .graph()
        .node(&v1_instance_id)
        .and_then(|n| n.width.value().copied())
        .unwrap_or(0.0);
    assert_eq!(width_undone, 140.0);

    // 5. Redo -> Apply update via Library Manager Updates tab (and verify undo label).
    let width_v1_again = app
        .borrow()
        .document
        .graph()
        .node(&v1_instance_id)
        .and_then(|n| n.width.value().copied())
        .unwrap_or(0.0);
    assert_eq!(width_v1_again, 140.0);
    u9.invoke_open_libraries();
    assert!(u9.get_manager_open());
    u9.invoke_set_manager_section("updates".into());
    assert!(u9.get_visible_update_count() >= 1);
    u9.invoke_update_all_assets();
    assert_eq!(
        app.borrow()
            .document
            .graph()
            .node(&v1_instance_id)
            .and_then(|n| n.width.value().copied())
            .unwrap_or(0.0),
        220.0
    );
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(
        app.borrow()
            .document
            .graph()
            .node(&v1_instance_id)
            .and_then(|n| n.width.value().copied())
            .unwrap_or(0.0),
        140.0
    );
    // One group's "Update" button (`updateAsset`) updates its instances; undo reverts.
    u9.invoke_close_manager();
    u9.invoke_open_libraries();
    u9.invoke_set_manager_section("updates".into());
    let group = u9.get_update_groups().row_data(0).expect("update group");
    u9.invoke_update_asset_group(group.library_id.clone(), group.asset_key.clone());
    assert_eq!(width_of(&app, &v1_instance_id), 220.0);
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(width_of(&app, &v1_instance_id), 140.0);
    u9.invoke_close_manager();

    // InstanceUpdateAction "Update selected instance" updates the selection; undo reverts.
    {
        let mut app_m = app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app_m;
        editor
            .select(
                document.graph(),
                std::slice::from_ref(&v1_instance_id),
                false,
            )
            .expect("select inst");
    }
    shell.borrow().refresh_panels(true);
    assert!(u9.get_instance_update_available());
    u9.invoke_instance_update_selected();
    assert_eq!(width_of(&app, &v1_instance_id), 220.0);
    shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(width_of(&app, &v1_instance_id), 140.0);

    // 6. Missing library detection + relink flow (+ undo).
    {
        let mut app_m = app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app_m;
        editor.set_enabled_library(
            document.graph_mut(),
            &core_editor::libraries::EnabledLibraryBinding {
                library_id: scene_graph::types::JsString::from("missing-lib"),
                revision_id: scene_graph::types::JsString::from("rev-missing"),
                enabled: true,
            },
        );
    }
    shell
        .borrow_mut()
        .refresh_u9_libraries()
        .expect("refresh missing");
    assert!(
        u9.get_missing_libraries()
            .iter()
            .any(|m| m.library_id.as_str() == "missing-lib"),
        "expected missing-lib warning row"
    );
    u9.invoke_open_relink_menu("missing-lib".into(), 300.0, 200.0);
    assert!(u9.get_relink_menu_open());
    let acme_idx = u9
        .get_relink_target_names()
        .iter()
        .position(|n| n.as_str() == "Acme UI")
        .expect("Acme UI relink target") as i32;
    u9.invoke_relink_pick(acme_idx);
    assert!(
        !u9.get_missing_libraries()
            .iter()
            .any(|m| m.library_id.as_str() == "missing-lib"),
        "missing-lib should be gone after relinking to Acme UI"
    );
    // The relink is one undoable step (`relinkMissingLibrary`).
    shell.borrow_mut().dispatch("edit.undo");
    shell
        .borrow_mut()
        .refresh_u9_libraries()
        .expect("refresh after undo");
    assert!(
        u9.get_missing_libraries()
            .iter()
            .any(|m| m.library_id.as_str() == "missing-lib"),
        "undo brings the missing-lib binding back"
    );

    // Clean up temp folder.
    let _ = std::fs::remove_dir_all(&dir);

    library_button_counts_updates_when_the_panel_refreshes();
}

/// `useLibraryEntry.ts`: a document opened while the Assets view shows mounts its panel before the
/// file is read, so the button keeps "Manage libraries" until the manager has refreshed. Coming
/// back to the Assets view mounts the panel again, on the read document. Runs at the end of the test
/// above, since Slint keeps one platform thread for the binary.
fn library_button_counts_updates_when_the_panel_refreshes() {
    use app_libraries::service::PublishParams;
    let dir = std::env::temp_dir().join(format!("pairdraw-u9-entry-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let source = dir.join("source.pen");
    std::fs::write(&source, r#"{"version":"2.8","children":[]}"#).expect("write");
    let storage = || {
        let mut out = pairdraw_desktop::storage::LocalStorage::memory();
        if let Some(shell) = headless_shell() {
            let shell = shell.borrow();
            let workspace = shell.workspace.borrow();
            for key in workspace.storage.keys() {
                if let Some(value) = workspace.storage.get(&key) {
                    out.set(&key, &value);
                }
            }
        }
        out
    };
    let open = |path: &std::path::Path| {
        pairdraw_desktop::open_headless_session(
            Some(&path.to_string_lossy()),
            1280.0,
            800.0,
            ui_theme::theme::AppTheme::Dark,
            storage(),
        )
        .expect("open");
        // Its first frame, which tells the frame how wide the window is.
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    };
    let button = |label: &str| {
        let window = headless_window().expect("window");
        find_role(&window, label) == Some(AccessibleRole::Button)
    };
    let publish = |name: &str, previous: Option<String>| {
        let shell = headless_shell().expect("shell");
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        let id = editor.state.selected_ids[0].clone();
        let shell = shell.borrow();
        let mut u9 = shell.u9.borrow_mut();
        u9.service
            .publish(
                document.graph_mut(),
                &PublishParams {
                    library_id: "entry-ui".to_owned(),
                    name: "Entry UI".to_owned(),
                    description: Some(name.to_owned()),
                    previous_revision_id: previous,
                    asset_node_ids: Some(vec![String::from_utf16_lossy(&id.0)]),
                    published_at: Some("2026-06-01T00:00:00.000Z".to_owned()),
                },
            )
            .expect("publish")
            .revision_id()
    };

    // A document that uses revision 1 of a library, which then gets a revision 2.
    open(&source);
    let shell = headless_shell().expect("shell");
    {
        let mut shell = shell.borrow_mut();
        let none = Modifiers::default();
        shell.choose_tool("RECTANGLE");
        shell.canvas_pointer(PointerKind::Down, 500.0, 200.0, 0, none);
        shell.canvas_pointer(PointerKind::Move, 600.0, 260.0, 0, none);
        shell.canvas_pointer(PointerKind::Up, 600.0, 260.0, 0, none);
        shell.choose_tool("SELECT");
        assert!(shell.dispatch("selection.createComponent"));
    }
    let first = publish("one", None);
    let consumer = dir.join("consumer.pen");
    {
        let app = headless_app().expect("app");
        let mut app = app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        let shell = shell.borrow();
        let mut u9 = shell.u9.borrow_mut();
        u9.service
            .refresh(editor, document.graph_mut())
            .expect("refresh");
        u9.service
            .enable(editor, document.graph_mut(), "entry-ui", None)
            .expect("enable");
        let (bytes, _) =
            core_editor::e9::write_document_bytes(document.graph_mut(), "pen", None).expect("pen");
        std::fs::write(&consumer, bytes).expect("consumer");
        let id = editor.state.selected_ids[0].clone();
        editor
            .update_node_with_undo(
                document.graph_mut(),
                &id,
                &scene_graph::types::NodePatch(vec![scene_graph::types::NodeField::Width(
                    scene_graph::types::Slot::Value(222.0),
                )]),
                "Resize".into(),
            )
            .expect("resize");
    }
    let second = publish("two", Some(first.clone()));
    assert_ne!(first, second);

    // The next document opens under the Assets view.
    let choose = |view: &str| {
        headless_window()
            .expect("window")
            .global::<Panels>()
            .invoke_choose_view(view.into());
    };
    choose("assets");
    open(&consumer);
    choose("assets");
    assert!(button("Manage libraries"));
    assert!(!button("Review library updates"));
    let window = headless_window().expect("window");
    let u9 = window.global::<U9>();
    u9.invoke_open_libraries();
    assert_eq!(u9.get_manager_section(), "browse");
    assert!(
        headless_shell()
            .expect("shell")
            .borrow_mut()
            .escape_or_deselect()
    );
    assert!(!u9.get_manager_open());
    assert!(button("Review library updates"));
    assert!(!button("Manage libraries"));

    // Opened under another view, the panel mounts on the read document and counts at once.
    choose("layers");
    open(&consumer);
    choose("assets");
    assert!(button("Review library updates"));

    let _ = std::fs::remove_dir_all(&dir);
}
