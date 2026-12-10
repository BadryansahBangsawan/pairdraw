//! Token sources: `token-sources/` (slice S3). The code a document's variables are linked to,
//! kept in Pairdraw's plugin data on the document node.
//!
//! A link is the output of the TS `tokenSourceSchema`, held as the plain object it is: the
//! functions copy and rewrite its records as `Object.entries` and object spreads do.
//!
//! Not mirrored: `modes[name]` lookups that land on `Object.prototype` members in TS (a
//! collection named `constructor`, say) read only own keys here.

use js_value::{JsObject, JsValue};

use super::Graph;
use super::plugin_data::schema::{Obj, picklist, record};
use super::plugin_data::{
    PluginDataField, PluginDataRole, node_entries, read_plugin_data, with_plugin_data,
};
use crate::scene::GraphResult;
use crate::types::PluginDataEntry;

/// `PAIRDRAW_PLUGIN_DATA.tokenSources` (plugin-data/fields.ts).
pub const TOKEN_SOURCES: PluginDataField = PluginDataField::json(
    "tokenSources",
    PluginDataRole::Bookkeeping,
    token_sources_schema,
);

fn string_of(value: &JsValue) -> Option<&[u16]> {
    match value {
        JsValue::String(s) => Some(s),
        _ => None,
    }
}

/// `v.pipe(v.string(), v.nonEmpty()?, v.maxLength(max))`.
fn bounded(value: &JsValue, non_empty: bool, max: usize) -> Option<JsValue> {
    let s = string_of(value)?;
    (s.len() <= max && (!non_empty || !s.is_empty())).then(|| value.clone())
}

fn any_string(value: &JsValue) -> Option<JsValue> {
    string_of(value).map(|_| value.clone())
}

/// `/^(?:[/\\~]|[a-z][\w+.-]*:)/i`: a path that names a place on its own.
fn is_absolute(path: &[u16]) -> bool {
    let ascii = |u: u16| u8::try_from(u).ok();
    let Some(first) = path.first().copied().and_then(ascii) else {
        return false;
    };
    if matches!(first, b'/' | b'\\' | b'~') {
        return true;
    }
    if !first.is_ascii_alphabetic() {
        return false;
    }
    for &u in &path[1..] {
        match ascii(u) {
            Some(b':') => return true,
            Some(c) if c.is_ascii_alphanumeric() || matches!(c, b'_' | b'+' | b'.' | b'-') => {}
            _ => return false,
        }
    }
    false
}

/// `relativeTokenPathSchema` (schema.ts:8).
pub fn is_relative_token_path(value: &JsValue) -> bool {
    string_of(value).is_some_and(|s| !s.is_empty() && s.len() <= 1024 && !is_absolute(s))
}

fn relative_path(value: &JsValue) -> Option<JsValue> {
    is_relative_token_path(value).then(|| value.clone())
}

/// Valibot's `ISO_TIMESTAMP_REGEX`:
/// `^\d{4}-(?:0[1-9]|1[0-2])-(?:[12]\d|0[1-9]|3[01])[T ](?:0\d|1\d|2[0-3])(?::[0-5]\d){2}`
/// `(?:\.\d{1,9})?(?:Z| ?[+-](?:0\d|1\d|2[0-3])(?::?[0-5]\d)?)$`.
fn is_iso_timestamp(s: &[u16]) -> bool {
    struct At<'a>(&'a [u16], usize);
    impl At<'_> {
        fn peek(&self) -> Option<u8> {
            self.0.get(self.1).and_then(|&u| u8::try_from(u).ok())
        }
        fn eat(&mut self, f: impl Fn(u8) -> bool) -> Option<u8> {
            let c = self.peek().filter(|&c| f(c))?;
            self.1 += 1;
            Some(c)
        }
        fn digit(&mut self) -> Option<u8> {
            self.eat(|c| c.is_ascii_digit()).map(|c| c - b'0')
        }
        fn pair(&mut self) -> Option<u8> {
            Some(self.digit()? * 10 + self.digit()?)
        }
        fn hour(&mut self) -> Option<()> {
            (self.pair()? <= 23).then_some(())
        }
        fn minute(&mut self) -> Option<()> {
            let tens = self.digit()?;
            self.digit()?;
            (tens <= 5).then_some(())
        }
    }
    let mut at = At(s, 0);
    let mut run = || -> Option<()> {
        for _ in 0..4 {
            at.digit()?;
        }
        at.eat(|c| c == b'-')?;
        let month = at.pair()?;
        if !(1..=12).contains(&month) {
            return None;
        }
        at.eat(|c| c == b'-')?;
        let day = at.pair()?;
        if !(1..=31).contains(&day) {
            return None;
        }
        at.eat(|c| c == b'T' || c == b' ')?;
        at.hour()?;
        for _ in 0..2 {
            at.eat(|c| c == b':')?;
            at.minute()?;
        }
        if at.eat(|c| c == b'.').is_some() {
            at.digit()?;
            let mut n = 1;
            while n < 9 && at.digit().is_some() {
                n += 1;
            }
        }
        if at.eat(|c| c == b'Z').is_none() {
            at.eat(|c| c == b' ');
            at.eat(|c| c == b'+' || c == b'-')?;
            at.hour()?;
            let colon = at.eat(|c| c == b':').is_some();
            if at.peek().is_some() || colon {
                at.minute()?;
            }
        }
        (at.1 == at.0.len()).then_some(())
    };
    run().is_some()
}

