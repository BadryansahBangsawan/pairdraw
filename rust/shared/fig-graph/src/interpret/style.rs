//! `style/cleared.ts`, `style/inherited-text.ts`, `text-provenance.ts` and
//! `claimed-plugin-data.ts` of `instance-overrides`: what a claim does to the style and cache
//! fields it touches.

use std::collections::HashSet;

use serde_json::{Value, json};

use fig_import::variable::variable_consumption_entries;

use super::bind::declare_variable_binding_units;
use super::index::SourceIndex;
use super::occ::Node;
use super::props::Props;
use super::val::{consumption, get, is_equal, opt, set, spread, str_of, truthy, undef};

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

fn bindings_of_field(field: &str) -> &'static [&'static str] {
    match field {
        "fontSize" => &["FONT_SIZE"],
        "fontName" => &["FONT_FAMILY", "FONT_STYLE"],
        "lineHeight" => &["LINE_HEIGHT"],
        "letterSpacing" => &["LETTER_SPACING"],
        "paragraphSpacing" => &["PARAGRAPH_SPACING"],
        "paragraphIndent" => &["PARAGRAPH_INDENT"],
        _ => &[],
    }
}

fn style_default(field: &str) -> Option<Value> {
    Some(match field {
        "textDecoration" => json!("NONE"),
        "textCase" => json!("ORIGINAL"),
        "paragraphSpacing" | "paragraphIndent" | "listSpacing" => json!(0),
        "leadingTrim" => json!("NONE"),
        _ => return None,
    })
}

fn bound_variable_fields(holder: &Value) -> Result<HashSet<String>, String> {
    Ok(variable_consumption_entries(&consumption(holder))?
        .iter()
        .filter_map(|e| get(e, "variableField"))
        .filter_map(|f| f.as_str().map(str::to_owned))
        .collect())
}

fn binds_field(bound: &HashSet<String>, field: &str) -> bool {
    bindings_of_field(field).iter().any(|f| bound.contains(*f))
}

/// `entries.filter(entry => entry.variableField === undefined || !fields.has(entry.variableField))`.
fn without_bindings(entries: Option<&Value>, fields: &HashSet<String>) -> Vec<Value> {
    super::val::list(entries)
        .iter()
        .filter(|e| match get(e, "variableField") {
            None => true,
            Some(Value::String(f)) => !fields.contains(f),
            Some(_) => true,
        })
        .cloned()
        .collect()
}

fn drop_bindings(holder: &mut Props, fields: &HashSet<String>) {
    for map in ["variableConsumptionMap", "parameterConsumptionMap"] {
        let Some(current) = holder.at(map).filter(|c| truthy(Some(c))) else {
            continue;
        };
        let kept = without_bindings(get(current, "entries"), fields);
        if kept.is_empty() {
            holder.remove(map);
        } else {
            let mut next = spread(Some(current));
            set(&mut next, "entries", Value::Array(kept));
            holder.set(map, Value::Object(next));
        }
    }
}

fn adopt_style_bindings(
    target: &mut Node,
    style: &Value,
    fields: &HashSet<String>,
) -> Result<(), String> {
    let style_bindings: Vec<Value> = variable_consumption_entries(&consumption(style))?
        .into_iter()
        .filter(|e| matches!(get(e, "variableField"), Some(Value::String(f)) if fields.contains(f)))
        .collect();
    drop_bindings(&mut target.properties, fields);
    if style_bindings.is_empty() {
        return Ok(());
    }
    let adopted = style_bindings;
    let own: Vec<Value> = super::val::list(opt(
        target.properties.at("parameterConsumptionMap"),
        "entries",
    ))
    .to_vec();
    let mut entries = own;
    entries.extend(adopted.clone());
    target
        .properties
        .set("parameterConsumptionMap", json!({ "entries": entries }));
    declare_variable_binding_units(
        target,
        &json!({ "parameterConsumptionMap": { "entries": adopted } }),
        1.0,
    )
}

/// `yieldToInheritedTextStyle(target, claim, textStyle)`.
pub fn yield_to_inherited_text_style(
    target: &mut Node,
    claim: &mut Props,
    index: &SourceIndex,
) -> Result<(), String> {
    if claim.contains_key("styleIdForText") {
        return Ok(());
    }
    let claim_bound = bound_variable_fields(&claim.consumption())?;
    let touched: Vec<&str> = TEXT_STYLE_FIELDS
        .iter()
        .copied()
        .filter(|f| claim.contains_key(f) || binds_field(&claim_bound, f))
        .collect();
    if touched.is_empty() {
        return Ok(());
    }
    let Some(style) = index.text_style(target.properties.at("styleIdForText")) else {
        return Ok(());
    };
    let style_bound = bound_variable_fields(style)?;
    let style_value = |field: &str| {
        get(style, field)
            .filter(|v| !v.is_null())
            .cloned()
            .or_else(|| style_default(field))
    };
    let yielded: Vec<&str> = touched
        .into_iter()
        .filter(|f| style_value(f).is_some() || binds_field(&style_bound, f))
        .collect();
    for field in &yielded {
        let value = style_value(field);
        claim.remove(field);
        if let Some(value) = value {
            target.properties.set(field, value);
        }
    }
    let yielded_bindings: HashSet<String> = yielded
        .iter()
        .flat_map(|f| bindings_of_field(f).iter().map(|s| (*s).to_owned()))
        .collect();
    drop_bindings(claim, &yielded_bindings);
    adopt_style_bindings(target, style, &yielded_bindings)
}

