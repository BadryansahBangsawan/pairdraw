//! `importCanvasGuides` (`packages/fig/src/node-change/canvas-guides.ts`).

use serde_json::{Value, json};

use crate::js;
use crate::rec::{finite, get, n, num};

fn is_guid(v: Option<&Value>) -> bool {
    v.is_some_and(|g| g.is_object() && finite(get(g, "sessionID")) && finite(get(g, "localID")))
}

/// `importCanvasGuides(value)`.
pub fn import_canvas_guides(value: Option<&Value>) -> Vec<Value> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    let mut guides = Vec::new();
    for (index, raw) in items.iter().enumerate() {
        if !(raw.is_object() && !js::is_undefined(raw)) {
            continue;
        }
        let Some(offset) = get(raw, "offset").and_then(num).filter(|o| o.is_finite()) else {
            continue;
        };
        let guid = get(raw, "guid").filter(|g| is_guid(Some(g)));
        let axis = match get(raw, "axis").and_then(Value::as_str) {
            Some("X") => "x",
            Some("Y") => "y",
            _ => continue,
        };
        let id = match guid {
            Some(g) => format!(
                "fig-guide:{}:{}",
                guid_part(get(g, "sessionID")),
                guid_part(get(g, "localID"))
            ),
            None => format!("guide:{index}"),
        };
        let mut guide = json!({ "id": id, "axis": axis, "position": n(offset) });
        if let Some(g) = guid {
            guide["figGuid"] = g.clone();
        }
        guides.push(guide);
    }
    guides
}

fn guid_part(v: Option<&Value>) -> String {
    v.and_then(num)
        .map(js::number_to_string)
        .unwrap_or_default()
}
