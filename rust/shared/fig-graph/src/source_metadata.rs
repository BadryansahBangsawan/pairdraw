//! Port of `packages/fig/src/source-metadata.ts` (`staleFigmaRawFields`, `effectiveFigmaRawNodeFields`).

use std::collections::HashSet;

use js_value::{JsObject, JsValue};
use scene_graph::types::{JsString, Matrix, SceneNode, Vector};

const TEXT_DERIVED_RAW_FIELDS: &[&str] = &[
    "textData",
    "derivedTextData",
    "textUserLayoutVersion",
    "textExplicitLayoutVersion",
];

const STROKE_GEOMETRY_RAW_FIELDS: &[&str] = &["strokeGeometry", "vectorData"];

fn edited_raw_fields(key: &str) -> &'static [&'static str] {
    match key {
        "fillStyleId" => &["styleIdForFill"],
        "strokeStyleId" => &["styleIdForStrokeFill"],
        "textStyleId" => &["styleIdForText"],
        "effectStyleId" => &["styleIdForEffect"],
        "gridStyleId" => &["styleIdForGrid"],
        "fills" => &["fillPaints", "backgroundPaints", "backgroundColor"],
        "strokes" => &["strokePaints"],
        "effects" => &["effects"],
        "blendMode" => &["blendMode"],
        "layoutGrids" => &["layoutGrids"],
        "guides" => &["guides"],
        "exportSettings" => &["exportSettings"],
        "status" => &["sectionStatusInfo"],
        "cornerRadius" => &["cornerRadius"],
        "independentCorners" => &["rectangleCornerRadiiIndependent"],
        "topLeftRadius" => &[
            "rectangleTopLeftCornerRadius",
            "rectangleCornerRadiiIndependent",
        ],
        "topRightRadius" => &[
            "rectangleTopRightCornerRadius",
            "rectangleCornerRadiiIndependent",
        ],
        "bottomLeftRadius" => &[
            "rectangleBottomLeftCornerRadius",
            "rectangleCornerRadiiIndependent",
        ],
        "bottomRightRadius" => &[
            "rectangleBottomRightCornerRadius",
            "rectangleCornerRadiiIndependent",
        ],
        "cornerSmoothing" => &["cornerSmoothing"],
        "borderTopWeight" => &["borderTopWeight", "strokeGeometry", "vectorData"],
        "borderRightWeight" => &["borderRightWeight", "strokeGeometry", "vectorData"],
        "borderBottomWeight" => &["borderBottomWeight", "strokeGeometry", "vectorData"],
        "borderLeftWeight" => &["borderLeftWeight", "strokeGeometry", "vectorData"],
        "independentStrokeWeights" => &[
            "borderStrokeWeightsIndependent",
            "borderTopWeight",
            "borderRightWeight",
            "borderBottomWeight",
            "borderLeftWeight",
            "strokeGeometry",
            "vectorData",
        ],
        "strokeWeight" => &["strokeWeight", "strokeGeometry", "vectorData"],
        "strokeAlign" => &["strokeAlign", "strokeGeometry", "vectorData"],
        "strokeJoin" => &["strokeJoin", "strokeGeometry", "vectorData"],
        "strokeMiterLimit" => &["miterLimit", "strokeGeometry", "vectorData"],
        "strokeCap" | "dashPattern" => STROKE_GEOMETRY_RAW_FIELDS,
        "text" | "styleRuns" | "textParagraphs" | "listSpacing" | "paragraphSpacing"
        | "paragraphIndent" | "hangingList" | "fontVariations" => TEXT_DERIVED_RAW_FIELDS,
        "fontSize" => &[
            "fontSize",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "fontFamily" | "fontStyle" => &[
            "fontName",
            "fontVersion",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "fontWeight" => &[
            "semanticWeight",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "italic" => &[
            "semanticItalic",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textAlignHorizontal" => &[
            "textAlignHorizontal",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textAlignVertical" => &[
            "textAlignVertical",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "lineHeight" => &[
            "lineHeight",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "letterSpacing" => &[
            "letterSpacing",
            "textTracking",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textAutoResize" => &[
            "textAutoResize",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textDecorationStyle" => &[
            "textDecorationStyle",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textDecorationThickness" => &[
            "textDecorationThickness",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textDecorationFills" => &[
            "textDecorationFillPaints",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "textUnderlineOffset" => &[
            "textUnderlineOffset",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "leadingTrim" => &[
            "leadingTrim",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "maxLines" => &[
            "maxLines",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "opticalSizeFromFontSize" => &[
            "detachOpticalSizeFromFontSize",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "fontFeatures" => &[
            "fontVariantCommonLigatures",
            "fontVariantContextualLigatures",
            "toggledOnOTFeatures",
            "toggledOffOTFeatures",
            "textData",
            "derivedTextData",
            "textUserLayoutVersion",
            "textExplicitLayoutVersion",
        ],
        "minWidth" | "minHeight" => &["minSize"],
        "maxWidth" | "maxHeight" => &["maxSize"],
        "vectorNetwork" => &["vectorData", "fillGeometry", "strokeGeometry"],
        "fillGeometry" => &["fillGeometry", "vectorData"],
        "strokeGeometry" => &["strokeGeometry", "vectorData"],
        "isMask" => &["mask"],
        "maskType" => &["maskType"],
        "maskIsOutline" => &["maskIsOutline"],
        "componentPropertyDefinitions" => &["componentPropDefs"],
        "componentPropertyReferences" => &["componentPropRefs"],
        "componentPropertyAssignments" => &["componentPropAssignments"],
        "variantPropSpecs" => &["variantPropSpecs"],
        "prototypeReactions" => &["prototypeInteractions"],
        "overflowDirection" => &["scrollDirection"],
        _ => &[],
    }
}

pub fn stale_figma_raw_fields(edited_fields: &[JsString]) -> HashSet<&'static str> {
    let mut set = HashSet::new();
    for field in edited_fields {
        for &raw in edited_raw_fields(&field.to_string()) {
            set.insert(raw);
        }
    }
    set
}

pub fn effective_figma_raw_node_fields(node: &SceneNode) -> JsObject {
    let Some(source) = node.source.value() else {
        return JsObject::new();
    };
    let stale = stale_figma_raw_fields(&source.edited_fields);
    let mut out = JsObject::new();
    for (k, v) in &source.fig.raw_node_fields.0 {
        if stale.is_empty() || !stale.contains(k.to_string().as_str()) {
            out.insert(k.0.as_slice(), v.clone());
        }
    }
    out
}

pub struct EffectiveFigmaSourcePayload {
    pub raw_node_fields: JsObject,
    pub raw_size: Option<Vector>,
    pub raw_transform: Option<Matrix>,
}

pub fn effective_figma_source_payload(node: &SceneNode) -> EffectiveFigmaSourcePayload {
    let Some(source) = node.source.value() else {
        return EffectiveFigmaSourcePayload {
            raw_node_fields: JsObject::new(),
            raw_size: None,
            raw_transform: None,
        };
    };
    let edited = &source.edited_fields;
    let size_edited = edited.iter().any(|k| {
        let s = k.to_string();
        s == "width" || s == "height"
    });
    let transform_edited = edited.iter().any(|k| {
        let s = k.to_string();
        matches!(s.as_str(), "x" | "y" | "rotation" | "flipX" | "flipY")
    });
    EffectiveFigmaSourcePayload {
        raw_node_fields: effective_figma_raw_node_fields(node),
        raw_size: if size_edited {
            None
        } else {
            source.fig.raw_size.clone()
        },
        raw_transform: if transform_edited {
            None
        } else {
            source.fig.raw_transform.clone()
        },
    }
}

pub fn read_effective_figma_raw_field(node: &SceneNode, field: &str) -> Option<JsValue> {
    let source = node.source.value()?;
    if stale_figma_raw_fields(&source.edited_fields).contains(field) {
        return None;
    }
    source
        .fig
        .raw_node_fields
        .0
        .iter()
        .find(|(k, _)| k == field)
        .map(|(_, v)| v.clone())
}
