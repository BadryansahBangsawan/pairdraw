//! Design memory app logic (`src/app/editor/design-memory/`): the dialog state, allowing values,
//! pinning examples and showing an example. The Vue composable (`use.ts`) is a thin computed
//! wrapper over `core_editor::e7::describe_design_memory` and these actions.

use core_editor::{Editor, R};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::{normalize_design_value, pin_design_example};
use scene_graph::types::JsString;
use serde_json::{Map, Value};

use crate::{from_js, to_js};

/// The values-group limits (`DESIGN_MEMORY_LIMITS`, `scene-graph/src/design-memory/schema.ts`).
fn group_limit(group: &str) -> Option<usize> {
    match group {
        "colors" => Some(128),
        "fonts" => Some(16),
        "fontSizes" | "spacing" | "radius" => Some(32),
        _ => None,
    }
}

/// The UI state the design-memory dialog keeps on the editor store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesignMemoryUiState {
    pub open: bool,
    pub learn_from: Option<Vec<String>>,
}

/// `openDesignMemoryDialog` (`actions.ts:11`).
pub fn open_design_memory_dialog(state: &mut DesignMemoryUiState) {
    state.learn_from = None;
    state.open = true;
}

/// `learnDesignMemory` (`actions.ts:19`).
pub fn learn_design_memory(state: &mut DesignMemoryUiState, node_ids: &[String]) {
    state.learn_from = Some(node_ids.to_vec());
    state.open = true;
}

/// `createDesignMemoryFromDocument` (`actions.ts:27`): proposes a memory from the values every
/// page uses; nothing is written until confirmed.
pub fn create_design_memory_from_document(state: &mut DesignMemoryUiState, g: &Graph) {
    let pages: Vec<String> = g
        .get_pages(false)
        .iter()
        .map(|id| String::from_utf16_lossy(&id.0))
        .collect();
    learn_design_memory(state, &pages);
}

/// `changeDesignMemory` (`actions.ts:36`): replaces the memory through `change`, as one undo step;
/// nothing when there is none or `change` returns the same memory (no change). Returns whether a
/// write happened.
pub fn change_design_memory(
    editor: &mut Editor,
    g: &mut Graph,
    change: impl FnOnce(&Value) -> Option<Value>,
    label: Option<String>,
) -> R<bool> {
    let Some(memory) = Editor::design_memory(g) else {
        return Ok(false);
    };
    let memory = from_js(&memory);
    let Some(next) = change(&memory) else {
        return Ok(false);
    };
    let label = label.map(|text| JsString::from(text.as_str()));
    editor.set_design_memory(g, Some(to_js(&next)), label)?;
    Ok(true)
}

/// JS number formatting for the `Allow ${value}` label.
fn js_value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                integer.to_string()
            } else {
                number.as_f64().map_or_else(String::new, |n| {
                    if n.fract() == 0.0 && n.abs() < 1e21 {
                        format!("{}", n as i128)
                    } else {
                        format!("{n}")
                    }
                })
            }
        }
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".to_owned(),
        other => other.to_string(),
    }
}

/// `allowDesignValue(memory, group, value)` (`scene-graph/src/design-memory/model.ts:107`):
/// `None` when the value is unreadable, already allowed or past the limit (TS returns the same
/// memory object).
fn allow_design_value(memory: &Value, group: &str, value: &Value) -> Result<Option<Value>, String> {
    let Some(limit) = group_limit(group) else {
        return Err("Cannot read properties of undefined (reading 'values')".to_owned());
    };
    let Some(memory_object) = memory.as_object() else {
        return Err("Cannot read properties of null (reading 'colors')".to_owned());
    };
    let Some(group_object) = memory_object.get(group).and_then(Value::as_object) else {
        return Err("Cannot read properties of undefined (reading 'values')".to_owned());
    };
    let Some(values) = group_object.get("values").and_then(Value::as_array) else {
        return Err("Cannot read properties of undefined (reading 'includes')".to_owned());
    };
    let normalized_js = normalize_design_value(group, &to_js(value), |input| {
        sg_color::try_parse_color(input.to_owned(), None)
            .ok()
            .flatten()
            .and_then(|color| sg_color::color_to_hex(color).ok())
    });
    let Some(normalized_js) = normalized_js else {
        return Ok(None);
    };
    let normalized = from_js(&normalized_js);
    if values
        .iter()
        .any(|existing| js_same_value(existing, &normalized))
    {
        return Ok(None);
    }
    if values.len() >= limit {
        return Ok(None);
    }
    let mut next_values = values.clone();
    next_values.push(normalized);
    let mut next_group = Map::new();
    for (key, item) in group_object {
        if key == "values" {
            next_group.insert("values".into(), Value::Array(next_values.clone()));
        } else {
            next_group.insert(key.clone(), item.clone());
        }
    }
    let mut next = Map::new();
    for (key, item) in memory_object {
        if key == group {
            next.insert(key.clone(), Value::Object(next_group.clone()));
        } else {
            next.insert(key.clone(), item.clone());
        }
    }
    Ok(Some(Value::Object(next)))
}

