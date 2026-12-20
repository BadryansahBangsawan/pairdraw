//! Creating and refreshing browser snapshot layers (`src/app/browser/node/apply.ts`).

use serde_json::{Map, Value};

use crate::browser_node::{BrowserNodeRecord, read_browser_node, with_browser_node};
use crate::editor::{BrowserEditor, ImageNodeProps, NodePatch};
use crate::node::failure::code;
use crate::node::picture::{
    browser_node_action_error, browser_node_address, browser_node_gate, browser_node_picture,
    url_hostname,
};
use crate::node::session::{
    BrowserNodeActions, BrowserNodeOutcome, BrowserNodeRefreshActions, BrowserNodeSession,
};

/// Makes a snapshot of the open page: the address captured with the picture, the picture's pixel
/// size, and the picture as the layer's image. A refusal or a failed picture creates nothing.
/// This does not open a window and does not run when a file is opened.
pub fn create_browser_node_from_page(
    editor: &mut dyn BrowserEditor,
    session: &BrowserNodeSession,
    actions: &mut dyn BrowserNodeActions,
    refreshed_at: &str,
) -> BrowserNodeOutcome {
    if let Some(blocked) = browser_node_gate(session) {
        return BrowserNodeOutcome::error(blocked);
    }
    let opening = match browser_node_address(session.url.as_deref().unwrap_or("")) {
        Ok(url) => url,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    let _ = opening;
    let png = match take_picture(actions) {
        Ok(png) => png,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    let address = match browser_node_address(actions.captured_address().as_deref().unwrap_or("")) {
        Ok(url) => url,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    let picture = match browser_node_picture(&png, &address, &session.preset, refreshed_at) {
        Ok(record) => record,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    editor.record_edit("Create browser snapshot");
    let id = place_snapshot(editor, &picture, &png);
    BrowserNodeOutcome::ok(id)
}

/// Replaces a snapshot's picture and the time it was taken, in one undo step. Undo covers that
/// layer write only: the picture, its pixel size, the preset, the time, and the address of the
/// page the picture is of. Moving the window is not an undo step.
///
/// When the open page is a different address, the window is moved and the picture is taken only
/// after that load finishes. The stored address is the one captured with the picture. A refresh
/// that moved the window also requires that address to be the page the load finished on. A missed
/// load, a failed picture, or an address that was not captured leaves the layer as it was. A
/// closed window is not opened.
pub fn refresh_browser_node_from_page<'a>(
    editor: &mut dyn BrowserEditor,
    node_id: &str,
    session: &BrowserNodeSession,
    actions: &mut dyn BrowserNodeRefreshActions<'a>,
    refreshed_at: &str,
) -> BrowserNodeOutcome {
    let Some(node) = editor.node(node_id) else {
        return BrowserNodeOutcome::error(code::MISSING_LAYER);
    };
    let Some(stored) = read_browser_node(&node.plugin_data) else {
        return BrowserNodeOutcome::error(code::NOT_SNAPSHOT);
    };
    if let Some(blocked) = browser_node_gate(session) {
        return BrowserNodeOutcome::error(blocked);
    }
    let address = match browser_node_address(&stored.url) {
        Ok(url) => url,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    let moved = match show_stored_page(session, actions, &address) {
        Ok(moved) => moved,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    let png = match take_picture(actions) {
        Ok(png) => png,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    let captured = match browser_node_address(actions.captured_address().as_deref().unwrap_or("")) {
        Ok(url) => url,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    if let Some(loaded) = &moved
        && captured != *loaded
    {
        return BrowserNodeOutcome::error(code::ADDRESS_UNCAPTURED);
    }
    let page = moved.unwrap_or(captured);
    let picture = match browser_node_picture(&png, &page, &session.preset, refreshed_at) {
        Ok(record) => record,
        Err(error) => return BrowserNodeOutcome::error(error),
    };
    editor.record_edit("Refresh browser snapshot");
    let hash = store_picture(editor, &png);
    let fills = replace_snapshot_fill(&node.fills, &hash);
    let plugin_data = with_browser_node(&node.plugin_data, Some(&picture.to_json()));
    editor.update_node(
        node_id,
        NodePatch {
            width: Some(picture.width),
            height: Some(picture.height),
            fills: Some(fills),
            plugin_data: Some(plugin_data),
        },
    );
    BrowserNodeOutcome::ok(node_id)
}

fn show_stored_page<'a>(
    session: &BrowserNodeSession,
    actions: &mut dyn BrowserNodeRefreshActions<'a>,
    url: &str,
) -> Result<Option<String>, &'static str> {
    let open = browser_node_address(session.url.as_deref().unwrap_or(""));
    if let Ok(open_url) = open
        && open_url == url
    {
        return Ok(None);
    }
    // Subscribe before the move, then accept a report only once the move has been requested.
    // Otherwise a fast load is missed, or the previous page is stored with the new address.
    let mut wait = match actions.wait_for_load() {
        Ok(wait) => wait,
        Err(error) => return Err(browser_node_action_error(&error)),
    };
    if let Err(error) = wait.armed() {
        wait.cancel();
        return Err(browser_node_action_error(&error));
    }
    let moving = actions.navigate(url);
    wait.begin();
    if let Err(error) = moving {
        wait.cancel();
        return Err(browser_node_action_error(&error));
    }
    let loaded_raw = match wait.done() {
        Ok(url) => url,
        Err(error) => {
            wait.cancel();
            return Err(browser_node_action_error(&error));
        }
    };
    let loaded = browser_node_address(&loaded_raw)?;
    Ok(Some(loaded))
}

fn take_picture(actions: &mut dyn BrowserNodeActions) -> Result<Vec<u8>, &'static str> {
    actions
        .screenshot()
        .map_err(|error| browser_node_action_error(&error))
}

fn place_snapshot(
    editor: &mut dyn BrowserEditor,
    record: &BrowserNodeRecord,
    png: &[u8],
) -> String {
    let page_id = editor.current_page_id();
    let name = url_hostname(&record.url);
    let hash = store_picture(editor, png);
    let fills = vec![image_fill(&hash)];
    let plugin_data = with_browser_node(&[], Some(&record.to_json()));
    let node = editor.create_image_node(
        "RECTANGLE",
        &page_id,
        ImageNodeProps {
            name,
            x: 0.0,
            y: 0.0,
            width: record.width,
            height: record.height,
            fills,
            plugin_data,
        },
    );
    editor.select(std::slice::from_ref(&node));
    node
}

fn store_picture(editor: &mut dyn BrowserEditor, png: &[u8]) -> String {
    let hash = sg_images::compute_image_hash(png);
    editor.store_image(&hash, png);
    hash
}

/// The snapshot's own image fill. A fill the person added beside it stays, including a later
/// image.
fn replace_snapshot_fill(fills: &[Value], hash: &str) -> Vec<Value> {
    let picture = image_fill(hash);
    let index = fills
        .iter()
        .position(|fill| fill.get("type").and_then(Value::as_str) == Some("IMAGE"));
    match index {
        None => {
            let mut out = fills.to_vec();
            out.push(picture);
            out
        }
        Some(at) => fills
            .iter()
            .enumerate()
            .map(|(index, fill)| {
                if index == at {
                    picture.clone()
                } else {
                    fill.clone()
                }
            })
            .collect(),
    }
}

fn image_fill(hash: &str) -> Value {
    let mut color = Map::new();
    color.insert("r".into(), Value::from(0));
    color.insert("g".into(), Value::from(0));
    color.insert("b".into(), Value::from(0));
    color.insert("a".into(), Value::from(0));
    let mut fill = Map::new();
    fill.insert("type".into(), Value::String("IMAGE".to_owned()));
    fill.insert("imageHash".into(), Value::String(hash.to_owned()));
    fill.insert("imageScaleMode".into(), Value::String("FILL".to_owned()));
    fill.insert("color".into(), Value::Object(color));
    fill.insert("opacity".into(), Value::from(1));
    fill.insert("visible".into(), Value::Bool(true));
    Value::Object(fill)
}
