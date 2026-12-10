//! The Rust port of `ancestor-turn-of.ts` (`ancestorTurnOf` in
//! `packages/scene-graph/src/ancestor-turn.ts:98`).
//!
//! Uses `shared/scene-graph`'s `TurnedBox` and `shared/js-value` for JS lookup/cache semantics.

#![forbid(unsafe_code)]

use js_value::ops::{self, same_value_zero, to_js_string, to_number, truthy};
use js_value::{JsValue, units};
use scene_graph::scene::geometry::ancestor_turn::{TurnedBox, UNTURNED};
use serde_json::Value;

fn to_js(v: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&v.to_string())
}

fn from_js(v: &JsValue) -> Result<Value, String> {
    crate::js::from_json(&js_value::to_marker_json(v))
}

fn nullish(v: &JsValue) -> bool {
    matches!(v, JsValue::Undefined | JsValue::Null)
}

fn unturned_js() -> JsValue {
    JsValue::Array(vec![
        JsValue::Number(1.0),
        JsValue::Number(0.0),
        JsValue::Number(0.0),
        JsValue::Number(1.0),
    ])
}

/// `Object.hasOwn(nodes, id) ? nodes[id] : undefined`.
fn get_node(nodes: &JsValue, id: &JsValue) -> Result<JsValue, String> {
    match nodes {
        JsValue::Undefined | JsValue::Null => {
            Err("TypeError: Cannot convert undefined or null to object".into())
        }
        JsValue::Object(o) => {
            let key = to_js_string(id)?;
            Ok(o.get(&key).cloned().unwrap_or(JsValue::Undefined))
        }
        JsValue::Array(items) => {
            let key = String::from_utf16_lossy(&to_js_string(id)?);
            if key == "length" {
                return Ok(JsValue::Number(items.len() as f64));
            }
            if let Ok(idx) = key.parse::<usize>()
                && idx.to_string() == key
                && let Some(item) = items.get(idx)
            {
                return Ok(item.clone());
            }
            Ok(JsValue::Undefined)
        }
        JsValue::String(u) => {
            let key = String::from_utf16_lossy(&to_js_string(id)?);
            if key == "length" {
                return Ok(JsValue::Number(u.len() as f64));
            }
            if let Ok(idx) = key.parse::<usize>()
                && idx.to_string() == key
                && let Some(&unit) = u.get(idx)
            {
                return Ok(JsValue::String(vec![unit]));
            }
            Ok(JsValue::Undefined)
        }
        _ => {
            let _ = to_js_string(id)?;
            Ok(JsValue::Undefined)
        }
    }
}

fn cache_get(cache: &JsValue, key: &JsValue) -> Result<Option<JsValue>, String> {
    match cache {
        JsValue::Undefined | JsValue::Null => Ok(None),
        JsValue::Map(entries) => Ok(entries
            .iter()
            .find(|(k, _)| same_value_zero(k, key))
            .map(|(_, v)| v.clone())),
        _ => Err("TypeError: cache?.get is not a function".into()),
    }
}

fn cache_set(cache: &mut JsValue, key: JsValue, value: JsValue) -> Result<(), String> {
    match cache {
        JsValue::Map(entries) => {
            if let Some(slot) = entries.iter_mut().find(|(k, _)| same_value_zero(k, &key)) {
                slot.1 = value;
            } else {
                entries.push((key, value));
            }
            Ok(())
        }
        v if !truthy(v) => Ok(()),
        _ => Err("TypeError: cache.set is not a function".into()),
    }
}

fn read_turned_box(node: &JsValue) -> Result<Option<TurnedBox>, String> {
    let rotation = ops::get(node, "rotation")?;
    let rotated = !(nullish(&rotation) || matches!(rotation, JsValue::Number(n) if n == 0.0));
    let flip_x = truthy(&ops::get(node, "flipX")?);
    let flip_y = truthy(&ops::get(node, "flipY")?);
    if !rotated && !flip_x && !flip_y {
        return Ok(None);
    }
    let line =
        rotated && matches!(ops::get(node, "type")?, JsValue::String(t) if t == units("LINE"));
    let width = if rotated || flip_x {
        to_number(&ops::get(node, "width")?)?
    } else {
        f64::NAN
    };
    let height = if rotated || flip_y {
        to_number(&ops::get(node, "height")?)?
    } else {
        f64::NAN
    };
    Ok(Some(TurnedBox {
        line,
        width,
        height,
        rotation: rotated.then(|| to_number(&rotation)).transpose()?,
        flip_x,
        flip_y,
    }))
}

