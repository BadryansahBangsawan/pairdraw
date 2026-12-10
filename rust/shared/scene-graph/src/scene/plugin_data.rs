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

/// The ported `PAIRDRAW_PLUGIN_DATA` fields (fields.ts:129).
pub mod fields {
    use super::PluginDataField as F;
    use super::PluginDataRole::{Bookkeeping, Content, Format};
    use super::{DIRECTIONS, schema};
    use crate::scene::{behaviours, color, design_memory, icons, statuses};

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
        ]
        .into_iter()
        .find(|field| field.key == name)
    }
}
