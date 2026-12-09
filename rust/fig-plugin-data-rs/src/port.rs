//! The Rust port of `packages/fig/src/node-change/plugin-data.ts`: effect binding positions, and
//! plugin data and relaunch data between `.fig` records and the scene graph.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads,
//! `Object.entries` and `.map` do to them, so a malformed record fails, or passes through, where
//! the original does.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::Kind;

const EFFECT_TYPES: [&str; 7] = [
    "DROP_SHADOW",
    "INNER_SHADOW",
    "LAYER_BLUR",
    "BACKGROUND_BLUR",
    "FOREGROUND_BLUR",
    "NOISE",
    "GRAIN",
];

/// `list.map(f)`, throwing as V8 does for a value without `map`.
fn map_array(
    list: &Value,
    name: &str,
    f: impl FnMut(&Value) -> Result<Value, String>,
) -> Result<Vec<Value>, String> {
    match jsv::kind(list) {
        Kind::Arr => list.as_array().into_iter().flatten().map(f).collect(),
        Kind::Undefined | Kind::Null => Err(jsv::read_error(Some(list), "map")),
        _ => Err(format!("TypeError: {name}.map is not a function")),
    }
}

/// `modeledEffectIndexes(effects)` (`paint.ts`).
fn modeled_effect_indexes(effects: &Value) -> Result<Vec<Option<usize>>, String> {
    let mut next = 0;
    let indexes = map_array(effects, "effects", |effect| {
        let kind = match jsv::kind(effect) {
            Kind::Obj => effect.get("type").and_then(Value::as_str),
            _ => None,
        };
        Ok(match kind.filter(|k| EFFECT_TYPES.contains(k)) {
            Some(_) => {
                next += 1;
                json!(next - 1)
            }
            None => Value::Null,
        })
    })?;
    Ok(indexes
        .iter()
        .map(|i| i.as_u64().and_then(|i| usize::try_from(i).ok()))
        .collect())
}

/// `Object.entries(v)`.
fn object_entries(v: &Value) -> Result<Vec<(String, Value)>, String> {
    Ok(match jsv::kind(v) {
        Kind::Undefined | Kind::Null => {
            return Err("TypeError: Cannot convert undefined or null to object".to_owned());
        }
        Kind::Obj => v
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        Kind::Arr => v
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        Kind::Str => jsv::iterate_units(v)
            .into_iter()
            .enumerate()
            .map(|(i, u)| (i.to_string(), js::utf16_string(&[u])))
            .collect(),
        _ => Vec::new(),
    })
}

/// `/^effects\/(\d+)\/(.+)$/.exec(field)`: the index digits and the rest.
fn effect_binding(field: &str) -> Option<(&str, &str)> {
    let rest = field.strip_prefix("effects/")?;
    let (digits, tail) = rest.split_once('/')?;
    let line_break = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    (!digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !tail.is_empty()
        && !tail.contains(line_break))
    .then_some((digits, tail))
}

/// `moveEffectBindings(bindings, move)`.
fn move_effect_bindings(
    bindings: &Value,
    mv: impl Fn(f64) -> Option<usize>,
) -> Result<Value, String> {
    let mut remapped = Map::new();
    for (field, variable_id) in object_entries(bindings)? {
        match effect_binding(&field) {
            None => {
                remapped.insert(field, variable_id);
            }
            Some((digits, tail)) => {
                if let Some(index) = mv(digits.parse::<f64>().unwrap_or(f64::NAN)) {
                    remapped.insert(format!("effects/{index}/{tail}"), variable_id);
                }
            }
        }
    }
    Ok(Value::Object(jsv::js_order(remapped)))
}

/// `list[n]` for a `Number` index.
fn at(n: f64) -> Option<usize> {
    (n.fract() == 0.0 && (0.0..4_294_967_295.0).contains(&n)).then_some(n as usize)
}

/// Port of `remapEffectBindings` (`packages/fig/src/node-change/plugin-data.ts:116`).
pub fn remap_effect_bindings(bindings: Value, effects: Value) -> Result<Value, String> {
    if !jsv::truthy(&effects) {
        return Ok(bindings);
    }
    let modeled = modeled_effect_indexes(&effects)?;
    move_effect_bindings(&bindings, |n| {
        at(n).and_then(|i| modeled.get(i).copied().flatten())
    })
}