fn children_turn(
    node: &JsValue,
    ancestors: JsValue,
    is_unturned: bool,
) -> Result<(JsValue, bool), String> {
    let Some(turned) = read_turned_box(node)? else {
        return Ok((ancestors, is_unturned));
    };
    let prev = if is_unturned {
        UNTURNED
    } else {
        Some([
            to_number(&ops::get(&ancestors, "0")?)?,
            to_number(&ops::get(&ancestors, "1")?)?,
            to_number(&ops::get(&ancestors, "2")?)?,
            to_number(&ops::get(&ancestors, "3")?)?,
        ])
    };
    let next = turned.children_turn(prev).unwrap_or([1.0, 0.0, 0.0, 1.0]);
    Ok((
        JsValue::Array(next.into_iter().map(JsValue::Number).collect()),
        false,
    ))
}

/// Port of `ancestorTurnOfNodes` (`ancestor-turn-of.ts:24`).
pub fn ancestor_turn_of_nodes(
    node_id: String,
    nodes: Value,
    cache: &mut Value,
) -> Result<Value, String> {
    let nodes = to_js(&nodes)?;
    let mut cache_js = to_js(cache)?;
    let node_id_js = JsValue::string(&node_id);

    let root = get_node(&nodes, &node_id_js)?;
    let mut parent_id = if nullish(&root) {
        JsValue::Undefined
    } else {
        ops::get(&root, "parentId")?
    };
    if !truthy(&parent_id) {
        return from_js(&unturned_js());
    }
    if let Some(cached) = cache_get(&cache_js, &parent_id)?
        && truthy(&cached)
    {
        return from_js(&cached);
    }

    let mut chain: Vec<(JsValue, JsValue)> = Vec::new();
    let mut visited: Vec<JsValue> = vec![node_id_js];
    let mut turn = unturned_js();
    let mut is_unturned = true;
    let mut hit_cycle = false;

    while truthy(&parent_id) {
        if visited.iter().any(|v| same_value_zero(v, &parent_id)) {
            hit_cycle = true;
            break;
        }
        if let Some(cached) = cache_get(&cache_js, &parent_id)?
            && truthy(&cached)
        {
            turn = cached;
            is_unturned = false;
            break;
        }
        visited.push(parent_id.clone());
        let parent = get_node(&nodes, &parent_id)?;
        if !truthy(&parent) {
            break;
        }
        let next_parent = ops::get(&parent, "parentId")?;
        chain.push((parent, parent_id));
        parent_id = next_parent;
    }

    for (parent, id) in chain.into_iter().rev() {
        (turn, is_unturned) = children_turn(&parent, turn, is_unturned)?;
        if !hit_cycle {
            cache_set(&mut cache_js, id, turn.clone())?;
        }
    }

    *cache = from_js(&cache_js)?;
    from_js(&turn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn computes_nested_turns_and_populates_cache() {
        let nodes = json!({
            "root": { "width": 100, "height": 50, "rotation": 90, "parentId": null },
            "mid": { "width": 40, "height": 20, "flipX": true, "parentId": "root" },
            "leaf": { "width": 10, "height": 10, "parentId": "mid" }
        });
        let mut cache = json!({ "$map": [] });
        let out = ancestor_turn_of_nodes("leaf".into(), nodes, &mut cache).unwrap_or_default();
        let arr = out.as_array().cloned().unwrap_or_default();
        assert_eq!(arr.len(), 4);
        assert_eq!(cache["$map"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn stops_on_cycle_without_writing_cache() {
        let nodes = json!({
            "a": { "width": 10, "height": 10, "rotation": 45, "parentId": "b" },
            "b": { "width": 10, "height": 10, "flipY": true, "parentId": "a" }
        });
        let mut cache = json!({ "$map": [] });
        let out = ancestor_turn_of_nodes("a".into(), nodes, &mut cache).unwrap_or_default();
        assert_eq!(out.as_array().map(Vec::len), Some(4));
        assert_eq!(cache["$map"].as_array().map(Vec::len), Some(0));
    }
}
