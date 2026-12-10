//! Icons placed as frames: `icons/model.ts` (slice S5).

use js_value::JsValue;

use super::defaults::CONTAINER_TYPES;
use super::plugin_data::schema::{self, Obj, member};
use super::plugin_data::{fields, read_plugin_data, with_plugin_data};
use super::{GraphResult, kind_of};
use crate::types::{PluginDataEntry, SceneNode};

fn is_word(unit: u16) -> bool {
    matches!(unit, 0x61..=0x7a | 0x30..=0x39)
}

/// `[a-z0-9]+` runs joined by single separators from `seps`.
fn is_joined(part: &[u16], seps: &[u8]) -> bool {
    let mut previous_word = false;
    for unit in part {
        if is_word(*unit) {
            previous_word = true;
        } else if seps.iter().any(|s| u16::from(*s) == *unit) && previous_word {
            previous_word = false;
        } else {
            return false;
        }
    }
    previous_word
}

/// `ICON_NAME` (schema.ts:7): `prefix:name`.
fn is_icon_name(name: &[u16]) -> bool {
    let Some(colon) = name.iter().position(|u| *u == u16::from(b':')) else {
        return false;
    };
    is_joined(&name[..colon], b"-") && is_joined(&name[colon + 1..], b"-_.")
}

fn option_value(value: &JsValue) -> Option<JsValue> {
    schema::any_number(value).or_else(|| schema::any_string(value))
}

/// `iconSchema` (schema.ts:17).
pub fn icon_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("name", |v| {
            schema::string(v)
                .filter(|s| is_icon_name(s))
                .map(|_| v.clone())
        })?
        .opt("glyph", schema::any_string)?
        .opt("options", |v| schema::record(v, option_value))?
        .end()
}

/// `iconTintSchema` (schema.ts:34).
pub fn icon_tint_schema(value: &JsValue) -> Option<JsValue> {
    schema::array(value, 1, usize::MAX, |v| {
        schema::picklist(v, &["fill", "stroke"])
    })
}

fn entries(node: &SceneNode) -> Option<&[PluginDataEntry]> {
    node.plugin_data.value().map(Vec::as_slice)
}

/// `readIcon(node)` (model.ts:8).
pub fn read_icon(node: &SceneNode) -> Option<JsValue> {
    read_plugin_data(entries(node), &fields::ICON)
}

/// `acceptsContent(node)` (model.ts:17).
pub fn accepts_content(node: &SceneNode) -> bool {
    let kind = kind_of(node);
    kind != "CANVAS" && CONTAINER_TYPES.contains(&kind) && read_icon(node).is_none()
}

/// `withIcon(node, icon)` (model.ts:22); `None` or `null` removes it.
pub fn with_icon(node: &SceneNode, icon: Option<&JsValue>) -> GraphResult<Vec<PluginDataEntry>> {
    let icon = icon.filter(|i| !matches!(i, JsValue::Null | JsValue::Undefined));
    with_plugin_data(entries(node), &fields::ICON, icon)
}

/// `iconNames(nodes)` (model.ts:49): each name once, in first-met order.
pub fn icon_names<'n>(nodes: impl IntoIterator<Item = &'n SceneNode>) -> Vec<JsValue> {
    let mut names: Vec<JsValue> = Vec::new();
    for node in nodes {
        if let Some(name) = read_icon(node).as_ref().and_then(|i| member(i, "name"))
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    names
}

/// `readIconTint(node)` (model.ts:59).
pub fn read_icon_tint(node: &SceneNode) -> JsValue {
    read_plugin_data(entries(node), &fields::ICON_TINT).unwrap_or(JsValue::Array(Vec::new()))
}

/// `withIconTint(node, paints)` (model.ts:64): no paints removes it.
pub fn with_icon_tint(node: &SceneNode, paints: &[JsValue]) -> GraphResult<Vec<PluginDataEntry>> {
    let tint = JsValue::Array(paints.to_vec());
    with_plugin_data(
        entries(node),
        &fields::ICON_TINT,
        (!paints.is_empty()).then_some(&tint),
    )
}