/// SameValueZero, as `Array.prototype.includes` compares.
fn js_same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (
                x.as_f64().unwrap_or(f64::NAN),
                y.as_f64().unwrap_or(f64::NAN),
            );
            x == y || (x.is_nan() && y.is_nan())
        }
        _ => a == b,
    }
}

/// Lets agents use `value` from now on: the escape a refusal or a lint finding offers.
pub fn allow_design_memory_value(
    editor: &mut Editor,
    g: &mut Graph,
    group: &str,
    value: &Value,
) -> R<bool> {
    let Some(memory) = Editor::design_memory(g) else {
        return Ok(false);
    };
    let memory = from_js(&memory);
    let next = allow_design_value(&memory, group, value)?;
    let Some(next) = next else {
        return Ok(false);
    };
    let label = format!("Allow {}", js_value_text(value));
    change_design_memory(editor, g, move |_| Some(next.clone()), Some(label))
}

/// Pins the layers as examples, or unpins them when they all are already.
pub fn toggle_design_examples(editor: &mut Editor, g: &mut Graph, node_ids: &[String]) -> R<bool> {
    change_design_memory(
        editor,
        g,
        |memory| {
            let examples = memory
                .get("examples")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let pinned: Vec<String> = examples
                .iter()
                .filter_map(|example| {
                    example
                        .get("nodeId")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .collect();
            if node_ids.iter().all(|id| pinned.contains(id)) {
                let kept: Vec<Value> = examples
                    .iter()
                    .filter(|example| {
                        !example
                            .get("nodeId")
                            .and_then(Value::as_str)
                            .is_some_and(|id| node_ids.iter().any(|wanted| wanted == id))
                    })
                    .cloned()
                    .collect();
                let mut next = memory.as_object().cloned().unwrap_or_default();
                next.insert("examples".into(), Value::Array(kept));
                return Some(Value::Object(next));
            }
            let mut memory_js = to_js(memory);
            for id in node_ids {
                memory_js = pin_design_example(&memory_js, id);
            }
            let next = from_js(&memory_js);
            if next == *memory { None } else { Some(next) }
        },
        None,
    )
}

/// What `showDesignExample` changed, as the UI applies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownDesignExample {
    pub page_id: String,
    pub page_switched: bool,
    pub selected: Vec<String>,
    pub revealed: Vec<String>,
}

/// Closes the dialog and shows a pinned example on its page, selected.
pub fn show_design_example(
    editor: &mut Editor,
    g: &mut Graph,
    state: &mut DesignMemoryUiState,
    node_id: &str,
) -> R<Option<ShownDesignExample>> {
    let id = JsString::from(node_id);
    let Some(page_id) = g.page_of(&id) else {
        return Ok(None);
    };
    state.open = false;
    let page_text = String::from_utf16_lossy(&page_id.0);
    let switched = page_text != String::from_utf16_lossy(&editor.state.current_page_id.0)
        && g.node(&page_id).is_some();
    if switched {
        editor.show_page(g, &page_id)?;
    }
    editor.select(g, std::slice::from_ref(&id), false)?;
    editor.reveal_nodes(g, std::slice::from_ref(&id), 48.0);
    Ok(Some(ShownDesignExample {
        page_id: page_text,
        page_switched: switched,
        selected: vec![node_id.to_owned()],
        revealed: vec![node_id.to_owned()],
    }))
}

/// The design-memory report `useDesignMemory` computes (`describeDesignMemory(graph)`, 64 listed
/// values); null when the document has no memory.
pub fn describe_design_memory_json(g: &Graph) -> R<Value> {
    let report = core_editor::e7::describe_design_memory(g, 64)?;
    Ok(from_js(&report))
}

/// `sample_memory` is the default a new document's memory starts as; kept for tests.
#[cfg(test)]
fn sample_memory() -> Value {
    serde_json::json!({
        "version": 1,
        "colors": {"fromSystem": true, "values": [], "enforce": "refuse"},
        "fonts": {"fromSystem": true, "values": [], "enforce": "refuse"},
        "fontSizes": {"fromSystem": true, "values": [], "enforce": "warn"},
        "spacing": {"fromSystem": true, "values": [], "enforce": "warn"},
        "radius": {"fromSystem": true, "values": [], "enforce": "warn"},
        "decisions": [],
        "examples": []
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn allows_a_color_once() {
        let memory = sample_memory();
        let next = allow_design_value(&memory, "colors", &json!("#ff0000"))
            .expect("value")
            .expect("changed");
        assert_eq!(next["colors"]["values"], json!(["#FF0000"]));
        assert!(
            allow_design_value(&next, "colors", &json!("#ff0000"))
                .expect("value")
                .is_none()
        );
    }
}
