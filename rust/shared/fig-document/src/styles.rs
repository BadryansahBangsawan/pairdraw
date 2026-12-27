//! `node-change/style/lookup.ts` and `refs.ts`: the fields a record takes from the styles it
//! references. Looking a style up is the reader's; these take the style record found.

use std::collections::HashMap;

use fig_graph::interpret::val::{get, guid_string, str_of, truthy, undef};
use serde_json::Value;

use crate::value::set;

const TEXT_STYLE_FIELDS: [&str; 10] = [
    "fontSize",
    "fontName",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textCase",
    "paragraphSpacing",
    "paragraphIndent",
    "listSpacing",
    "leadingTrim",
];

/// `assetIdsByKey(records)`.
pub fn asset_ids_by_key<'a>(
    records: impl IntoIterator<Item = &'a Value>,
) -> HashMap<String, String> {
    let mut assets = HashMap::new();
    for node in records {
        let (Some(guid), Some(Value::String(key))) = (
            get(node, "guid").filter(|g| truthy(Some(g))),
            get(node, "key"),
        ) else {
            continue;
        };
        let id = guid_string(guid);
        assets.insert(key.clone(), id.clone());
        if let Some(Value::String(version)) = get(node, "version") {
            assets.insert(format!("{key}@{version}"), id);
        }
    }
    assets
}

/// The id `referencedStyle` looks up: the reference's own GUID, or the one its asset key (and
/// version) names.
pub fn referenced_style_id(
    reference: Option<&Value>,
    assets: &HashMap<String, String>,
) -> Option<String> {
    let reference = reference.filter(|r| !r.is_null())?;
    if let Some(guid) = get(reference, "guid").filter(|g| truthy(Some(g))) {
        return Some(guid_string(guid));
    }
    let asset = get(reference, "assetRef").filter(|a| truthy(Some(a)))?;
    let Value::String(key) = get(asset, "key")? else {
        return None;
    };
    let by_version = match get(asset, "version").filter(|v| truthy(Some(v))) {
        Some(Value::String(version)) => assets.get(&format!("{key}@{version}")),
        _ => None,
    };
    by_version.or_else(|| assets.get(key)).cloned()
}

fn is_style(style: Option<&Value>, style_type: &str) -> bool {
    style.is_some_and(|s| str_of(get(s, "styleType")) == Some(style_type))
}

/// `applyFillStyleRef`: the style `fields.styleIdForFill` names, when found.
pub fn apply_fill(fields: &mut Value, style: Option<&Value>) {
    if is_style(style, "FILL")
        && let Some(paints) = style
            .and_then(|s| get(s, "fillPaints"))
            .filter(|p| truthy(Some(p)))
    {
        set(fields, "fillPaints", paints.clone());
    }
}

/// `applyStrokeStyleRef`.
pub fn apply_stroke(fields: &mut Value, style: Option<&Value>) {
    if is_style(style, "FILL")
        && let Some(paints) = style
            .and_then(|s| get(s, "fillPaints"))
            .filter(|p| truthy(Some(p)))
    {
        set(fields, "strokePaints", paints.clone());
    }
}

/// The effect half of `applyEffectAndGridStyleRefs`.
pub fn apply_effect(fields: &mut Value, style: Option<&Value>) {
    if is_style(style, "EFFECT")
        && let Some(effects) = style
            .and_then(|s| get(s, "effects"))
            .filter(|e| truthy(Some(e)))
    {
        set(fields, "effects", effects.clone());
    }
}

/// The grid half of `applyEffectAndGridStyleRefs`.
pub fn apply_grid(fields: &mut Value, style: Option<&Value>) {
    if is_style(style, "GRID")
        && let Some(grids) = style
            .and_then(|s| get(s, "layoutGrids"))
            .filter(|g| truthy(Some(g)))
    {
        set(fields, "layoutGrids", grids.clone());
    }
}

/// `applyTextStyleRef`: `Object.assign(fields, textStyleValues(style))` for a text style.
pub fn apply_text(fields: &mut Value, style: Option<&Value>) {
    let Some(style) = style else { return };
    if str_of(get(style, "type")) != Some("TEXT") || str_of(get(style, "styleType")) != Some("TEXT")
    {
        return;
    }
    set(
        fields,
        "textDecoration",
        get(style, "textDecoration").cloned().unwrap_or_else(undef),
    );
    for field in TEXT_STYLE_FIELDS {
        if let Some(value) = get(style, field) {
            set(fields, field, value.clone());
        }
    }
}
