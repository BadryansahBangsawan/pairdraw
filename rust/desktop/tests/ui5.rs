//! Slice UI5: Find layers (`FindLayersDialog.vue`), the text link editor (`TextLinkEditor.vue`),
//! the rename dialog for several layers (`RenameSelectionDialog.vue`) and the way back from Toggle
//! UI (`WorkspacePill.vue`), each edit with undo.

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::{
    App, ContextMenuUi, MainWindow, Modifiers, Panels, PointerKind, SH, UI5, headless_app,
    headless_shell, headless_window,
};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, Slot, TextDecoration};
use slint::{ComponentHandle as _, Model as _};

fn find(window: &MainWindow, label: &str, role: AccessibleRole) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(window, label)
        .find(|el| el.accessible_role() == Some(role))
}

fn press(window: &MainWindow, label: &str, role: AccessibleRole) {
    find(window, label, role)
        .unwrap_or_else(|| {
            let known: Vec<String> = i_slint_backend_testing::ElementRoot::root_element(window)
                .query_descendants()
                .find_all()
                .iter()
                .filter(|el| el.accessible_role() == Some(role))
                .filter_map(|el| el.accessible_label().map(Into::into))
                .collect();
            panic!("no {role:?} named {label} in {known:?}")
        })
        .invoke_accessible_default_action();
}

fn create(app: &mut App, kind: &str, name: &str, at: (f64, f64), parent: &JsString) -> JsString {
    let mut fields = vec![
        NodeField::Name(Slot::Value(JsString::from(name))),
        NodeField::X(Slot::Value(at.0)),
        NodeField::Y(Slot::Value(at.1)),
        NodeField::Width(Slot::Value(200.0)),
        NodeField::Height(Slot::Value(40.0)),
    ];
    if kind == "TEXT" {
        fields.push(NodeField::Text(Slot::Value(JsString::from(
            "Read the docs",
        ))));
    }
    app.document
        .graph_mut()
        .create_node(kind, parent, &NodePatch(fields))
        .expect("node")
}

fn name(app: &App, id: &JsString) -> String {
    app.document
        .graph()
        .node(id)
        .and_then(|node| node.name.value())
        .map(JsString::spelled)
        .unwrap_or_default()
}

/// The linked stretches of a text: start, length, address, underlined.
fn links(app: &App, id: &JsString) -> Vec<(f64, f64, String, bool)> {
    let node = app.document.graph().node(id).expect("text");
    node.style_runs
        .value()
        .into_iter()
        .flatten()
        .filter_map(|run| {
            let Field::Value(Some(link)) = &run.style.hyperlink else {
                return None;
            };
            let underlined = run.style.text_decoration.value() == Some(&TextDecoration::Underline);
            Some((run.start, run.length, link.value.spelled(), underlined))
        })
        .collect()
}

fn link(start: f64, length: f64, address: &str) -> (f64, f64, String, bool) {
    (start, length, address.to_owned(), true)
}

