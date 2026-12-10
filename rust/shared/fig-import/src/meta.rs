//! `extractSourceMetadata` and `extractOccurrenceMetadata` (`packages/fig/src/node-change/convert.ts`).

use serde_json::{Map, Value, json};

use crate::js;
use crate::rec::{Res, chain, get, n, num, truthy};

/// `FIGMA_RAW_NODE_FIELD_KEYS`.
const RAW_NODE_FIELD_KEYS: [&str; 107] = [
    "styleIdForFill",
    "styleIdForStrokeFill",
    "styleIdForText",
    "styleIdForEffect",
    "styleIdForGrid",
    "styleType",
    "componentPropAssignments",
    "backgroundPaints",
    "layoutGrids",
    "exportSettings",
    "componentPropDefs",
    "componentPropRefs",
    "variantPropSpecs",
    "stateGroupPropertyValueOrders",
    "isStateGroup",
    "version",
    "sourceLibraryKey",
    "userFacingVersion",
    "description",
    "styleDescription",
    "key",
    "sortPosition",
    "detachedSymbolId",
    "documentColorProfile",
    "variableConsumptionMap",
    "variableModeBySetMap",
    "parameterConsumptionMap",
    "editInfo",
    "backgroundColor",
    "blendMode",
    "pageType",
    "isPageDivider",
    "guides",
    "handoffStatusMap",
    "annotationCategories",
    "miterLimit",
    "mask",
    "maskType",
    "maskIsOutline",
    "strokeWeight",
    "strokeJoin",
    "borderStrokeWeightsIndependent",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "minSize",
    "maxSize",
    "gridRows",
    "gridColumns",
    "gridRowAnchor",
    "gridColumnAnchor",
    "gridColumnsSizing",
    "gridRowsSizing",
    "gridChildVerticalAlign",
    "gridChildHorizontalAlign",
    "textAutoResize",
    "textAlignHorizontal",
    "textAlignVertical",
    "textData",
    "lineHeight",
    "fontName",
    "fontSize",
    "letterSpacing",
    "textTracking",
    "fontVersion",
    "emojiImageSet",
    "textUserLayoutVersion",
    "textExplicitLayoutVersion",
    "fontVariations",
    "detachOpticalSizeFromFontSize",
    "fontVariantCommonLigatures",
    "fontVariantContextualLigatures",
    "toggledOnOTFeatures",
    "toggledOffOTFeatures",
    "leadingTrim",
    "textDecorationFillPaints",
    "textUnderlineOffset",
    "textDecorationThickness",
    "textDecorationStyle",
    "semanticWeight",
    "semanticItalic",
    "maxLines",
    "textPathStart",
    "derivedTextData",
    "fillPaints",
    "strokePaints",
    "effects",
    "sectionStatusInfo",
    "prototypeStartNodeID",
    "prototypeInteractions",
    "navigationType",
    "overlayPositionType",
    "overlayRelativePosition",
    "overlayBackgroundInteraction",
    "overlayBackgroundAppearance",
    "transitionInfo",
    "codeSyntax",
    "lockMode",
    "slideThemeMap",
    "isSoftDeleted",
    "brushType",
    "scatterStrokeSettings",
    "vectorOperationVersion",
    "vectorData",
    "fillGeometry",
    "strokeGeometry",
];

const LAYOUT_KEYS: [&str; 20] = [
    "stackMode",
    "stackSpacing",
    "stackPadding",
    "stackPaddingRight",
    "stackPaddingBottom",
    "stackCounterAlign",
    "stackJustify",
    "stackCounterAlignItems",
    "stackPrimaryAlignItems",
    "stackPrimarySizing",
    "stackCounterSizing",
    "stackVerticalPadding",
    "stackHorizontalPadding",
    "stackWrap",
    "stackPositioning",
    "stackChildPrimaryGrow",
    "stackChildAlignSelf",
    "stackCounterSpacing",
    "bordersTakeSpace",
    "stackReverseZIndex",
];

