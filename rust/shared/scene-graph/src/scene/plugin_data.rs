//! Plugin data fields: `plugin-data/` (slice S5). A field reads and writes one Pairdraw key of a
//! node's `pluginData`; values are [`JsValue`]s as Valibot outputs them.
//!
//! - [`PluginDataField::json`] stores JSON and decodes it with a [`schema::Decode`]; a slice
//!   that owns a schema (comments, S2) builds its field with it.
//! - [`fields`] holds the `PAIRDRAW_PLUGIN_DATA` fields ported so far, and [`KEYS`] every key
//!   with its role.

pub mod schema;

use js_value::JsValue;

use super::{Graph, GraphResult};
use crate::types::{Field, JsString, NodeField, NodePatch, PluginDataEntry, Slot};

/// `PAIRDRAW_PLUGIN_ID` (field.ts:6).
pub const PAIRDRAW_PLUGIN_ID: &str = "pairdraw";
/// `LEGACY_PLUGIN_ID` (field.ts:12).
const LEGACY_PLUGIN_ID: &str = "open-pencil";

/// `PluginDataRole` (field.ts:22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginDataRole {
    Content,
    Format,
    Bookkeeping,
}

#[derive(Clone, Copy, Debug)]
enum Codec {
    Json(schema::Decode),
    Text(&'static [&'static str]),
}

/// `PluginDataField<T>` (field.ts:31).
#[derive(Clone, Copy, Debug)]
pub struct PluginDataField {
    pub key: &'static str,
    pub role: PluginDataRole,
    codec: Codec,
}

impl PluginDataField {
    /// `jsonPluginDataField(key, role, schema)` (field.ts:41).
    pub const fn json(key: &'static str, role: PluginDataRole, schema: schema::Decode) -> Self {
        Self {
            key,
            role,
            codec: Codec::Json(schema),
        }
    }

    /// `textPluginDataField(key, role, values)` (field.ts:59).
    pub const fn text(
        key: &'static str,
        role: PluginDataRole,
        values: &'static [&'static str],
    ) -> Self {
        Self {
            key,
            role,
            codec: Codec::Text(values),
        }
    }

    /// `field.decode(value)`: the stored value, or `None` when missing or invalid.
    pub fn decode(&self, value: Option<&JsString>) -> Option<JsValue> {
        let value = value?;
        match self.codec {
            Codec::Json(decode) => decode(&schema::parse_json(&value.0)?),
            Codec::Text(values) => schema::picklist(&JsValue::String(value.0.clone()), values),
        }
    }

    /// `field.encode(value)`: JSON text, or a text field's string itself.
    pub fn encode(&self, value: &JsValue) -> JsString {
        match (self.codec, value) {
            (Codec::Text(_), JsValue::String(s)) => JsString(s.clone()),
            _ => JsString(schema::stringify(value)),
        }
    }
}

/// The entries of `node.pluginData`, `None` when the node or its field is missing.
pub fn node_entries<'g>(graph: &'g Graph, id: &JsString) -> Option<&'g [PluginDataEntry]> {
    graph.node(id)?.plugin_data.value().map(Vec::as_slice)
}

/// `isPluginDataEntry(entry, field)` (field.ts:76).
pub fn is_plugin_data_entry(entry: &PluginDataEntry, key: &str) -> bool {
    (entry.plugin_id == *PAIRDRAW_PLUGIN_ID || entry.plugin_id == *LEGACY_PLUGIN_ID)
        && entry.key == *key
}

/// `hasPluginData(entries, field)` (field.ts:83).
pub fn has_plugin_data(entries: Option<&[PluginDataEntry]>, key: &str) -> bool {
    entries.is_some_and(|e| e.iter().any(|entry| is_plugin_data_entry(entry, key)))
}

/// `readPluginData(entries, field)` (field.ts:90).
pub fn read_plugin_data(
    entries: Option<&[PluginDataEntry]>,
    field: &PluginDataField,
) -> Option<JsValue> {
    let entry = entries?
        .iter()
        .find(|entry| is_plugin_data_entry(entry, field.key))?;
    field.decode(Some(&entry.value))
}

