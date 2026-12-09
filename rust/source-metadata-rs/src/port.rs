//! The Rust port of `packages/fig/src/source-metadata.ts`.

#![forbid(unsafe_code)]

const T: &[&str] = &[
    "textData",
    "derivedTextData",
    "textUserLayoutVersion",
    "textExplicitLayoutVersion",
];
const S: &[&str] = &["strokeGeometry", "vectorData"];

/// `EDITED_RAW_FIELDS` (`packages/fig/src/source-metadata.ts:19`), as runs of raw field names.
fn edited_raw_fields(key: &str) -> &'static [&'static [&'static str]] {
    match key {
        "fillStyleId" => &[&["styleIdForFill"]],
        "strokeStyleId" => &[&["styleIdForStrokeFill"]],
        "textStyleId" => &[&["styleIdForText"]],
        "effectStyleId" => &[&["styleIdForEffect"]],
        "gridStyleId" => &[&["styleIdForGrid"]],
        "fills" => &[&["fillPaints", "backgroundPaints", "backgroundColor"]],
        "strokes" => &[&["strokePaints"]],
        "effects" => &[&["effects"]],
        "blendMode" => &[&["blendMode"]],
        "layoutGrids" => &[&["layoutGrids"]],
        "guides" => &[&["guides"]],
        "exportSettings" => &[&["exportSettings"]],
        "status" => &[&["sectionStatusInfo"]],
        "cornerRadius" => &[&["cornerRadius"]],
        "independentCorners" => &[&["rectangleCornerRadiiIndependent"]],
        "topLeftRadius" => &[&[
            "rectangleTopLeftCornerRadius",
            "rectangleCornerRadiiIndependent",
        ]],
        "topRightRadius" => &[&[
            "rectangleTopRightCornerRadius",
            "rectangleCornerRadiiIndependent",
        ]],
        "bottomLeftRadius" => &[&[
            "rectangleBottomLeftCornerRadius",
            "rectangleCornerRadiiIndependent",
        ]],
        "bottomRightRadius" => &[&[
            "rectangleBottomRightCornerRadius",
            "rectangleCornerRadiiIndependent",
        ]],
        "cornerSmoothing" => &[&["cornerSmoothing"]],
        "borderTopWeight" => &[&["borderTopWeight"], S],
        "borderRightWeight" => &[&["borderRightWeight"], S],
        "borderBottomWeight" => &[&["borderBottomWeight"], S],
        "borderLeftWeight" => &[&["borderLeftWeight"], S],
        "independentStrokeWeights" => &[
            &[
                "borderStrokeWeightsIndependent",
                "borderTopWeight",
                "borderRightWeight",
                "borderBottomWeight",
                "borderLeftWeight",
            ],
            S,
        ],
        "strokeWeight" => &[&["strokeWeight"], S],
        "strokeAlign" => &[&["strokeAlign"], S],
        "strokeJoin" => &[&["strokeJoin"], S],
        "strokeMiterLimit" => &[&["miterLimit"], S],
        "strokeCap" => &[S],
        "dashPattern" => &[S],
        "text" => &[T],
        "styleRuns" => &[T],
        "fontSize" => &[&["fontSize"], T],
        "fontFamily" => &[&["fontName", "fontVersion"], T],
        "fontWeight" => &[&["semanticWeight"], T],
        "italic" => &[&["semanticItalic"], T],
        "fontStyle" => &[&["fontName", "fontVersion"], T],
        "textAlignHorizontal" => &[&["textAlignHorizontal"], T],
        "textAlignVertical" => &[&["textAlignVertical"], T],
        "lineHeight" => &[&["lineHeight"], T],
        "letterSpacing" => &[&["letterSpacing", "textTracking"], T],
        "textAutoResize" => &[&["textAutoResize"], T],
        "textDecorationStyle" => &[&["textDecorationStyle"], T],
        "textDecorationThickness" => &[&["textDecorationThickness"], T],
        "textDecorationFills" => &[&["textDecorationFillPaints"], T],
        "textUnderlineOffset" => &[&["textUnderlineOffset"], T],
        "leadingTrim" => &[&["leadingTrim"], T],
        "maxLines" => &[&["maxLines"], T],
        "textParagraphs" => &[T],
        "listSpacing" => &[&["listSpacing"], T],
        "paragraphSpacing" => &[&["paragraphSpacing"], T],
        "paragraphIndent" => &[&["paragraphIndent"], T],
        "hangingList" => &[&["hangingList"], T],
        "fontVariations" => &[&["fontVariations"], T],
        "opticalSizeFromFontSize" => &[&["detachOpticalSizeFromFontSize"], T],
        "fontFeatures" => &[
            &[
                "fontVariantCommonLigatures",
                "fontVariantContextualLigatures",
                "toggledOnOTFeatures",
                "toggledOffOTFeatures",
            ],
            T,
        ],
        "minWidth" => &[&["minSize"]],
        "minHeight" => &[&["minSize"]],
        "maxWidth" => &[&["maxSize"]],
        "maxHeight" => &[&["maxSize"]],
        "vectorNetwork" => &[&["vectorData", "fillGeometry", "strokeGeometry"]],
        "fillGeometry" => &[&["fillGeometry", "vectorData"]],
        "strokeGeometry" => &[&["strokeGeometry", "vectorData"]],
        "isMask" => &[&["mask"]],
        "maskType" => &[&["maskType"]],
        "maskIsOutline" => &[&["maskIsOutline"]],
        "componentPropertyDefinitions" => &[&["componentPropDefs"]],
        "componentPropertyReferences" => &[&["componentPropRefs"]],
        "componentPropertyAssignments" => &[&["componentPropAssignments"]],
        "variantPropSpecs" => &[&["variantPropSpecs"]],
        "prototypeReactions" => &[&["prototypeInteractions"]],
        "overflowDirection" => &[&["scrollDirection"]],
        _ => &[],
    }
}

/// Port of `staleFigmaRawFields` (`packages/fig/src/source-metadata.ts:108`).
pub fn stale_figma_raw_fields(
    edited_fields: Option<Vec<String>>,
) -> Result<serde_json::Value, String> {
    let mut set: Vec<&str> = Vec::new();
    for key in edited_fields.unwrap_or_default() {
        for run in edited_raw_fields(&key) {
            for field in *run {
                if !set.contains(field) {
                    set.push(field);
                }
            }
        }
    }
    Ok(serde_json::json!({ "$set": set }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_and_dedupes() {
        let out = stale_figma_raw_fields(Some(vec!["strokeCap".into(), "fillGeometry".into()]));
        assert_eq!(
            out,
            Ok(serde_json::json!({ "$set": ["strokeGeometry", "vectorData", "fillGeometry"] }))
        );
        assert_eq!(
            stale_figma_raw_fields(None),
            Ok(serde_json::json!({ "$set": [] }))
        );
        assert_eq!(
            stale_figma_raw_fields(Some(vec!["width".into()])),
            Ok(serde_json::json!({ "$set": [] }))
        );
    }
}
