//! The JSON arguments as the commands read them in JavaScript, with V8's wording for a value of
//! the wrong type.

use core_editor::e11::rpc::Args;
use js_value::JsValue;
use js_value::ops::{to_js_string, to_number, truthy};
use scene_graph::types::JsString;
use serde_json::Value;

/// A command's arguments; anything but an object has no members.
pub struct Reader<'a> {
    args: &'a Value,
}

impl<'a> Reader<'a> {
    pub fn new(args: &'a Value) -> Reader<'a> {
        Reader { args }
    }

    fn get(&self, key: &str) -> Option<&'a Value> {
        self.args.as_object()?.get(key)
    }

    /// `args[key] ?? undefined`.
    fn given(&self, key: &str) -> Option<&'a Value> {
        self.get(key).filter(|value| !value.is_null())
    }

    /// `args[key]` where the command reads it only if it is truthy.
    fn truthy(&self, key: &str) -> Option<&'a Value> {
        self.get(key).filter(|value| truthy(&js(value)))
    }

    /// The arguments of `name`, or the message of the error reading them throws.
    pub fn command(&self, name: &str) -> Result<Args, String> {
        let mut out = Args::default();
        match name {
            "tree" => {
                self.pages(&mut out)?;
                self.number(&mut out, "depth")?;
            }
            "find" => {
                self.text(&mut out, "name", "args.name?.toLowerCase")?;
                self.text(&mut out, "type", "args.type?.toUpperCase")?;
                self.pages(&mut out)?;
                self.number(&mut out, "limit")?;
            }
            "query" => {
                self.pages(&mut out)?;
                if let Some(Value::String(selector)) = self.get("selector") {
                    out.text
                        .push(("selector", JsString::from(selector.as_str())));
                }
                // The default of a parameter: `null` is a limit of 0.
                if let Some(limit) = self.get("limit") {
                    out.nums.push(("limit", to_number(&js(limit))?));
                }
            }
            "node" => {
                if let Some(id) = self.get("id") {
                    untyped(&mut out, "id", id)?;
                }
            }
            "variables" => {
                self.text(&mut out, "type", "args.type?.toUpperCase")?;
                self.text(&mut out, "collection", "args.collection?.toLowerCase")?;
            }
            "tokens" => self.tokens(&mut out)?,
            "analyze_colors" => {
                out.flags
                    .push(("similar", self.truthy("similar").is_some()));
                self.number(&mut out, "threshold")?;
            }
            "analyze_clusters" => {
                for key in ["minSize", "minCount", "limit"] {
                    self.number(&mut out, key)?;
                }
            }
            "analyze_overlaps" => self.overlaps(&mut out)?,
            _ => {}
        }
        Ok(out)
    }

    /// `page_id` and `page`, compared with `===`: another type names no page.
    fn pages(&self, out: &mut Args) -> Result<(), String> {
        for key in ["page_id", "page"] {
            if let Some(value) = self.given(key) {
                untyped(out, key, value)?;
            }
        }
        Ok(())
    }

    /// `args[key] ?? fallback` where it is compared with a number.
    fn number(&self, out: &mut Args, key: &'static str) -> Result<(), String> {
        if let Some(value) = self.given(key) {
            out.nums.push((key, to_number(&js(value))?));
        }
        Ok(())
    }

    /// `args[key]?.method()`, `call` being its text.
    fn text(&self, out: &mut Args, key: &'static str, call: &str) -> Result<(), String> {
        match self.given(key) {
            None => Ok(()),
            Some(Value::String(text)) => {
                out.text.push((key, JsString::from(text.as_str())));
                Ok(())
            }
            Some(_) => Err(format!("{call} is not a function")),
        }
    }

    /// `if (!raw) return undefined; raw.method()`, `call` being its text.
    fn truthy_text(&self, out: &mut Args, key: &'static str, call: &str) -> Result<(), String> {
        match self.truthy(key) {
            None => Ok(()),
            Some(_) => self.text(out, key, call),
        }
    }

    fn tokens(&self, out: &mut Args) -> Result<(), String> {
        match self.truthy("format") {
            None => {}
            Some(Value::String(format)) => {
                out.text.push(("format", JsString::from(format.as_str())));
                if format == "dtcg" {
                    return Ok(());
                }
                if format != "css" && format != "tailwind" {
                    // The command words this error, before it reads the type.
                    return Ok(());
                }
            }
            Some(other) => {
                let format = String::from_utf16_lossy(&to_js_string(&js(other))?);
                return Err(format!(
                    "Unknown token format: {format}. Use css, tailwind, or dtcg."
                ));
            }
        }
        self.truthy_text(out, "type", "value.toUpperCase")?;
        if let Some(Value::String(collection)) = self.get("collection") {
            out.text
                .push(("collection", JsString::from(collection.as_str())));
        }
        Ok(())
    }

    /// The message `tokens` rejects with for a collection of another type, which only the
    /// stylesheet formats read.
    pub fn bad_collection(&self) -> Option<String> {
        if self.get("format").and_then(Value::as_str) == Some("dtcg") {
            return None;
        }
        self.given("collection")
            .filter(|value| !value.is_string())
            .map(|_| "options.collection?.toLowerCase is not a function".to_owned())
    }

    fn overlaps(&self, out: &mut Args) -> Result<(), String> {
        self.truthy_text(out, "scope", "raw.trim")?;
        self.truthy_text(out, "category", "raw.split")?;
        self.truthy_text(out, "severity", "raw.trim")?;
        for key in ["min_area", "min_ratio", "limit"] {
            // `Number(args[key])`, of `null` too.
            if let Some(value) = self.get(key) {
                out.nums.push((key, to_number(&js(value))?));
            }
        }
        for key in ["include_hidden", "include_locked", "include_absolute"] {
            out.flags
                .push((key, self.get(key) == Some(&Value::Bool(true))));
        }
        self.text(out, "page", "args.page?.trim")?;
        self.text(out, "page_id", "args.page_id?.trim")?;
        if let Some(Value::String(types)) = self.get("type") {
            out.text.push(("type", JsString::from(types.as_str())));
        }
        Ok(())
    }

    /// Whether `analyze_overlaps` throws once it reads `type`, with a page to scan.
    pub fn bad_node_types(&self) -> bool {
        self.truthy("type").is_some_and(|value| !value.is_string())
    }

    /// The error `query` reports for a selector of another type, when it is not the empty
    /// selector's.
    pub fn selector_error(&self) -> Option<Vec<u16>> {
        let selector = js(self.truthy("selector")?);
        if !matches!(selector, JsValue::Number(_) | JsValue::Bool(_)) {
            return None;
        }
        let shown = String::from_utf16_lossy(&to_js_string(&selector).ok()?);
        let text =
            format!("XPath error: Cannot use 'in' operator to search for 'nodeType' in {shown}");
        Some(text.encode_utf16().collect())
    }
}

/// An id or a page name, of any type.
fn untyped(out: &mut Args, key: &'static str, value: &Value) -> Result<(), String> {
    let value = js(value);
    out.text.push((key, JsString(to_js_string(&value)?)));
    if !matches!(value, JsValue::String(_)) {
        out.untyped.push((key, truthy(&value)));
    }
    Ok(())
}

/// A JSON value as JavaScript holds it. An object is only ever converted to text or a number,
/// which its members do not change.
fn js(value: &Value) -> JsValue {
    match value {
        Value::Null => JsValue::Null,
        Value::Bool(b) => JsValue::Bool(*b),
        Value::Number(n) => JsValue::Number(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => JsValue::string(text),
        Value::Array(items) => JsValue::Array(items.iter().map(js).collect()),
        Value::Object(_) => JsValue::Object(js_value::JsObject::default()),
    }
}