/// `readAllPluginData(entries, field)` (field.ts:98).
pub fn read_all_plugin_data(
    entries: Option<&[PluginDataEntry]>,
    field: &PluginDataField,
) -> Vec<JsValue> {
    entries
        .unwrap_or_default()
        .iter()
        .filter(|entry| is_plugin_data_entry(entry, field.key))
        .filter_map(|entry| field.decode(Some(&entry.value)))
        .collect()
}

/// `pluginDataEntry(field, value)` (field.ts:109).
pub fn plugin_data_entry(field: &PluginDataField, value: &JsValue) -> PluginDataEntry {
    PluginDataEntry {
        key: field.key.into(),
        plugin_id: PAIRDRAW_PLUGIN_ID.into(),
        value: field.encode(value),
    }
}

/// What `entries.filter` throws on `undefined` entries.
fn no_entries() -> String {
    "TypeError: Cannot read properties of undefined (reading 'filter')".into()
}

/// `withoutPluginData(entries, fields)` (field.ts:114); `undefined` entries throw.
pub fn without_plugin_data(
    entries: Option<&[PluginDataEntry]>,
    keys: &[&str],
) -> GraphResult<Vec<PluginDataEntry>> {
    Ok(entries
        .ok_or_else(no_entries)?
        .iter()
        .filter(|entry| !keys.iter().any(|key| is_plugin_data_entry(entry, key)))
        .cloned()
        .collect())
}

/// `withPluginData(entries, field, value)` (field.ts:122); `None` removes the field.
pub fn with_plugin_data(
    entries: Option<&[PluginDataEntry]>,
    field: &PluginDataField,
    value: Option<&JsValue>,
) -> GraphResult<Vec<PluginDataEntry>> {
    with_all_plugin_data(
        entries,
        field,
        value.map(std::slice::from_ref).unwrap_or_default(),
    )
}

/// `withAllPluginData(entries, field, values)` (field.ts:131).
pub fn with_all_plugin_data(
    entries: Option<&[PluginDataEntry]>,
    field: &PluginDataField,
    values: &[JsValue],
) -> GraphResult<Vec<PluginDataEntry>> {
    let mut out = without_plugin_data(entries, &[field.key])?;
    out.extend(values.iter().map(|value| plugin_data_entry(field, value)));
    Ok(out)
}

impl Graph {
    /// `graph.updateNode(id, { pluginData: entries })`.
    pub(crate) fn set_plugin_data(
        &mut self,
        id: &JsString,
        entries: Vec<PluginDataEntry>,
    ) -> GraphResult<()> {
        self.update_node(
            id,
            NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))]),
        )
    }

    /// The document node's entries (`graph.getNode(graph.rootId)?.pluginData`).
    pub(crate) fn root_entries(&self) -> Option<&[PluginDataEntry]> {
        node_entries(self, &self.root_id)
    }

    /// Writes `value` (or removes the field) on the document node, as `writeStatusWorkflow` and
    /// `writeDesignMemory` do; nothing without a document node.
    pub(crate) fn write_root_plugin_data(
        &mut self,
        field: &PluginDataField,
        value: Option<&JsValue>,
    ) -> GraphResult<()> {
        let root = self.root_id.clone();
        let Some(node) = self.nodes.get(&root) else {
            return Ok(());
        };
        let entries = match &node.plugin_data {
            Field::Value(entries) => Some(entries.as_slice()),
            Field::Absent | Field::Undefined => None,
        };
        let next = with_plugin_data(entries, field, value)?;
        self.set_plugin_data(&root, next)
    }
}

const DIRECTIONS: &[&str] = &["AUTO", "LTR", "RTL"];

/// `isCitedPage(value)` (schema.ts:12): an http or https URL with a host, as `new URL` parses it.
fn is_cited_page(value: &[u16]) -> bool {
    let text = String::from_utf16_lossy(value);
    let cited = |url: &url::Url| {
        matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|h| !h.is_empty())
    };
    match url::Url::parse(&text) {
        Ok(url) => cited(&url),
        // Node's URL parser (Ada) checks Punycode only in a host that is not all ASCII once
        // percent-decoded, so `xn--` labels that do not decode still parse there. Read them as
        // plain labels; a host that held other characters comes back with `xn--` labels of its
        // own and keeps the failure.
        Err(url::ParseError::IdnaError) => {
            let plain = replace_ascii_case_insensitive(&text, "xn--", "xa--");
            url::Url::parse(&plain)
                .is_ok_and(|url| cited(&url) && !url.host_str().is_some_and(|h| h.contains("xn--")))
        }
        Err(_) => false,
    }
}

