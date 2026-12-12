//! The Rust port of `packages/fig/src/source-metadata.ts`.

use serde_json::{Map, Value};

const TEXT_DERIVED_RAW_FIELDS: &[&str] = &[
    "textData",
    "derivedTextData",
    "textUserLayoutVersion",
    "textExplicitLayoutVersion",
];
const STROKE_GEOMETRY_RAW_FIELDS: &[&str] = &["strokeGeometry", "vectorData"];

fn with_text(fields: &[&'static str]) -> Vec<&'static str> {
    let mut out = fields.to_vec();
    out.extend_from_slice(TEXT_DERIVED_RAW_FIELDS);
    out
}

fn with_stroke(fields: &[&'static str]) -> Vec<&'static str> {
    let mut out = fields.to_vec();
    out.extend_from_slice(STROKE_GEOMETRY_RAW_FIELDS);
    out
}

/// `EDITED_RAW_FIELDS`, in the order the original declares it.
fn edited_raw_fields(key: &str) -> Option<Vec<&'static str>> {
    Some(match key {
        "fillStyleId" => vec!["styleIdForFill"],
        "strokeStyleId" => vec!["styleIdForStrokeFill"],
        "textStyleId" => vec!["styleIdForText"],
        "effectStyleId" => vec!["styleIdForEffect"],
        "gridStyleId" => vec!["styleIdForGrid"],
        "fills" => vec!["fillPaints", "backgroundPaints", "backgroundColor"],
        "strokes" => vec!["strokePaints"],
        "effects" => vec!["effects"],
        "blendMode" => vec!["blendMode"],
        "layoutGrids" => vec!["layoutGrids"],
        "guides" => vec!["guides"],
        "exportSettings" => vec!["exportSettings"],
        "status" => vec!["sectionStatusInfo"],
        "cornerRadius" => vec!["cornerRadius"],
        "independentCorners" => vec!["rectangleCornerRadiiIndependent"],
        "topLeftRadius" => vec![
            "rectangleTopLeftCornerRadius",
            "rectangleCornerRadiiIndependent",
        ],
        "topRightRadius" => vec![
            "rectangleTopRightCornerRadius",
            "rectangleCornerRadiiIndependent",
        ],
        "bottomLeftRadius" => {
            vec![
                "rectangleBottomLeftCornerRadius",
                "rectangleCornerRadiiIndependent",
            ]
        }
        "bottomRightRadius" => {
            vec![
                "rectangleBottomRightCornerRadius",
                "rectangleCornerRadiiIndependent",
            ]
        }
        "cornerSmoothing" => vec!["cornerSmoothing"],
        "borderTopWeight" => with_stroke(&["borderTopWeight"]),
        "borderRightWeight" => with_stroke(&["borderRightWeight"]),
        "borderBottomWeight" => with_stroke(&["borderBottomWeight"]),
        "borderLeftWeight" => with_stroke(&["borderLeftWeight"]),
        "independentStrokeWeights" => {
            let mut out = vec![
                "borderStrokeWeightsIndependent",
                "borderTopWeight",
                "borderRightWeight",
                "borderBottomWeight",
                "borderLeftWeight",
            ];
            out.extend_from_slice(STROKE_GEOMETRY_RAW_FIELDS);
            out
        }
        "strokeWeight" => with_stroke(&["strokeWeight"]),
        "strokeAlign" => with_stroke(&["strokeAlign"]),
        "strokeJoin" => with_stroke(&["strokeJoin"]),
        "strokeMiterLimit" => with_stroke(&["miterLimit"]),
        "strokeCap" => with_stroke(&[]),
        "dashPattern" => with_stroke(&[]),
        "text" => with_text(&[]),
        "styleRuns" => with_text(&[]),
        "fontSize" => with_text(&["fontSize"]),
        "fontFamily" => with_text(&["fontName", "fontVersion"]),
        "fontWeight" => with_text(&["semanticWeight"]),
        "italic" => with_text(&["semanticItalic"]),
        "fontStyle" => with_text(&["fontName", "fontVersion"]),
        "textAlignHorizontal" => with_text(&["textAlignHorizontal"]),
        "textAlignVertical" => with_text(&["textAlignVertical"]),
        "lineHeight" => with_text(&["lineHeight"]),
        "letterSpacing" => with_text(&["letterSpacing", "textTracking"]),
        "textAutoResize" => with_text(&["textAutoResize"]),
        "textDecorationStyle" => with_text(&["textDecorationStyle"]),
        "textDecorationThickness" => with_text(&["textDecorationThickness"]),
        "textDecorationFills" => with_text(&["textDecorationFillPaints"]),
        "textUnderlineOffset" => with_text(&["textUnderlineOffset"]),
        "leadingTrim" => with_text(&["leadingTrim"]),
        "maxLines" => with_text(&["maxLines"]),
        "textParagraphs" => with_text(&[]),
        "listSpacing" => with_text(&["listSpacing"]),
        "paragraphSpacing" => with_text(&["paragraphSpacing"]),
        "paragraphIndent" => with_text(&["paragraphIndent"]),
        "hangingList" => with_text(&["hangingList"]),
        "fontVariations" => with_text(&["fontVariations"]),
        "opticalSizeFromFontSize" => with_text(&["detachOpticalSizeFromFontSize"]),
        "fontFeatures" => with_text(&[
            "fontVariantCommonLigatures",
            "fontVariantContextualLigatures",
            "toggledOnOTFeatures",
            "toggledOffOTFeatures",
        ]),
        "minWidth" | "minHeight" => vec!["minSize"],
        "maxWidth" | "maxHeight" => vec!["maxSize"],
        "vectorNetwork" => vec!["vectorData", "fillGeometry", "strokeGeometry"],
        "fillGeometry" => vec!["fillGeometry", "vectorData"],
        "strokeGeometry" => vec!["strokeGeometry", "vectorData"],
        "isMask" => vec!["mask"],
        "maskType" => vec!["maskType"],
        "maskIsOutline" => vec!["maskIsOutline"],
        "componentPropertyDefinitions" => vec!["componentPropDefs"],
        "componentPropertyReferences" => vec!["componentPropRefs"],
        "componentPropertyAssignments" => vec!["componentPropAssignments"],
        "variantPropSpecs" => vec!["variantPropSpecs"],
        "prototypeReactions" => vec!["prototypeInteractions"],
        "overflowDirection" => vec!["scrollDirection"],
        _ => return None,
    })
}

fn undefined() -> Value {
    serde_json::json!({ "$undefined": true })
}

fn edited_fields_of(node: &Value) -> Result<Vec<String>, String> {
    let source = js_get(node, "source")?;
    let fields = js_get(&source, "editedFields")?;
    if matches!(fields, Value::Object(ref map) if map.contains_key("$undefined")) {
        return Ok(Vec::new());
    }
    if matches!(fields, Value::Null) {
        return Err(
            "TypeError: Cannot read properties of null (reading Symbol.iterator)".to_owned(),
        );
    }
    let Value::Array(items) = fields else {
        return Err("TypeError: editedFields.flatMap is not a function".to_owned());
    };
    Ok(items.iter().map(js_string).collect::<Vec<_>>())
}

fn js_get(value: &Value, key: &str) -> Result<Value, String> {
    match crate_kind(value) {
        "null" | "undefined" => Err(format!(
            "TypeError: Cannot read properties of {0} (reading '{key}')",
            crate_kind(value)
        )),
        _ => Ok(value.get(key).cloned().unwrap_or(undefined())),
    }
}

fn crate_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Object(map) if map.contains_key("$undefined") => "undefined",
        _ => "object",
    }
}

fn js_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        _ => String::new(),
    }
}

