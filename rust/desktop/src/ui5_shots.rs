//! `--shot` states of slice UI5, over the scenes of the TS reference shots.

use std::cell::RefCell;
use std::rc::Rc;

use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{App, Panels, UI5, shell};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
use slint::ComponentHandle as _;

struct Layer {
    kind: &'static str,
    name: &'static str,
    bounds: (f64, f64, f64, f64),
    parent: Option<usize>,
}

const fn layer(
    kind: &'static str,
    name: &'static str,
    bounds: (f64, f64, f64, f64),
    parent: Option<usize>,
) -> Layer {
    Layer {
        kind,
        name,
        bounds,
        parent,
    }
}

const LAYERS: [Layer; 5] = [
    layer("FRAME", "Header", (80.0, 80.0, 360.0, 120.0), None),
    layer("RECTANGLE", "Logo mark", (16.0, 16.0, 48.0, 48.0), Some(0)),
    layer("TEXT", "Card title", (80.0, 24.0, 200.0, 32.0), Some(0)),
    layer(
        "RECTANGLE",
        "Card background",
        (80.0, 240.0, 200.0, 120.0),
        None,
    ),
    layer("ELLIPSE", "Avatar", (320.0, 240.0, 80.0, 80.0), None),
];
const CARDS: [Layer; 3] = [
    layer("RECTANGLE", "Card 1", (80.0, 80.0, 120.0, 80.0), None),
    layer("RECTANGLE", "Card 2", (240.0, 80.0, 120.0, 80.0), None),
    layer("RECTANGLE", "Card 3", (400.0, 80.0, 120.0, 80.0), None),
];
const LONG: [Layer; 3] = [
    layer(
        "FRAME",
        "A frame with a very long name that does not fit in one line of the list at all",
        (80.0, 80.0, 360.0, 120.0),
        None,
    ),
    layer(
        "RECTANGLE",
        "A nested layer whose name is long enough to meet the names of its ancestors",
        (16.0, 16.0, 48.0, 48.0),
        Some(0),
    ),
    layer(
        "TEXT",
        "Another long layer name, longer than the preview column of the dialog",
        (80.0, 24.0, 200.0, 32.0),
        Some(0),
    ),
];
const TEXT: [Layer; 1] = [layer(
    "TEXT",
    "Docs link",
    (200.0, 200.0, 200.0, 32.0),
    None,
)];

fn draw(app: &mut App, layers: &[Layer]) -> Result<Vec<JsString>, String> {
    let page = app.page_id.clone();
    let mut ids: Vec<JsString> = Vec::new();
    for layer in layers {
        let (x, y, width, height) = layer.bounds;
        let mut fields = vec![
            NodeField::Name(Slot::Value(JsString::from(layer.name))),
            NodeField::X(Slot::Value(x)),
            NodeField::Y(Slot::Value(y)),
            NodeField::Width(Slot::Value(width)),
            NodeField::Height(Slot::Value(height)),
        ];
        if layer.kind == "TEXT" {
            fields.push(NodeField::Text(Slot::Value(JsString::from(
                "Read the docs",
            ))));
            fields.push(NodeField::Fontsize(Slot::Value(24.0)));
        }
        let parent = layer.parent.and_then(|at| ids.get(at)).unwrap_or(&page);
        let id = app
            .document
            .graph_mut()
            .create_node(layer.kind, parent, &NodePatch(fields))?;
        ids.push(id);
    }
    app.dirty = true;
    Ok(ids)
}

/// Puts `file` in place of the stored recent `.fig` file, so Home has a preview to show.
pub fn use_as_recent(storage: &mut LocalStorage, file: &str) {
    let key = app_documents::recent::RECENT_DOCUMENTS_STORAGE_KEY;
    if let Some(recent) = storage.get(key) {
        let recent = recent.replace(
            r#""/Users/me/Designs/Mobile app.fig""#,
            &serde_json::Value::from(file).to_string(),
        );
        storage.set(key, &recent);
    }
}

pub fn show(shell: &Rc<RefCell<shell::Shell>>, name: &str) -> Result<(), String> {
    match name {
        "home" => {
            // The worker reads the preview; Home takes it at its next refresh.
            std::thread::sleep(std::time::Duration::from_millis(500));
            shell.borrow_mut().home_query_edited("");
            return Ok(());
        }
        "credentials" => {
            let store = pairdraw_desktop::services::failing_credential_store(
                desktop_services::credentials::BackendError::Locked,
            );
            if let Ok(mut store) = store.lock() {
                let _ = store.write(
                    &desktop_services::credentials::CredentialRef {
                        integration_id: "shot".to_owned(),
                        profile_id: "shot".to_owned(),
                        field: "api-key".to_owned(),
                    },
                    "x",
                );
            }
            shell.borrow().workspace.borrow_mut().credential_store = store;
            shell.borrow_mut().dispatch("settings");
            return Ok(());
        }
        _ => {}
    }
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    let ui = window.global::<UI5>();
    panels.set_open(true);
    let layers: &[Layer] = match name {
        "find-empty" => &[],
        "find-long" | "rename-long" => &LONG,
        _ if name.starts_with("link-") => &TEXT,
        _ if name.starts_with("rename-") => &CARDS,
        _ => &LAYERS,
    };
    let ids = draw(&mut app.borrow_mut(), layers)?;
    let picked = match name {
        "sidebar" => vec![ids[3].clone()],
        "sidebar-text" => vec![ids[2].clone()],
        _ if name.starts_with("link-") || name.starts_with("rename-") => ids,
        _ => Vec::new(),
    };
    app.borrow_mut().editor.set_selected_ids(picked);
    if name.starts_with("link-") || name.starts_with("sidebar") {
        panels.invoke_choose_view("design".into());
    }
    shell.borrow_mut().refresh_panels(true);
    let run = |id: &str| shell.borrow_mut().dispatch(id);
    let find = |query: &str| {
        run("find-layers");
        window.set_palette_query(query.into());
        shell.borrow_mut().palette_query_edited(query);
    };
    let link = |address: &str| {
        run("text-add-link");
        ui.set_link_draft(address.into());
        ui.invoke_link_apply();
    };
    let rename = |pattern: &str, replacement: &str| {
        run("selection.rename");
        ui.set_rename_match(pattern.into());
        ui.set_rename_replacement(replacement.into());
        ui.invoke_rename_edited();
    };
    match name {
        "find-list" | "find-empty" => find(""),
        "find-results" => find("card"),
        "find-no-match" => find("zzzz"),
        "find-long" => find("long"),
        "link-new" => {
            run("text-add-link");
        }
        "link-existing" => {
            link("https://example.com/docs");
            run("text-add-link");
        }
        "link-bad" => link("not a web address"),
        "link-long" => {
            link(&format!(
                "https://example.com/{}",
                "a-long-path/".repeat(12)
            ));
            run("text-add-link");
        }
        "rename-initial" => rename("", ""),
        "rename-numbered" => rename("Card", "Item $n"),
        "rename-invalid" => rename("(", "x"),
        "rename-long" => rename("", "$& $N"),
        "ui-hidden" => {
            run("toggle-ui");
        }
        "sidebar" | "sidebar-text" => {}
        other => return Err(format!("unknown shot state ui5-{other}")),
    }
    Ok(())
}
