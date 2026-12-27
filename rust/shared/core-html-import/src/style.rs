//! `import/css-values.ts` and `import/fonts.ts`: CSS declarations to typed paints, character
//! lengths and the font a `font-family` stack asks for.

use std::collections::HashSet;

use dom_css_import::{DesignElement, StyleMap};
use js_value::{JsObject, JsValue};
use scene_graph::types::{
    Color, Field, Fill, FillType, ImageScaleMode, JsString, KeyOrder, Matrix, SceneNodeStrokeAlign,
    Slot, Stroke, TextLength, TextLengthUnit,
};
use serde_json::Value;

/// `pickStyle(style, property)`.
pub fn pick(style: &StyleMap, property: &str) -> Option<String> {
    style.get(property).cloned()
}

/// `mergedStyle(node)`: `{ ...inlineStyle, ...computedStyle }`.
pub fn merged(node: &DesignElement) -> StyleMap {
    let mut out = StyleMap::new();
    for style in [&node.inline_style, &node.computed_style]
        .into_iter()
        .flatten()
    {
        for (key, value) in style {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// A style as the JS object `dom-css-graph`'s flow and stacking functions read.
pub fn to_js(style: &StyleMap) -> JsObject {
    let mut out = JsObject::new();
    for (key, value) in style {
        out.insert(
            key.as_str(),
            JsValue::String(value.encode_utf16().collect()),
        );
    }
    out
}

pub const TRANSPARENT: Color = Color {
    a: 0.0,
    b: 0.0,
    g: 0.0,
    r: 0.0,
};

pub const BLACK: Color = Color {
    a: 1.0,
    b: 0.0,
    g: 0.0,
    r: 0.0,
};

/// The `{r, g, b, a}` a `parse_css_color` result holds.
fn color_from_json(value: &Value) -> Option<Color> {
    let number = |key: &str| value.get(key).and_then(Value::as_f64);
    Some(Color {
        a: number("a")?,
        b: number("b")?,
        g: number("g")?,
        r: number("r")?,
    })
}

/// A `SOLID` fill with no other field set, as the importer writes one.
pub fn solid_fill(color: Color) -> Fill {
    Fill {
        blend_mode: Field::Absent,
        opacity: color.a,
        color,
        custom_effect_id: Field::Absent,
        density: Field::Absent,
        filters: Field::Absent,
        gradient_stops: Field::Absent,
        gradient_transform: Field::Absent,
        horizontal_alignment: Field::Absent,
        image_hash: Field::Absent,
        image_rotation: Field::Absent,
        image_scale_mode: Field::Absent,
        image_transform: Field::Absent,
        mesh_columns: Field::Absent,
        mesh_points: Field::Absent,
        mesh_rows: Field::Absent,
        noise_size: Field::Absent,
        noise_type: Field::Absent,
        pattern_spacing: Field::Absent,
        pattern_tile_type: Field::Absent,
        scale: Field::Absent,
        source_node_id: Field::Absent,
        spacing: Field::Absent,
        type_: FillType::Solid,
        vertical_alignment: Field::Absent,
        visible: true,
        key_order: KeyOrder::default(),
    }
}

/// An `IMAGE` fill placed as the importer writes it.
pub fn image_fill(
    image_hash: &str,
    image_scale_mode: ImageScaleMode,
    image_transform: Option<Matrix>,
    color: Color,
    opacity: f64,
) -> Fill {
    Fill {
        blend_mode: Field::Absent,
        color,
        custom_effect_id: Field::Absent,
        density: Field::Absent,
        filters: Field::Absent,
        gradient_stops: Field::Absent,
        gradient_transform: Field::Absent,
        horizontal_alignment: Field::Absent,
        image_hash: Field::Value(JsString::from(image_hash)),
        image_rotation: Field::Absent,
        image_scale_mode: Field::Value(image_scale_mode),
        image_transform: image_transform.map_or(Field::Absent, Field::Value),
        mesh_columns: Field::Absent,
        mesh_points: Field::Absent,
        mesh_rows: Field::Absent,
        noise_size: Field::Absent,
        noise_type: Field::Absent,
        opacity,
        pattern_spacing: Field::Absent,
        pattern_tile_type: Field::Absent,
        scale: Field::Absent,
        source_node_id: Field::Absent,
        spacing: Field::Absent,
        type_: FillType::Image,
        vertical_alignment: Field::Absent,
        visible: true,
        key_order: KeyOrder::default(),
    }
}

/// A `SOLID` stroke with no other field set.
pub fn solid_stroke(color: Color, weight: f64, align: SceneNodeStrokeAlign) -> Stroke {
    let opacity = color.a;
    Stroke {
        align,
        blend_mode: Field::Absent,
        cap: Field::Absent,
        color,
        custom_effect_id: Field::Absent,
        dash_pattern: Field::Absent,
        density: Field::Absent,
        filters: Field::Absent,
        gradient_stops: Field::Absent,
        gradient_transform: Field::Absent,
        horizontal_alignment: Field::Absent,
        image_hash: Field::Absent,
        image_rotation: Field::Absent,
        image_scale_mode: Field::Absent,
        image_transform: Field::Absent,
        join: Field::Absent,
        mesh_columns: Field::Absent,
        mesh_points: Field::Absent,
        mesh_rows: Field::Absent,
        noise_size: Field::Absent,
        noise_type: Field::Absent,
        opacity,
        pattern_spacing: Field::Absent,
        pattern_tile_type: Field::Absent,
        scale: Field::Absent,
        source_node_id: Field::Absent,
        spacing: Field::Absent,
        type_: FillType::Solid,
        vertical_alignment: Field::Absent,
        visible: true,
        weight,
        key_order: KeyOrder(vec![
            "type", "color", "weight", "opacity", "visible", "align",
        ]),
    }
}

/// `colorToFillFromCSS(value)`.
pub fn color_to_fill(value: Option<String>) -> Result<Vec<Fill>, String> {
    let Some(color) = parse_color(value)? else {
        return Ok(Vec::new());
    };
    Ok(vec![solid_fill(color)])
}

/// `colorToStrokeFromCSS(colorValue, weightValue)`.
pub fn color_to_stroke(
    color_value: Option<String>,
    weight_value: Option<String>,
) -> Result<Vec<Stroke>, String> {
    let Some(color) = parse_color(color_value)? else {
        return Ok(Vec::new());
    };
    let Some(weight) = sg_css::parse_css_number(weight_value)? else {
        return Ok(Vec::new());
    };
    if weight <= 0.0 {
        return Ok(Vec::new());
    }
    Ok(vec![solid_stroke(
        color,
        weight,
        SceneNodeStrokeAlign::Inside,
    )])
}

/// `parseCSSColor(value)`, as the importer reads it.
pub fn parse_color(value: Option<String>) -> Result<Option<Color>, String> {
    match sg_css::parse_css_color(value, None)? {
        None | Some(Value::Null) => Ok(None),
        Some(json) => Ok(color_from_json(&json)),
    }
}

/// A fill `sg-css` built as JSON (`parseCSSBackgroundImages`' gradients), read as the typed fill
/// the TS importer passes along.
pub fn fill_from_json(value: &Value) -> Result<Fill, String> {
    let text = serde_json::to_string(&serde_json::json!({ "fills": [value] }))
        .map_err(|error| error.to_string())?;
    let patch = scene_graph::types::decode_node_patch(&text)?;
    for field in patch.0 {
        if let scene_graph::types::NodeField::Fills(Slot::Value(fills)) = field {
            return fills
                .into_iter()
                .next()
                .ok_or_else(|| "InvalidField: fills: empty".to_owned());
        }
    }
    Err("InvalidField: fills: missing".to_owned())
}

/// A `textLength` from `sg-css` (`parseCSSLetterSpacing`, `parseCSSLineHeight`).
pub fn text_length(value: &Value) -> Option<TextLength> {
    let number = value.get("value")?.as_f64()?;
    let unit = value.get("unit")?.as_str()?;
    let units: Vec<u16> = unit.encode_utf16().collect();
    Some(TextLength {
        unit: TextLengthUnit::from_units(&units)?,
        value: number,
    })
}

const SANS_SERIF: [&str; 1] = ["Inter"];
const SERIF: [&str; 6] = [
    "Georgia",
    "Times New Roman",
    "Times",
    "DejaVu Serif",
    "Liberation Serif",
    "Noto Serif",
];
const MONOSPACE: [&str; 8] = [
    "Menlo",
    "SF Mono",
    "Consolas",
    "Courier New",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
];

fn generic_families(class: &str) -> &'static [&'static str] {
    match class {
        "serif" => &SERIF,
        "monospace" => &MONOSPACE,
        _ => &SANS_SERIF,
    }
}

/// `resolveFontFamilyStack(value, { isAvailable })`: the first concrete family the document can
/// draw, a generic keyword mapped to a concrete face of its class, or `None` when the list has no
/// family. `available` is the font service's answer; without it every concrete family is taken.
pub fn resolve_font_family_stack(
    value: Option<&str>,
    available: Option<&HashSet<String>>,
) -> Result<Option<String>, String> {
    let families = sg_css::parse_css_font_families(value.map(str::to_owned))?;
    for family in families {
        if let Some(class) = sg_css::generic_font_family_class(family.clone())? {
            let candidates = generic_families(&class);
            let chosen = match available {
                Some(available) => candidates
                    .iter()
                    .find(|candidate| available.contains(**candidate))
                    .copied()
                    .or_else(|| candidates.first().copied()),
                None => candidates.first().copied(),
            };
            return Ok(chosen.map(str::to_owned));
        }
        if available.is_some_and(|available| !available.contains(&family)) {
            continue;
        }
        return Ok(Some(family));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_resolve_generic_faces() {
        assert_eq!(
            resolve_font_family_stack(Some("Inter, sans-serif"), None),
            Ok(Some("Inter".to_owned()))
        );
        assert_eq!(
            resolve_font_family_stack(Some("Georgia, serif"), None),
            Ok(Some("Georgia".to_owned()))
        );
        assert_eq!(
            resolve_font_family_stack(Some("monospace"), None),
            Ok(Some("Menlo".to_owned()))
        );
        assert_eq!(resolve_font_family_stack(Some(""), None), Ok(None));
    }
}