fn stale_set(edited: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in edited {
        for field in edited_raw_fields(key).unwrap_or_default() {
            if !out.iter().any(|existing| existing == field) {
                out.push(field.to_owned());
            }
        }
    }
    out
}

/// `staleFigmaRawFields(editedFields = [])`.
pub fn stale_figma_raw_fields(edited_fields: Value) -> Result<Value, String> {
    let edited = match &edited_fields {
        Value::Object(map) if map.contains_key("$undefined") => Vec::new(),
        Value::Array(items) => items.iter().map(js_string).collect(),
        _ => {
            return Err("TypeError: editedFields.flatMap is not a function".to_owned());
        }
    };
    Ok(serde_json::json!({ "$set": stale_set(&edited) }))
}

/// `effectiveFigmaRawNodeFields(node)`.
pub fn effective_figma_raw_node_fields(node: Value) -> Result<Value, String> {
    let edited = edited_fields_of(&node)?;
    let stale = stale_set(&edited);
    let source = js_get(&node, "source")?;
    let fig = js_get(&source, "fig")?;
    let raw = js_get(&fig, "rawNodeFields")?;
    if stale.is_empty() {
        return Ok(raw);
    }
    let Value::Object(map) = raw else {
        return Err("TypeError: Object.entries called on non-object".to_owned());
    };
    Ok(Value::Object(
        map.into_iter()
            .filter(|(key, _)| !stale.iter().any(|field| field == key))
            .collect::<Map<_, _>>(),
    ))
}

/// `effectiveFigmaSourcePayload(node)`.
pub fn effective_figma_source_payload(node: Value) -> Result<Value, String> {
    let edited = edited_fields_of(&node)?;
    let source = js_get(&node, "source")?;
    let fig = js_get(&source, "fig")?;
    let Value::Object(mut output) = fig.clone() else {
        return Err("TypeError: Cannot convert undefined or null to object".to_owned());
    };
    output.insert(
        "rawNodeFields".to_owned(),
        effective_figma_raw_node_fields(node.clone())?,
    );
    let size_edited = edited.iter().any(|key| key == "width" || key == "height");
    let transform_edited = edited
        .iter()
        .any(|key| matches!(key.as_str(), "x" | "y" | "rotation" | "flipX" | "flipY"));
    output.insert(
        "rawSize".to_owned(),
        if size_edited {
            Value::Null
        } else {
            js_get(&fig, "rawSize")?
        },
    );
    output.insert(
        "rawTransform".to_owned(),
        if transform_edited {
            Value::Null
        } else {
            js_get(&fig, "rawTransform")?
        },
    );
    Ok(Value::Object(output))
}

/// `readEffectiveFigmaRawField(node, field)`.
pub fn read_effective_figma_raw_field(node: Value, field: String) -> Result<Value, String> {
    let edited = edited_fields_of(&node)?;
    if stale_set(&edited).iter().any(|stale| stale == &field) {
        return Ok(undefined());
    }
    let source = js_get(&node, "source")?;
    let fig = js_get(&source, "fig")?;
    let raw = js_get(&fig, "rawNodeFields")?;
    match raw.get(&field) {
        Some(value) => Ok(value.clone()),
        None => Ok(undefined()),
    }
}