#[test]
fn find_layers_links_rename_and_show_ui() {
    let dir = std::env::temp_dir().join(format!("pairdraw-ui5-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 2400.0).expect("open");
    let window = headless_window().expect("window");
    let shell = headless_shell().expect("shell");
    let app = headless_app().expect("app");
    let ui = window.global::<UI5>();
    let run = |id: &str| shell.borrow_mut().dispatch(id);
    let page = app.borrow().page_id.clone();
    let (nested, card, text) = {
        let app = &mut *app.borrow_mut();
        let header = create(app, "FRAME", "Header", (80.0, 80.0), &page);
        let nested = create(app, "TEXT", "Card title", (5000.0, 10.0), &header);
        let card = create(app, "RECTANGLE", "Card", (80.0, 240.0), &page);
        let text = create(app, "TEXT", "Docs", (300.0, 300.0), &page);
        (nested, card, text)
    };
    let select = |ids: Vec<JsString>| {
        app.borrow_mut().editor.set_selected_ids(ids);
        shell.borrow_mut().refresh_panels(true);
    };
    let rows = || -> Vec<(String, String)> {
        window
            .get_palette_rows()
            .iter()
            .map(|row| (row.label.to_string(), row.description.to_string()))
            .collect()
    };
    let owned = |rows: &[(&str, &str)]| -> Vec<(String, String)> {
        rows.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    };

    // -- Find layers: top-level layers front first, nested ones only once searched.
    assert!(run("find-layers"));
    assert_eq!(window.get_palette_label(), "Find layers");
    assert_eq!(
        window.get_palette_placeholder(),
        "Find a layer on this page…"
    );
    assert_eq!(rows(), owned(&[("Docs", ""), ("Card", ""), ("Header", "")]));
    window.invoke_palette_query_edited("zzzz".into());
    assert!(rows().is_empty());
    assert_eq!(window.get_palette_empty(), "No layers found.");
    window.invoke_palette_query_edited("card".into());
    assert_eq!(rows(), owned(&[("Card", ""), ("Card title", "Header")]));

    // Picking a layer off the screen selects it and brings it into view.
    press(&window, "Card title", AccessibleRole::ListItem);
    assert!(!window.get_palette_open());
    assert_eq!(
        app.borrow().editor.state.selected_ids,
        std::slice::from_ref(&nested)
    );
    for _ in 0..200 {
        let mut app = app.borrow_mut();
        if !app.editor.is_viewport_tweening() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.editor.advance_viewport_tween();
        app.pull_editor_view();
    }
    {
        let app = app.borrow();
        let node = app.document.graph().node(&nested).expect("nested");
        let bounds = app.document.graph().axis_aligned_world_bounds(node);
        let (left, top) = app.viewport.canvas_to_screen(bounds.x, bounds.y);
        assert!(left >= 0.0 && left < app.viewport.width, "left {left}");
        assert!(top >= 0.0 && top < app.viewport.height, "top {top}");
    }

    // The command palette has its own labels again.
    shell.borrow_mut().open_palette();
    assert_eq!(window.get_palette_label(), "Command palette");
    shell.borrow_mut().close_palette();

    // -- The text link editor.
    select(vec![card.clone()]);
    assert!(!run("text-add-link"));
    select(vec![text.clone()]);
    window.global::<Panels>().set_open(true);
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    // The link's button stands with the text's details, behind the "..." menu of the properties.
    let frame = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
    assert!(find(&window, "Add link", AccessibleRole::Button).is_none());
    press(&window, "More actions", AccessibleRole::Button);
    frame();
    press(&window, "Text details", AccessibleRole::ListItem);
    frame();
    press(&window, "Add link", AccessibleRole::Button);
    assert!(ui.get_link_open());
    assert!(!ui.get_link_linked() && !ui.get_link_followable());
    let address = |typed: &str| {
        find(&window, "Link address", AccessibleRole::TextInput)
            .expect("address field")
            .set_accessible_value(typed);
        press(&window, "Apply", AccessibleRole::Button);
    };

    // A bad address keeps the editor open and what was typed, and changes nothing.
    let changes = app.borrow().editor.undo.changes();
    address("not a web address");
    assert!(ui.get_link_open() && ui.get_link_invalid());
    assert_eq!(ui.get_link_draft(), "not a web address");
    assert_eq!(app.borrow().editor.undo.changes(), changes);
    ui.invoke_link_edited();
    assert!(!ui.get_link_invalid());

    // Add, change and remove, each one undo step.
    address("example.com");
    assert!(!ui.get_link_open());
    assert_eq!(
        links(&app.borrow(), &text),
        [link(0.0, 13.0, "https://example.com")]
    );
    assert!(run("text-add-link"));
    assert_eq!(ui.get_link_draft(), "https://example.com");
    assert!(ui.get_link_linked() && ui.get_link_followable());
    address("me@example.com");
    assert_eq!(
        links(&app.borrow(), &text),
        [link(0.0, 13.0, "mailto:me@example.com")]
    );
    assert!(run("edit.undo"));
    assert_eq!(
        links(&app.borrow(), &text),
        [link(0.0, 13.0, "https://example.com")]
    );
    press(&window, "Edit link", AccessibleRole::Button);
    press(&window, "Remove link", AccessibleRole::Button);
    assert!(!ui.get_link_open());
    assert!(links(&app.borrow(), &text).is_empty());
    // Given up again, the details go with the link; a text that has one shows them by itself.
    press(&window, "More actions", AccessibleRole::Button);
    frame();
    press(&window, "Text details", AccessibleRole::ListItem);
    frame();
    assert!(find(&window, "Add link", AccessibleRole::Button).is_none());
    assert!(run("edit.undo"));
    assert_eq!(links(&app.borrow(), &text).len(), 1);
    frame();
    assert!(find(&window, "Edit link", AccessibleRole::Button).is_some());

    // Several texts with different links; a new selection or Escape closes the editor.
    select(vec![text.clone(), nested.clone()]);
    assert!(run("text-add-link"));
    assert_eq!(ui.get_link_placeholder(), "Several links");
    assert!(ui.get_link_linked() && !ui.get_link_followable());
    address("https://both.example");
    let both = [link(0.0, 13.0, "https://both.example")];
    assert_eq!(links(&app.borrow(), &text), both);
    assert_eq!(links(&app.borrow(), &nested), both);
    assert!(run("edit.undo"));
    assert!(links(&app.borrow(), &nested).is_empty());
    assert!(run("text-add-link"));
    select(vec![text.clone()]);
    assert!(!ui.get_link_open());
    assert!(run("text-add-link"));
    assert!(shell.borrow_mut().escape_or_deselect());
    assert!(!ui.get_link_open());
    assert_eq!(
        app.borrow().editor.state.selected_ids,
        std::slice::from_ref(&text)
    );

    // While the text is edited, the link goes to the selected characters only.
    assert!(run("edit.undo"));
    assert!(links(&app.borrow(), &text).is_empty());
    {
        let mut app = app.borrow_mut();
        let App {
            document,
            editor,
            input,
            ..
        } = &mut *app;
        input.start_text_editing(editor, document.graph(), &text);
        let session = input.text.as_mut().expect("session");
        (session.anchor, session.cursor) = (0, 4);
    }
    assert!(run("text-add-link"));
    address("https://part.example");
    assert_eq!(
        links(&app.borrow(), &text),
        [link(0.0, 4.0, "https://part.example")]
    );
    // The selected characters are half linked: Mixed, and the new link covers them all.
    if let Some(session) = app.borrow_mut().input.text.as_mut() {
        (session.anchor, session.cursor) = (2, 8);
    }
    assert!(run("text-add-link"));
    assert_eq!(ui.get_link_placeholder(), "Several links");
    address("https://rest.example");
    assert_eq!(
        links(&app.borrow(), &text),
        [
            link(0.0, 2.0, "https://part.example"),
            link(2.0, 6.0, "https://rest.example")
        ]
    );
    let _ = app.borrow_mut().commit_text();
    assert!(run("edit.undo"));
    assert_eq!(
        links(&app.borrow(), &text),
        [link(0.0, 4.0, "https://part.example")]
    );

    // -- The canvas menu's link entries, for the texts that were selected before the right click.
    let right_click = |id: &JsString| {
        let (x, y) = {
            let mut app = app.borrow_mut();
            let node = app.document.graph().node(id).expect("layer");
            let bounds = app.document.graph().axis_aligned_world_bounds(node);
            // Find layers scrolled the canvas away; a pointer reaches only what the window shows.
            let zoom = app.viewport.zoom;
            app.viewport.pan_x = 100.0 - bounds.x * zoom;
            app.viewport.pan_y = 100.0 - bounds.y * zoom;
            app.sync_view();
            app.viewport
                .canvas_to_screen(bounds.x + 20.0, bounds.y + 5.0)
        };
        let mods = Modifiers::default();
        let mut shell = shell.borrow_mut();
        shell.canvas_pointer(PointerKind::Down, x, y, 2, mods);
        shell.canvas_pointer(PointerKind::Up, x, y, 2, mods);
        drop(shell);
        // A frame, in which Slint makes the rows.
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
        // The menu opens at the pointer, also when the sidebar pushes the canvas aside.
        let shown = f64::from(window.global::<ContextMenuUi>().get_at_x());
        assert!((shown - x - f64::from(window.get_canvas_x())).abs() < 0.01);
    };
    let entry = |label: &str| find(&window, label, AccessibleRole::ListItem);
    let menu = window.global::<ContextMenuUi>();
    select(vec![text.clone()]);
    right_click(&card);
    assert_eq!(
        app.borrow().editor.state.selected_ids,
        std::slice::from_ref(&card)
    );
    assert!(menu.get_open() && entry("AI image").is_some());
    assert!(entry("Add link").is_none() && entry("Edit link").is_none());

    assert!(run("edit.undo"));
    assert!(links(&app.borrow(), &text).is_empty());
    right_click(&text);
    assert!(menu.get_open());
    assert!(entry("Open link").is_none() && entry("Remove link").is_none());
    press(&window, "Add link", AccessibleRole::ListItem);
    assert!(!menu.get_open() && ui.get_link_open());
    address("https://menu.example");

    // Only one of the two has a link: the menu keeps both selected, and cannot open "several".
    select(vec![text.clone(), nested.clone()]);
    right_click(&text);
    assert_eq!(
        app.borrow().editor.state.selected_ids,
        [text.clone(), nested.clone()]
    );
    assert!(entry("Edit link").is_some());
    assert_eq!(
        entry("Open link").and_then(|el| el.accessible_enabled()),
        Some(false)
    );
    press(&window, "Remove link", AccessibleRole::ListItem);
    assert!(!menu.get_open());
    assert!(links(&app.borrow(), &text).is_empty());
    assert!(run("edit.undo"));
    assert_eq!(links(&app.borrow(), &text).len(), 1);
    select(vec![text.clone()]);
    right_click(&text);
    assert_eq!(
        entry("Open link").and_then(|el| el.accessible_enabled()),
        Some(true)
    );
    press(&window, "Edit link", AccessibleRole::ListItem);
    assert!(ui.get_link_open());
    assert_eq!(ui.get_link_draft(), "https://menu.example");
    assert!(shell.borrow_mut().escape_or_deselect());

    // While the text is edited, a right click in it keeps the selected characters.
    {
        let mut app = app.borrow_mut();
        let App {
            document,
            editor,
            input,
            ..
        } = &mut *app;
        input.start_text_editing(editor, document.graph(), &text);
        let session = input.text.as_mut().expect("session");
        (session.anchor, session.cursor) = (0, 4);
    }
    // The field that takes the keys holds the text and its selection too, as typing leaves it.
    window.set_edit_text("Read the docs".into());
    window.set_text_editing(true);
    window.invoke_set_text_cursor(4, 0);
    right_click(&text);
    let session = app.borrow().input.text.clone().expect("still editing");
    assert_eq!((session.anchor, session.cursor), (0, 4));
    press(&window, "Remove link", AccessibleRole::ListItem);
    assert_eq!(
        links(&app.borrow(), &text),
        [link(4.0, 9.0, "https://menu.example")]
    );
    let _ = app.borrow_mut().commit_text();

    // -- Rename several layers.
    select(vec![card.clone(), text.clone()]);
    assert!(run("selection.rename"));
    assert!(ui.get_rename_open());
    assert_eq!(ui.get_rename_heading(), "Rename 2 layers");
    assert!(!ui.get_rename_can_submit());
    let shown = || -> Vec<String> { ui.get_rename_names().iter().map(Into::into).collect() };
    assert_eq!(shown(), ["Card", "Docs"]);
    let field = |label: &str, typed: &str| {
        find(&window, label, AccessibleRole::TextInput)
            .unwrap_or_else(|| panic!("no field {label}"))
            .set_accessible_value(typed);
        ui.invoke_rename_edited();
    };
    field("Match", "(");
    assert!(ui.get_rename_invalid() && !ui.get_rename_can_submit());
    assert_eq!(shown(), ["Card", "Docs"]);
    field("Match", "");
    field("Rename to", " Item");
    assert!(!ui.get_rename_invalid());
    // A token goes over the selection, and otherwise to the caret, here before the text.
    press(&window, "Number ↓", AccessibleRole::Button);
    assert_eq!(ui.get_rename_replacement(), "$N Item");
    assert_eq!(shown(), ["2 Item", "1 Item"]);
    assert_eq!(ui.invoke_rename_insert("$n".into(), 0, 2), 2);
    assert_eq!(ui.get_rename_replacement(), "$n Item");
    assert_eq!(shown(), ["1 Item", "2 Item"]);
    field("Start ascending from", "7");
    assert_eq!(shown(), ["7 Item", "8 Item"]);
    press(&window, "Rename", AccessibleRole::Button);
    assert!(!ui.get_rename_open());
    assert_eq!(name(&app.borrow(), &card), "7 Item");
    assert_eq!(name(&app.borrow(), &text), "8 Item");
    assert!(run("edit.undo"));
    assert_eq!(name(&app.borrow(), &card), "Card");
    assert_eq!(name(&app.borrow(), &text), "Docs");
    assert!(run("selection.rename"));
    assert_eq!(ui.get_rename_replacement(), "");
    press(&window, "Cancel", AccessibleRole::Button);
    assert!(!ui.get_rename_open());

    // -- Toggle UI hides the rail and the zoom pill and shows the way back.
    let percent = format!("{}%", window.global::<SH>().get_zoom_percent());
    let zoom = || find(&window, &percent, AccessibleRole::Button).is_some();
    assert!(zoom());
    assert!(window.global::<Panels>().get_open());
    assert!(run("toggle-ui"));
    assert!(ui.get_ui_hidden() && !window.global::<Panels>().get_open());
    assert_eq!(ui.get_document_name(), "doc");
    assert!(!zoom());
    let label = ui.get_show_ui_label().to_string();
    assert!(label.starts_with("Show UI ("), "{label}");
    press(&window, &label, AccessibleRole::Button);
    assert!(!ui.get_ui_hidden() && window.global::<Panels>().get_open());
    assert!(zoom());

    let _ = std::fs::remove_dir_all(&dir);
}