/// `text` with every ASCII-case-insensitive `from` replaced by `to`.
fn replace_ascii_case_insensitive(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.to_ascii_lowercase().find(from) {
        out.push_str(&rest[..at]);
        out.push_str(to);
        rest = &rest[at + from.len()..];
    }
    out.push_str(rest);
    out
}

/// `n` ASCII digits at `at`.
fn digits(s: &[u16], at: usize, n: usize) -> Option<u32> {
    let part = s.get(at..at + n)?;
    part.iter().try_fold(0, |acc, u| {
        let d = char::from_u32(u32::from(*u))?.to_digit(10)?;
        matches!(*u, 0x30..=0x39).then_some(acc * 10 + d)
    })
}

/// Valibot's `ISO_TIMESTAMP_REGEX`: `YYYY-MM-DD[T ]HH:MM:SS[.f{1,9}](Z| ?[+-]HH[[:]MM])`.
fn is_iso_timestamp(s: &[u16]) -> bool {
    let is = |at: usize, c: u8| s.get(at) == Some(&u16::from(c));
    let date = digits(s, 0, 4).is_some()
        && is(4, b'-')
        && digits(s, 5, 2).is_some_and(|m| (1..=12).contains(&m))
        && is(7, b'-')
        && digits(s, 8, 2).is_some_and(|d| (1..=31).contains(&d))
        && (is(10, b'T') || is(10, b' '))
        && digits(s, 11, 2).is_some_and(|h| h <= 23)
        && is(13, b':')
        && digits(s, 14, 2).is_some_and(|m| m <= 59)
        && is(16, b':')
        && digits(s, 17, 2).is_some_and(|m| m <= 59);
    if !date {
        return false;
    }
    let mut at = 19;
    if is(at, b'.') {
        let n = s[at + 1..]
            .iter()
            .take_while(|u| matches!(**u, 0x30..=0x39))
            .count();
        if !(1..=9).contains(&n) {
            return false;
        }
        at += 1 + n;
    }
    let rest = &s[at.min(s.len())..];
    if rest == [u16::from(b'Z')] {
        return true;
    }
    let rest = rest.strip_prefix(&[u16::from(b' ')]).unwrap_or(rest);
    let Some((sign, rest)) = rest.split_first() else {
        return false;
    };
    if *sign != u16::from(b'+') && *sign != u16::from(b'-') {
        return false;
    }
    if !digits(rest, 0, 2).is_some_and(|h| h <= 23) {
        return false;
    }
    let minutes = &rest[2..];
    let minutes = minutes.strip_prefix(&[u16::from(b':')]).unwrap_or(minutes);
    match minutes.len() {
        0 => rest.len() == 2,
        2 => digits(minutes, 0, 2).is_some_and(|m| m <= 59),
        _ => false,
    }
}

/// `webCitationSchema` (schema.ts:25).
pub fn web_citation_schema(value: &JsValue) -> Option<JsValue> {
    schema::Obj::new(value)?
        .req("url", |v| {
            let text = schema::trim(schema::string(v)?);
            (text.len() <= 2048 && is_cited_page(text)).then(|| JsValue::String(text.to_vec()))
        })?
        .req("title", |v| schema::trimmed_text(v, 300))?
        .req("quote", |v| {
            let text = schema::trim(schema::string(v)?);
            (text.len() <= 2000).then(|| JsValue::String(text.to_vec()))
        })?
        .req("readAt", |v| {
            schema::string(v)
                .filter(|s| is_iso_timestamp(s))
                .map(|_| v.clone())
        })?
        .end()
}

/// `readWebCitation(node)` (citation.ts:11).
pub fn read_web_citation(entries: Option<&[PluginDataEntry]>) -> Option<JsValue> {
    read_plugin_data(entries, &fields::WEB_CITATION)
}