fn iso_timestamp(value: &JsValue) -> Option<JsValue> {
    string_of(value)
        .filter(|s| is_iso_timestamp(s))
        .map(|_| value.clone())
}

fn string_record(value: &JsValue) -> Option<JsValue> {
    record(value, any_string)
}

fn nested_record(value: &JsValue) -> Option<JsValue> {
    record(value, string_record)
}

/// `tokenSourceSchema` (schema.ts:20).
pub fn token_source_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("id", |v| bounded(v, true, 64))?
        .req("kind", |v| picklist(v, &["css", "folder", "dtcg"]))?
        .req("name", |v| bounded(v, false, 256))?
        .opt("path", relative_path)?
        .opt("syncedAt", iso_timestamp)?
        .req("snapshot", nested_record)?
        .opt("names", string_record)?
        .opt("currentNames", string_record)?
        .opt("modes", nested_record)?
        .end()
}

/// `tokenSourcesSchema` (schema.ts:58): the links that read, the others left out.
pub fn token_sources_schema(value: &JsValue) -> Option<JsValue> {
    let JsValue::Array(items) = value else {
        return None;
    };
    Some(JsValue::Array(
        items.iter().filter_map(token_source_schema).collect(),
    ))
}

/// `readTokenSources(graph)` (document.ts:17).
pub fn read_token_sources(graph: &Graph) -> Vec<JsValue> {
    match read_plugin_data(node_entries(graph, graph.root_id()), &TOKEN_SOURCES) {
        Some(JsValue::Array(items)) => items,
        _ => Vec::new(),
    }
}

fn object_of(value: Option<&JsValue>) -> Option<&JsObject> {
    match value {
        Some(JsValue::Object(object)) => Some(object),
        _ => None,
    }
}

fn entries(value: Option<&JsValue>) -> Vec<(Vec<u16>, JsValue)> {
    object_of(value).map_or_else(Vec::new, |object| {
        object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect()
    })
}