fn governed_fields(reference: &str) -> &'static [&'static str] {
    match reference {
        "styleIdForFill" => &["fillPaints", "backgroundPaints", "backgroundColor"],
        "styleIdForStrokeFill" => &["strokePaints"],
        "styleIdForText" => &[
            "fontName",
            "fontVersion",
            "fontSize",
            "semanticWeight",
            "semanticItalic",
            "lineHeight",
            "letterSpacing",
            "textTracking",
            "textDecoration",
            "textCase",
            "fontVariantCommonLigatures",
            "fontVariantContextualLigatures",
            "toggledOnOTFeatures",
            "toggledOffOTFeatures",
            "paragraphSpacing",
            "paragraphIndent",
            "listSpacing",
        ],
        "styleIdForEffect" => &["effects"],
        _ => &["layoutGrids"],
    }
}

/// The value `OVERRIDE_FIELDS[field].absent` names, for the governed fields that have one.
fn absent_of(field: &str) -> Option<Value> {
    Some(match field {
        "lineHeight" => json!({ "value": 100, "units": "PERCENT" }),
        "textDecoration" => json!("NONE"),
        "textCase" => json!("ORIGINAL"),
        "paragraphSpacing" => json!(0),
        "effects" | "layoutGrids" => json!([]),
        _ => return None,
    })
}

/// `completeClearedStyleClaim(target, claim, source)`.
pub fn complete_cleared_style_claim(target: &mut Node, claim: &mut Props, source: Option<&Value>) {
    for reference in [
        "styleIdForFill",
        "styleIdForStrokeFill",
        "styleIdForText",
        "styleIdForEffect",
        "styleIdForGrid",
    ] {
        let cleared = claim
            .at(reference)
            .and_then(|r| get(r, "guid"))
            .is_some_and(super::val::is_unset);
        if !cleared {
            continue;
        }
        for field in governed_fields(reference) {
            if claim.contains_key(field) {
                continue;
            }
            let own = source.and_then(|s| get(s, field)).cloned();
            let value = own.or_else(|| absent_of(field));
            match value {
                None => target.properties.remove(field),
                Some(v) => claim.set(field, v),
            }
        }
    }
}

const SHAPING_FIELDS: [&str; 13] = [
    "fontSize",
    "fontName",
    "fontVariations",
    "detachOpticalSizeFromFontSize",
    "letterSpacing",
    "lineHeight",
    "textCase",
    "textAlignHorizontal",
    "textAlignVertical",
    "textAutoResize",
    "styleIdForText",
    "fontVariantCommonLigatures",
    "fontVariantContextualLigatures",
];

/// `invalidateInheritedTextData(source, patch)`.
pub fn invalidate_inherited_text_data(source: &mut Props, patch: &Props) {
    if patch.contains_key("derivedTextData") {
        return;
    }
    let text = patch.at("textData");
    let current = source.at("textData");
    let changed_text = text.is_some_and(|t| {
        t.as_object()
            .is_some_and(|o| o.iter().any(|(f, v)| !is_equal(Some(v), opt(current, f))))
    });
    let shaping = SHAPING_FIELDS
        .iter()
        .any(|f| patch.contains_key(f) && !is_equal(source.at(f), patch.at(f)));
    if changed_text || shaping {
        source.set("derivedTextData", undef());
    }
}

/// `invalidateInheritedPluginData(source, patch)`.
pub fn invalidate_inherited_plugin_data(source: &mut Props, patch: &Props) {
    if patch.contains_key("pluginData") {
        return;
    }
    let Some(plugin) = source.at("pluginData").filter(|v| truthy(Some(v))) else {
        return;
    };
    if !patch.contains_key("stackPrimaryAlignItems") && !patch.contains_key("stackJustify") {
        return;
    }
    let kept: Vec<Value> = super::val::list(Some(plugin))
        .iter()
        .filter(|entry| {
            str_of(get(entry, "pluginID")) != Some("pairdraw")
                || str_of(get(entry, "key")) != Some("primaryAxisAlign")
        })
        .cloned()
        .collect();
    source.set("pluginData", Value::Array(kept));
}
