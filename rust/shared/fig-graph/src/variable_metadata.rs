//! `variableMetadataNodeChange` (`packages/fig/src/node-change/variable/metadata.ts:63`).

use indexmap::IndexMap;
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::variables::Variable;
use scene_graph::types::JsString;

fn rest_field<'a>(rest: &'a [(JsString, JsValue)], key: &str) -> Option<&'a JsValue> {
    let want: Vec<u16> = key.encode_utf16().collect();
    rest.iter().find(|(k, _)| k.0 == want).map(|(_, v)| v)
}

fn rest_string(rest: &[(JsString, JsValue)], key: &str) -> Option<JsString> {
    match rest_field(rest, key) {
        Some(JsValue::String(u)) => Some(JsString(u.clone())),
        _ => None,
    }
}

fn js_value_to_json(value: &JsValue) -> Option<Json> {
    Some(match value {
        JsValue::Null | JsValue::Undefined => Json::Null,
        JsValue::Bool(b) => Json::Bool(*b),
        JsValue::Number(v) => Json::Num(*v),
        JsValue::String(u) => Json::Str(u.clone()),
        JsValue::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(js_value_to_json(item)?);
            }
            Json::Arr(out)
        }
        JsValue::Object(o) => {
            let mut out = Vec::new();
            for (k, v) in o.iter() {
                if !matches!(v, JsValue::Undefined) {
                    out.push((k.to_vec(), js_value_to_json(v)?));
                }
            }
            Json::Obj(out)
        }
        _ => return None,
    })
}

fn extract_raw_plugin_data(rest: &[(JsString, JsValue)]) -> Vec<(String, String, String)> {
    let Some(JsValue::Array(items)) = rest_field(rest, "pluginData") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let JsValue::Object(o) = item else {
            continue;
        };
        let get = |k: &str| match o.get(k) {
            Some(JsValue::String(u)) => Some(String::from_utf16_lossy(u)),
            _ => None,
        };
        if let (Some(pid), Some(key), Some(val)) = (get("pluginId"), get("key"), get("value")) {
            let is_token_key = (pid == "pairdraw" || pid == "open-pencil")
                && matches!(key.as_str(), "token" | "modeConditions" | "modeAttribute");
            if !is_token_key {
                out.push((pid, key, val));
            }
        }
    }
    out
}

fn variable_token_plugin_data(
    variable: &Variable,
    mode_key: &dyn Fn(&JsString) -> String,
) -> Option<(String, String, String)> {
    let unit = rest_string(&variable.rest, "unit").filter(|u| !u.0.is_empty());
    let mut expr_entries: Vec<(Vec<u16>, Json)> = Vec::new();
    if let Some(JsValue::Object(exprs)) = rest_field(&variable.rest, "expressions") {
        for (mode_u16, val) in exprs.iter() {
            let mapped = mode_key(&JsString(mode_u16.to_vec()));
            if let Some(json_val) = js_value_to_json(val) {
                expr_entries.push((mapped.encode_utf16().collect(), json_val));
            }
        }
    }
    if unit.is_none() && expr_entries.is_empty() {
        return None;
    }
    let mut stored: Vec<(Vec<u16>, Json)> = Vec::new();
    if let Some(u) = unit {
        stored.push(("unit".encode_utf16().collect(), Json::Str(u.0)));
    }
    if !expr_entries.is_empty() {
        stored.push((
            "expressions".encode_utf16().collect(),
            Json::Obj(expr_entries),
        ));
    }
    let json = String::from_utf16_lossy(&js_json::stringify(&Json::Obj(stored)));
    Some(("pairdraw".into(), "token".into(), json))
}

fn plugin_data_entries_to_kiwi(entries: Vec<(String, String, String)>) -> Option<JsValue> {
    if entries.is_empty() {
        return None;
    }
    let mut merged: IndexMap<(String, String), String> = IndexMap::new();
    for (pid, key, val) in entries {
        merged.insert((pid, key), val);
    }
    Some(JsValue::Array(
        merged
            .into_iter()
            .map(|((pid, key), val)| {
                let mut o = JsObject::new();
                o.insert("pluginID", JsValue::string(&pid));
                o.insert("key", JsValue::string(&key));
                o.insert("value", JsValue::string(&val));
                JsValue::Object(o)
            })
            .collect(),
    ))
}

/// `variableMetadataNodeChange(variable, modeKey)` (`node-change/variable/metadata.ts:63`).
pub fn variable_metadata_node_change(
    variable: &Variable,
    mode_key: &dyn Fn(&JsString) -> String,
) -> JsObject {
    let mut nc = JsObject::new();
    nc.insert(
        "isPublishable",
        JsValue::Bool(!variable.hidden_from_publishing),
    );
    let scopes = match rest_field(&variable.rest, "scopes") {
        Some(JsValue::Array(arr)) if !arr.is_empty() => arr.clone(),
        _ => vec![JsValue::string("ALL_SCOPES")],
    };
    nc.insert("variableScopes", JsValue::Array(scopes));
    let mut pd_entries = extract_raw_plugin_data(&variable.rest);
    if let Some(tok) = variable_token_plugin_data(variable, mode_key) {
        pd_entries.push(tok);
    }
    nc.insert(
        "pluginData",
        plugin_data_entries_to_kiwi(pd_entries).unwrap_or(JsValue::Undefined),
    );
    if !variable.description.0.is_empty() {
        nc.insert(
            "description",
            JsValue::String(variable.description.0.clone()),
        );
        nc.insert(
            "symbolDescription",
            JsValue::String(variable.description.0.clone()),
        );
    }
    if let Some(JsValue::Object(cs)) = rest_field(&variable.rest, "codeSyntax") {
        let mut cs_entries = Vec::new();
        for (platform, val) in cs.iter() {
            if let JsValue::String(v) = val
                && !v.is_empty()
            {
                let mut entry = JsObject::new();
                entry.insert("platform", JsValue::String(platform.to_vec()));
                entry.insert("value", JsValue::String(v.clone()));
                cs_entries.push(JsValue::Object(entry));
            }
        }
        if !cs_entries.is_empty() {
            let mut cs_obj = JsObject::new();
            cs_obj.insert("entries", JsValue::Array(cs_entries));
            nc.insert("codeSyntax", JsValue::Object(cs_obj));
        }
    }
    nc
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::variables::VarType;
    use scene_graph::types::{Field, Record};

    #[test]
    fn emits_defaults_and_description() {
        let var = Variable {
            id: JsString::from("v:1"),
            name: JsString::from("Primary"),
            type_: VarType::Color,
            collection_id: JsString::from("c:1"),
            values_by_mode: Record(Vec::new()),
            description: JsString::from("Brand"),
            hidden_from_publishing: true,
            deleted: Field::Absent,
            rest: Vec::new(),
        };
        let nc = variable_metadata_node_change(&var, &|m| m.to_string());
        assert_eq!(nc.get("isPublishable"), Some(&JsValue::Bool(false)));
        assert_eq!(nc.get("description"), Some(&JsValue::string("Brand")));
        assert_eq!(nc.get("symbolDescription"), Some(&JsValue::string("Brand")));
        assert_eq!(nc.get("pluginData"), Some(&JsValue::Undefined));
    }
}
