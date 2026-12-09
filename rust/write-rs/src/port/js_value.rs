//! `String()`, property reads and `formatStyle` as JavaScript runs them, from the `style-rs`
//! port of `packages/drawio/src/style.ts`.

use serde_json::{Value, json};

use crate::js;

/// The array index a key names, which V8 orders before the other keys.
pub(super) fn index_key(key: &str) -> Option<u32> {
    let n = key.parse::<u32>().ok()?;
    (n != u32::MAX && n.to_string() == key).then_some(n)
}

pub(super) fn marker(v: &Value) -> Option<(&str, &Value)> {
    let (k, inner) = v.as_object().filter(|o| o.len() == 1)?.iter().next()?;
    k.starts_with('$').then_some((k.as_str(), inner))
}

/// The array or object a value holds: byte arrays and escaped objects unwrapped, while the other
/// markers (numbers, `undefined`, ...) hold neither.
pub(super) fn inner(v: &Value) -> &Value {
    match marker(v) {
        Some(("$bytes" | "$buffer" | "$object", inner)) => inner,
        Some(_) => &Value::Null,
        None => v,
    }
}

/// What indexing reads: a string's UTF-16 units, or an array's elements.
pub(super) fn elements(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::String(s) => Some(s.encode_utf16().map(|u| js::utf16_string(&[u])).collect()),
        _ => inner(v).as_array().cloned(),
    }
}

pub(super) fn nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

/// `String(v)`; inside an array, `null` and `undefined` print as nothing.
pub(super) fn to_js_string(v: &Value, in_array: bool) -> String {
    if let Some(n) = js::as_number(v) {
        return js::number_to_string(n);
    }
    if let Some(items) = inner(v).as_array() {
        let parts: Vec<String> = items.iter().map(|i| to_js_string(i, true)).collect();
        return parts.join(",");
    }
    match (v, marker(v)) {
        _ if in_array && nullish(v) => String::new(),
        (Value::Null, _) => "null".into(),
        (_, Some(("$undefined", _))) => "undefined".into(),
        (Value::Bool(b), _) => b.to_string(),
        _ => js::string_units(v).map_or("[object Object]".into(), |u| String::from_utf16_lossy(&u)),
    }
}

/// `v[key]`, `undefined` when it has no such property.
pub(super) fn get(v: &Value, key: &str) -> Result<Value, String> {
    if nullish(v) {
        let what = if v.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    let found = match (elements(v), key) {
        (Some(list), "length") => Some(js::number(list.len() as f64)),
        // `Array.prototype.values`, a function; strings have none.
        (Some(_), "values") if !v.is_string() => Some(json!({ "length": 0, "name": "values" })),
        (Some(list), _) => index_key(key).and_then(|i| list.get(i as usize).cloned()),
        (None, _) => inner(v).as_object().and_then(|o| o.get(key)).cloned(),
    };
    Ok(found.unwrap_or_else(js::undefined))
}

/// Port of `formatStyle` (`packages/drawio/src/style.ts:17`).
pub fn format_style(arg0: Value) -> Result<String, String> {
    let (names, values) = (get(&arg0, "names")?, get(&arg0, "values")?);
    if nullish(&values) {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    let object = inner(&values).as_object().cloned().unwrap_or_default();
    let entries: Vec<(String, Value)> = match elements(&values) {
        Some(list) => (0..).map(|i: usize| i.to_string()).zip(list).collect(),
        None => object.into_iter().collect(),
    };
    let pairs = (entries.iter().filter(|(_, v)| !js::is_undefined(v)))
        .map(|(k, v)| format!("{k}={}", to_js_string(v, false)));
    let parts: Vec<String> = match (&names, inner(&names).as_array()) {
        (Value::String(s), _) => s.chars().map(String::from).collect(),
        (_, Some(items)) => items.iter().map(|v| to_js_string(v, false)).collect(),
        _ => return Err("TypeError: names is not iterable".into()),
    };
    Ok(parts.into_iter().chain(pairs).map(|p| p + ";").collect())
}