/// Port of `remapEffectBindingsToRaw` (`packages/fig/src/node-change/plugin-data.ts:152`).
pub fn remap_effect_bindings_to_raw(bindings: Value, effects: Value) -> Result<Value, String> {
    if !jsv::truthy(&effects) {
        return Ok(bindings);
    }
    let modeled = modeled_effect_indexes(&effects)?;
    move_effect_bindings(&bindings, |n| {
        modeled
            .iter()
            .position(|m| at(n).is_some_and(|i| *m == Some(i)))
    })
}

/// `(nc[key] ?? []).map(entry => ...)`, renaming each entry's `fields` (`from`, `to`).
fn rename_entries(list: &Value, name: &str, fields: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    map_array(list, name, |entry| {
        let mut out = Map::new();
        for (from, to) in fields {
            out.insert((*to).to_owned(), jsv::get_value(Some(entry), from)?);
        }
        Ok(Value::Object(out))
    })
}

fn or_empty(v: Value) -> Value {
    if jsv::is_nullish(Some(&v)) {
        json!([])
    } else {
        v
    }
}

const PLUGIN_DATA_IN: [(&str, &str); 3] =
    [("pluginID", "pluginId"), ("key", "key"), ("value", "value")];
const PLUGIN_DATA_OUT: [(&str, &str); 3] =
    [("pluginId", "pluginID"), ("key", "key"), ("value", "value")];
const RELAUNCH_IN: [(&str, &str); 4] = [
    ("pluginID", "pluginId"),
    ("command", "command"),
    ("message", "message"),
    ("isDeleted", "isDeleted"),
];
const RELAUNCH_OUT: [(&str, &str); 4] = [
    ("pluginId", "pluginID"),
    ("command", "command"),
    ("message", "message"),
    ("isDeleted", "isDeleted"),
];

/// Port of `extractPluginData` (`packages/fig/src/node-change/plugin-data.ts:299`).
pub fn extract_plugin_data(nc: Value) -> Result<Vec<Value>, String> {
    let list = or_empty(jsv::get_value(Some(&nc), "pluginData")?);
    rename_entries(&list, "pluginData", &PLUGIN_DATA_IN)
}

/// Port of `extractPluginRelaunchData` (`packages/fig/src/node-change/plugin-data.ts:315`).
pub fn extract_plugin_relaunch_data(nc: Value) -> Result<Vec<Value>, String> {
    let list = or_empty(jsv::get_value(Some(&nc), "pluginRelaunchData")?);
    rename_entries(&list, "pluginRelaunchData", &RELAUNCH_IN)
}

/// Port of `mergePluginData` (`packages/fig/src/node-change/plugin-data.ts:324`).
pub fn merge_plugin_data(plugin_data: Value) -> Result<Vec<Value>, String> {
    rename_entries(&plugin_data, "pluginData", &PLUGIN_DATA_OUT)
}

/// Port of `serializePluginRelaunchData` (`packages/fig/src/node-change/plugin-data.ts:332`).
pub fn serialize_plugin_relaunch_data(entries: Value) -> Result<Vec<Value>, String> {
    rename_entries(&entries, "entries", &RELAUNCH_OUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_effect_bindings_to_modeled_positions() {
        let bindings =
            json!({ "effects/1/radius": "1:2", "effects/0/color": "3:4", "opacity": "5:6" });
        let effects = json!([{ "type": "REPEAT" }, { "type": "LAYER_BLUR" }]);
        assert_eq!(
            remap_effect_bindings(bindings.clone(), effects.clone()),
            Ok(json!({ "effects/0/radius": "1:2", "opacity": "5:6" }))
        );
        let modeled = json!({ "effects/0/radius": "1:2" });
        assert_eq!(
            remap_effect_bindings_to_raw(modeled, effects),
            Ok(json!({ "effects/1/radius": "1:2" }))
        );
        assert!(remap_effect_bindings(Value::Null, json!([])).is_err());
    }

    #[test]
    fn renames_plugin_data_fields() {
        let nc = json!({ "pluginData": [{ "pluginID": "p", "key": "k", "value": "v" }] });
        assert_eq!(
            extract_plugin_data(nc),
            Ok(vec![json!({ "pluginId": "p", "key": "k", "value": "v" })])
        );
        assert!(merge_plugin_data(json!({})).is_err());
        assert_eq!(extract_plugin_relaunch_data(json!({})), Ok(vec![]));
    }
}