/// `withWebCitation(node, citation)` (citation.ts:19): `Ok(None)` when the citation is invalid,
/// and a falsy citation removes it.
pub fn with_web_citation(
    entries: Option<&[PluginDataEntry]>,
    citation: Option<&JsValue>,
) -> GraphResult<Option<Vec<PluginDataEntry>>> {
    let citation = citation.filter(|c| js_value::ops::truthy(c));
    let Some(citation) = citation else {
        return with_plugin_data(entries, &fields::WEB_CITATION, None).map(Some);
    };
    match web_citation_schema(citation) {
        None => Ok(None),
        Some(parsed) => with_plugin_data(entries, &fields::WEB_CITATION, Some(&parsed)).map(Some),
    }
}

/// The ported `PAIRDRAW_PLUGIN_DATA` fields (fields.ts:129).
pub mod fields {
    use js_value::JsValue;

    use super::PluginDataField as F;
    use super::PluginDataRole::{Bookkeeping, Content, Format};
    use super::{DIRECTIONS, schema};
    use crate::scene::{agent_notes, behaviours, color, design_memory, icons, script, statuses};

    pub const TEXT_DIRECTION: F = F::text("textDirection", Format, DIRECTIONS);
    pub const LAYOUT_DIRECTION: F = F::text("layoutDirection", Format, DIRECTIONS);
    pub const PRIMARY_AXIS_ALIGN: F = F::text("primaryAxisAlign", Format, &["SPACE_AROUND"]);
    pub const NODE_TYPE: F = F::text("nodeType", Format, &["COMPONENT_SET", "SCRIPT"]);
    /// `FIG_COMPRESSIONS` (fig-compression.ts).
    pub const FIG_COMPRESSION: F = F::text(
        "figCompression",
        Bookkeeping,
        &["fast", "smaller", "smallest"],
    );
    pub const STATUSES: F = F::json("statuses", Bookkeeping, statuses::status_workflow_schema);
    pub const DESIGN_MEMORY: F = F::json(
        "designMemory",
        Bookkeeping,
        design_memory::design_memory_schema,
    );
    pub const STATUS: F = F::json("status", Format, schema::non_empty);
    pub const OKHCL: F = F::json("okhcl", Content, color::okhcl_schema);
    pub const BEHAVIOUR: F = F::json("behaviour", Content, behaviours::behaviour_schema);
    pub const ICON: F = F::json("icon", Content, icons::icon_schema);
    pub const ICON_TINT: F = F::json("iconTint", Content, icons::icon_tint_schema);
    pub const WEB_CITATION: F = F::json("webCitation", Content, super::web_citation_schema);
    /// `script` (fields.ts:276): a script node's source and its `@input` values.
    pub const SCRIPT: F = F::json("script", Content, script::script_node_schema);
    /// `agentNotes` (fields.ts:277): the notes a layer carries for agents.
    pub const AGENT_NOTES: F = F::json("agentNotes", Content, agent_notes::agent_notes_schema);
    pub const VARIATION_SET: F = F::json(
        "variationSet",
        Bookkeeping,
        crate::scene::variations::variation_set_schema,
    );
    pub const VARIATION_STAND_IN: F = F::json("variationStandIn", Bookkeeping, schema::non_empty);
    /// `shader`: one entry per paint that draws a shader (`shaderPaintSchema`). Left out of
    /// [`by_name`], as the S5 driver's field list leaves it out.
    pub const SHADER: F = F::json("shader", Content, shader_paint);

    /// `shaderPaintSchema` (shaders/schema.ts) as a decoder.
    fn shader_paint(value: &JsValue) -> Option<JsValue> {
        let parsed = valibot::safe_parse(&sg_shaders::shader_paint_schema(), value.clone());
        parsed.success.then_some(parsed.output)
    }

    /// A ported field by its `PAIRDRAW_PLUGIN_DATA` key.
    pub fn by_name(name: &str) -> Option<&'static F> {
        [
            &TEXT_DIRECTION,
            &LAYOUT_DIRECTION,
            &PRIMARY_AXIS_ALIGN,
            &NODE_TYPE,
            &FIG_COMPRESSION,
            &STATUSES,
            &DESIGN_MEMORY,
            &STATUS,
            &OKHCL,
            &BEHAVIOUR,
            &ICON,
            &ICON_TINT,
            &WEB_CITATION,
            &SCRIPT,
            &AGENT_NOTES,
            &VARIATION_SET,
            &VARIATION_STAND_IN,
        ]
        .into_iter()
        .find(|field| field.key == name)
    }
}
