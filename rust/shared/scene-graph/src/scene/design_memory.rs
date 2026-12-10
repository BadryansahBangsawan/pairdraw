//! The document's design memory: `design-memory/` (slice S5).

use js_value::JsValue;

use super::plugin_data::schema::{self, Obj};
use super::plugin_data::{fields, read_plugin_data};
use super::{Graph, GraphResult};

const ENFORCEMENTS: &[&str] = &["refuse", "warn", "off"];

/// `hexColorSchema` (schema.ts:33): `^#[0-9A-F]{6}$`.
fn hex_color(value: &JsValue) -> Option<JsValue> {
    let s = schema::string(value)?;
    let ok = s.len() == 7
        && s[0] == u16::from(b'#')
        && s[1..]
            .iter()
            .all(|u| matches!(*u, 0x30..=0x39 | 0x41..=0x46));
    ok.then(|| value.clone())
}

fn font_family(value: &JsValue) -> Option<JsValue> {
    schema::trimmed_text(value, 100)
}

fn font_size(value: &JsValue) -> Option<JsValue> {
    schema::finite(value)
        .filter(|n| *n > 0.0)
        .map(|_| value.clone())
}

fn length(value: &JsValue) -> Option<JsValue> {
    schema::finite(value)
        .filter(|n| *n >= 0.0)
        .map(|_| value.clone())
}

/// `valueGroup(value, max)` (schema.ts:50).
fn value_group(
    value: &JsValue,
    max: usize,
    item: fn(&JsValue) -> Option<JsValue>,
) -> Option<JsValue> {
    Obj::new(value)?
        .req("fromSystem", schema::boolean)?
        .req("values", |v| schema::array(v, 0, max, item))?
        .req("enforce", |v| schema::picklist(v, ENFORCEMENTS))?
        .end()
}

fn decision(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("id", schema::non_empty)?
        .req("text", |v| schema::trimmed_text(v, 400))?
        .req("author", |v| schema::picklist(v, &["person", "agent"]))?
        .end()
}

fn example(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?.req("nodeId", schema::non_empty)?.end()
}

/// `designMemorySchema` (schema.ts:71).
pub fn design_memory_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("version", |v| {
            matches!(v, JsValue::Number(n) if *n == 1.0).then(|| v.clone())
        })?
        .req("colors", |v| value_group(v, 128, hex_color))?
        .req("fonts", |v| value_group(v, 16, font_family))?
        .req("fontSizes", |v| value_group(v, 32, font_size))?
        .req("spacing", |v| value_group(v, 32, length))?
        .req("radius", |v| value_group(v, 32, length))?
        .req("decisions", |v| schema::array(v, 0, 40, decision))?
        .req("examples", |v| schema::array(v, 0, 12, example))?
        .end()
}

impl Graph {
    /// `readDesignMemory(graph)` (model.ts:42); `cachedDesignMemory` reads the same.
    pub fn read_design_memory(&self) -> Option<JsValue> {
        read_plugin_data(self.root_entries(), &fields::DESIGN_MEMORY)
    }

    /// `writeDesignMemory(graph, memory)` (model.ts:65); `None` or `null` removes it.
    pub fn write_design_memory(&mut self, memory: Option<&JsValue>) -> GraphResult<()> {
        let memory = memory.filter(|m| !matches!(m, JsValue::Null | JsValue::Undefined));
        self.write_root_plugin_data(&fields::DESIGN_MEMORY, memory)
    }
}