/// `rekeyTokenSources(graph, sources)` (document.ts:28).
pub fn rekey_token_sources(graph: &Graph, sources: &[JsValue]) -> Vec<JsValue> {
    let vars = graph.vars();
    let collection_by_name = |name: &[u16]| {
        vars.collections()
            .values()
            .rfind(|collection| collection.name.0 == name)
    };
    let mut variables_by_key: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
    for variable in vars.variables().values() {
        if let Some(collection) = vars.collections().get(&variable.collection_id) {
            let mut key = collection.name.0.clone();
            key.push(u16::from(b'/'));
            key.extend_from_slice(&variable.name.0);
            match variables_by_key.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = variable.id.0.clone(),
                None => variables_by_key.push((key, variable.id.0.clone())),
            }
        }
    }
    let current_mode_id = |collection_name: &[u16], mode_id: &[u16], modes: Option<&JsValue>| {
        let name = object_of(modes)
            .and_then(|m| object_of(m.get(collection_name)))
            .and_then(|by_mode| by_mode.get(mode_id))
            .and_then(string_of);
        let Some(name) = name else {
            return mode_id.to_vec();
        };
        collection_by_name(collection_name)
            .and_then(|c| c.modes.iter().find(|mode| mode.name.0 == name))
            .map_or_else(|| mode_id.to_vec(), |mode| mode.mode_id.0.clone())
    };
    sources
        .iter()
        .map(|source| {
            let Some(fields) = object_of(Some(source)) else {
                return source.clone();
            };
            let mut ids: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
            let keyed = fields.get("currentNames").or_else(|| fields.get("names"));
            for (id, key) in entries(keyed) {
                let Some(key) = string_of(&key) else { continue };
                if let Some((_, current)) = variables_by_key.iter().find(|(k, _)| k == key) {
                    match ids.iter_mut().find(|(i, _)| *i == id) {
                        Some(entry) => entry.1 = current.clone(),
                        None => ids.push((id, current.clone())),
                    }
                }
            }
            if ids.is_empty() {
                return source.clone();
            }
            let new_id = |id: &[u16]| {
                ids.iter()
                    .find(|(i, _)| i == id)
                    .map_or_else(|| id.to_vec(), |(_, c)| c.clone())
            };
            let modes = fields.get("modes");
            let collection_of = |id: &[u16]| {
                vars.variables()
                    .get(&crate::types::JsString(id.to_vec()))
                    .and_then(|v| vars.collections().get(&v.collection_id))
                    .map(|c| c.name.0.clone())
            };
            let mut snapshot = JsObject::new();
            for (old_id, values) in entries(fields.get("snapshot")) {
                let id = new_id(&old_id);
                let collection = collection_of(&id).filter(|name| !name.is_empty());
                let mut merged = object_of(snapshot.get(id.as_slice()))
                    .cloned()
                    .unwrap_or_default();
                for (mode_id, signature) in entries(Some(&values)) {
                    let key = match &collection {
                        Some(name) => current_mode_id(name, &mode_id, modes),
                        None => mode_id,
                    };
                    merged.insert(key.as_slice(), signature);
                }
                snapshot.insert(id.as_slice(), JsValue::Object(merged));
            }
            let mut names = JsObject::new();
            for (id, key) in entries(fields.get("names")) {
                names.insert(new_id(&id).as_slice(), key);
            }
            let mut out = fields.clone();
            out.insert("snapshot", JsValue::Object(snapshot));
            out.insert("names", JsValue::Object(names));
            if modes.is_some() {
                let mut rekeyed = JsObject::new();
                for (collection_name, by_mode) in entries(modes) {
                    let mut inner = JsObject::new();
                    for (mode_id, name) in entries(Some(&by_mode)) {
                        inner.insert(
                            current_mode_id(&collection_name, &mode_id, modes).as_slice(),
                            name,
                        );
                    }
                    rekeyed.insert(collection_name.as_slice(), JsValue::Object(inner));
                }
                out.insert("modes", JsValue::Object(rekeyed));
            }
            JsValue::Object(out)
        })
        .collect()
}

/// `tokenSourcesPluginData(graph, sources)` (document.ts:94): the document node's entries with
/// `sources` as its links; a path that is not relative is dropped from its link.
pub fn token_sources_plugin_data(
    graph: &Graph,
    sources: &[JsValue],
) -> GraphResult<Vec<PluginDataEntry>> {
    let stored: Vec<JsValue> = sources
        .iter()
        .map(|source| {
            let JsValue::Object(fields) = source else {
                return source.clone();
            };
            let mut rest = fields.clone();
            match rest.remove("path") {
                Some(JsValue::Undefined) | None => JsValue::Object(rest),
                Some(path) if is_relative_token_path(&path) => {
                    rest.insert("path", path);
                    JsValue::Object(rest)
                }
                Some(_) => JsValue::Object(rest),
            }
        })
        .collect();
    let entries = node_entries(graph, graph.root_id()).unwrap_or_default();
    let value = (!stored.is_empty()).then_some(JsValue::Array(stored));
    with_plugin_data(Some(entries), &TOKEN_SOURCES, value.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn iso_timestamps_follow_valibot() {
        for ok in [
            "2026-12-10T18:00:00Z",
            "2026-12-10 18:00:00.123456789+07:00",
            "2026-01-31T23:59:59 -0530",
            "2026-02-29T00:00:00+07",
        ] {
            assert!(is_iso_timestamp(&units(ok)), "{ok}");
        }
        for bad in [
            "2026-13-10T18:00:00Z",
            "2026-12-10T24:00:00Z",
            "2026-12-10T18:00Z",
            "2026-12-10T18:00:00.1234567890Z",
            "2026-12-10T18:00:00+07:",
            "2026-12-10T18:00:00",
            "2026-12-00T18:00:00Z",
        ] {
            assert!(!is_iso_timestamp(&units(bad)), "{bad}");
        }
    }

    #[test]
    fn absolute_paths_are_refused() {
        for bad in ["/a", "\\\\share", "~/x", "C:\\x", "file:x", "a+b.c-d:"] {
            assert!(is_absolute(&units(bad)), "{bad}");
        }
        for ok in ["tokens.css", "a/b:c", "1:x", "_a:"] {
            assert!(!is_absolute(&units(ok)), "{ok}");
        }
    }
}