/// `preserveFigmaPayloadBlobs(value, blobs)`.
fn preserve_blobs(value: &Value, blobs: &[Value]) -> Value {
    match value {
        Value::Array(items) => {
            Value::Array(items.iter().map(|i| preserve_blobs(i, blobs)).collect())
        }
        Value::Object(o) if o.keys().next().is_some_and(|k| k.starts_with('$')) && o.len() == 1 => {
            value.clone()
        }
        Value::Object(o) => {
            let mut out = Map::new();
            for (key, child) in o {
                let index = (key == "commandsBlob" || key == "vectorNetworkBlob")
                    .then(|| num(child))
                    .flatten();
                let blob = index
                    .and_then(|i| (i >= 0.0 && i == i.trunc()).then_some(i as usize))
                    .and_then(|i| blobs.get(i));
                match (index, blob) {
                    (Some(_), Some(blob)) if !blob.is_null() && !js::is_undefined(blob) => {
                        out.insert(key.clone(), json!({ "__pairdrawFigmaBlob": blob }));
                    }
                    (Some(_), _) => {
                        out.insert(key.clone(), child.clone());
                    }
                    _ => {
                        out.insert(key.clone(), preserve_blobs(child, blobs));
                    }
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn layout(nc: &Value) -> Value {
    let mut out = Map::new();
    for key in LAYOUT_KEYS {
        out.insert(
            key.into(),
            get(nc, key).cloned().unwrap_or_else(js::undefined),
        );
    }
    Value::Object(out)
}

fn default_fig(layout: Value) -> Map<String, Value> {
    let mut fig = Map::new();
    fig.insert("rawSize".into(), Value::Null);
    fig.insert("rawTransform".into(), Value::Null);
    fig.insert("rawNodeFields".into(), json!({}));
    fig.insert("layout".into(), layout);
    fig.insert("symbolOverrides".into(), json!([]));
    fig.insert("componentPropAssignments".into(), json!([]));
    fig.insert("derivedSymbolData".into(), json!([]));
    fig.insert("derivedSymbolDataLayoutVersion".into(), Value::Null);
    fig.insert("uniformScaleFactor".into(), Value::Null);
    fig
}

/// `extractOccurrenceMetadata(nc)`.
pub fn occurrence_metadata(nc: &Value) -> Value {
    json!({
        "format": null, "id": null, "orderKey": null, "editedFields": [],
        "fig": Value::Object(default_fig(layout(nc))), "drawio": null,
    })
}

fn spread_or_null(v: Option<&Value>) -> Value {
    match v.filter(|v| truthy(v)) {
        Some(Value::Object(o)) => Value::Object(o.clone()),
        Some(other) => other.clone(),
        None => Value::Null,
    }
}

/// `extractSourceMetadata(nc, blobs)`.
pub fn source_metadata(nc: &Value, blobs: &[Value]) -> Res<Value> {
    let id = match get(nc, "guid").filter(|g| truthy(g)) {
        Some(guid) => json!(fig_paint::guid_to_string(guid)?),
        None => Value::Null,
    };
    let mut raw = Map::new();
    for key in RAW_NODE_FIELD_KEYS {
        if let Some(value) = get(nc, key) {
            raw.insert(key.into(), preserve_blobs(value, blobs));
        }
    }
    let symbol = get(nc, "symbolData").filter(|s| truthy(s));
    let list =
        |v: Option<&Value>| preserve_blobs(v.filter(|x| !x.is_null()).unwrap_or(&json!([])), blobs);
    let mut fig = Map::new();
    fig.insert("rawSize".into(), spread_or_null(get(nc, "size")));
    fig.insert("rawTransform".into(), spread_or_null(get(nc, "transform")));
    fig.insert("rawNodeFields".into(), Value::Object(raw));
    fig.insert(
        "symbolOverrides".into(),
        list(symbol.and_then(|s| get(s, "symbolOverrides"))),
    );
    fig.insert(
        "componentPropAssignments".into(),
        list(get(nc, "componentPropAssignments")),
    );
    fig.insert(
        "derivedSymbolData".into(),
        list(get(nc, "derivedSymbolData")),
    );
    fig.insert(
        "derivedSymbolDataLayoutVersion".into(),
        get(nc, "derivedSymbolDataLayoutVersion")
            .and_then(num)
            .map_or(Value::Null, n),
    );
    fig.insert(
        "uniformScaleFactor".into(),
        symbol
            .and_then(|s| get(s, "uniformScaleFactor"))
            .and_then(num)
            .map_or(Value::Null, n),
    );
    fig.insert("layout".into(), layout(nc));
    Ok(json!({
        "format": "fig",
        "id": id,
        "orderKey": chain(Some(nc), &["parentIndex", "position"]).cloned().unwrap_or(Value::Null),
        "editedFields": [],
        "drawio": null,
        "fig": Value::Object(fig),
    }))
}
