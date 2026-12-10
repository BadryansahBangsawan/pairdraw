//! The instance field lists of `packages/scene-graph/src/instances/fields.ts`, in its order, with
//! every spread expanded (and `difference` applied) as the TS module evaluates them. Names are
//! spelled here once so units use them instead of spelling them again (ADR-022).

/// `INSTANCE_SYNC_TEXT_PROPS`: text fields an instance syncs, `TEXT_STYLE_FIELDS` expanded.
// fields.ts:10
pub const INSTANCE_SYNC_TEXT_PROPS: &[&str] = &[
    "name",
    "text",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "italic",
    "lineHeight",
    "letterSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "textAlignHorizontal",
    "textAlignVertical",
    "textCase",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationFills",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "opticalSizeFromFontSize",
    "textDirection",
    "textAutoResize",
    "textTruncation",
    "maxLines",
    "leadingTrim",
    "listSpacing",
    "hangingList",
    "styleRuns",
    "textParagraphs",
];

/// `INSTANCE_SYNC_FIELD_OWNERS`: a field and the field that owns it, in key order.
// fields.ts:27
pub const INSTANCE_SYNC_FIELD_OWNERS: &[(&str, &str)] = &[
    ("fillStyleId", "fills"),
    ("strokeStyleId", "strokes"),
    ("effectStyleId", "effects"),
    ("textStyleId", "text"),
    ("gridStyleId", "layoutGrids"),
    ("styleRuns", "text"),
    ("textParagraphs", "text"),
];

/// `INSTANCE_FOLLOWED_FIELDS`: fields an instance always follows, `TRANSFORM_FIELDS` expanded.
// fields.ts:42
pub const INSTANCE_FOLLOWED_FIELDS: &[&str] = &[
    "x",
    "y",
    "rotation",
    "flipX",
    "flipY",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "horizontalConstraint",
    "verticalConstraint",
    "layoutPositioning",
    "counterAxisAlignContent",
    "isMask",
    "maskType",
    "arcData",
    "pointCount",
    "starInnerRadius",
    "booleanOperation",
    "shapeWithTextType",
    "shapeUserHeight",
    "shapeTruncates",
];

/// `INSTANCE_SYNC_PROPS`: its spreads expanded, less `INSTANCE_FOLLOWED_FIELDS`.
// fields.ts:65
pub const INSTANCE_SYNC_PROPS: &[&str] = &[
    "width",
    "height",
    "targetAspectRatio",
    "fills",
    "strokes",
    "effects",
    "opacity",
    "blendMode",
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
    "independentStrokeWeights",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "layoutAlignSelf",
    "itemReverseZIndex",
    "gridPosition",
    "clipsContent",
    "overflowDirection",
    "scrollBehavior",
    "layoutGrids",
    "boundVariables",
    "variableModes",
    "fillStyleId",
    "strokeStyleId",
    "textStyleId",
    "effectStyleId",
    "gridStyleId",
];

/// `INSTANCE_SYNC_CHILD_PROPS` (private in TS).
// fields.ts:91
pub const INSTANCE_SYNC_CHILD_PROPS: &[&str] = &["layoutGrow", "layoutAlignSelf", "locked"];

/// `INSTANCE_OVERRIDE_FIELDS`: its spreads expanded, duplicates kept as the TS array keeps them.
// fields.ts:94
pub const INSTANCE_OVERRIDE_FIELDS: &[&str] = &[
    "width",
    "height",
    "targetAspectRatio",
    "fills",
    "strokes",
    "effects",
    "opacity",
    "blendMode",
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
    "independentStrokeWeights",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "layoutAlignSelf",
    "itemReverseZIndex",
    "gridPosition",
    "clipsContent",
    "overflowDirection",
    "scrollBehavior",
    "layoutGrids",
    "boundVariables",
    "variableModes",
    "fillStyleId",
    "strokeStyleId",
    "textStyleId",
    "effectStyleId",
    "gridStyleId",
    "name",
    "text",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "italic",
    "lineHeight",
    "letterSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "textAlignHorizontal",
    "textAlignVertical",
    "textCase",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationFills",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "opticalSizeFromFontSize",
    "textDirection",
    "textAutoResize",
    "textTruncation",
    "maxLines",
    "leadingTrim",
    "listSpacing",
    "hangingList",
    "styleRuns",
    "textParagraphs",
    "layoutGrow",
    "layoutAlignSelf",
    "locked",
    "visible",
];

/// `INSTANCE_SYNC_FIELDS`: `INSTANCE_OVERRIDE_FIELDS` then `INSTANCE_FOLLOWED_FIELDS`.
// fields.ts:102
pub const INSTANCE_SYNC_FIELDS: &[&str] = &[
    "width",
    "height",
    "targetAspectRatio",
    "fills",
    "strokes",
    "effects",
    "opacity",
    "blendMode",
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
    "independentStrokeWeights",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "layoutAlignSelf",
    "itemReverseZIndex",
    "gridPosition",
    "clipsContent",
    "overflowDirection",
    "scrollBehavior",
    "layoutGrids",
    "boundVariables",
    "variableModes",
    "fillStyleId",
    "strokeStyleId",
    "textStyleId",
    "effectStyleId",
    "gridStyleId",
    "name",
    "text",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "italic",
    "lineHeight",
    "letterSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "textAlignHorizontal",
    "textAlignVertical",
    "textCase",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationFills",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "opticalSizeFromFontSize",
    "textDirection",
    "textAutoResize",
    "textTruncation",
    "maxLines",
    "leadingTrim",
    "listSpacing",
    "hangingList",
    "styleRuns",
    "textParagraphs",
    "layoutGrow",
    "layoutAlignSelf",
    "locked",
    "visible",
    "x",
    "y",
    "rotation",
    "flipX",
    "flipY",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "horizontalConstraint",
    "verticalConstraint",
    "layoutPositioning",
    "counterAxisAlignContent",
    "isMask",
    "maskType",
    "arcData",
    "pointCount",
    "starInnerRadius",
    "booleanOperation",
    "shapeWithTextType",
    "shapeUserHeight",
    "shapeTruncates",
];

/// `INSTANCE_FRAME_FOLLOWED_FIELDS`.
// fields.ts:111
pub const INSTANCE_FRAME_FOLLOWED_FIELDS: &[&str] = &[
    "layoutPositioning",
    "layoutGrow",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
];

#[cfg(test)]
mod tests {
    use super::*;
    use js_json::Json;

    /// Printed by Node 26 (`node --import="$(sh rust/parity/node-tools.sh)" fields.mjs "$PWD"`,
    /// from the worktree root) with this script as `fields.mjs`:
    ///
    /// ```js
    /// const f = await import(process.argv[2] + '/packages/scene-graph/src/instances/fields.ts')
    /// const names = ['INSTANCE_SYNC_TEXT_PROPS', 'INSTANCE_SYNC_FIELD_OWNERS',
    ///   'INSTANCE_FOLLOWED_FIELDS', 'INSTANCE_SYNC_PROPS', 'INSTANCE_OVERRIDE_FIELDS',
    ///   'INSTANCE_SYNC_FIELDS', 'INSTANCE_FRAME_FOLLOWED_FIELDS']
    /// console.log(JSON.stringify(Object.fromEntries(names.map((k) => [k, f[k]]))))
    /// ```
    const FROM_NODE: &str = r#"{"INSTANCE_SYNC_TEXT_PROPS":["name","text","fontFamily","fontSize","fontWeight","italic","lineHeight","letterSpacing","paragraphSpacing","paragraphIndent","textAlignHorizontal","textAlignVertical","textCase","textDecoration","textDecorationStyle","textDecorationThickness","textUnderlineOffset","textDecorationFills","textDecorationSkipInk","fontFeatures","fontVariations","opticalSizeFromFontSize","textDirection","textAutoResize","textTruncation","maxLines","leadingTrim","listSpacing","hangingList","styleRuns","textParagraphs"],"INSTANCE_SYNC_FIELD_OWNERS":{"fillStyleId":"fills","strokeStyleId":"strokes","effectStyleId":"effects","textStyleId":"text","gridStyleId":"layoutGrids","styleRuns":"text","textParagraphs":"text"},"INSTANCE_FOLLOWED_FIELDS":["x","y","rotation","flipX","flipY","minWidth","maxWidth","minHeight","maxHeight","horizontalConstraint","verticalConstraint","layoutPositioning","counterAxisAlignContent","isMask","maskType","arcData","pointCount","starInnerRadius","booleanOperation","shapeWithTextType","shapeUserHeight","shapeTruncates"],"INSTANCE_SYNC_PROPS":["width","height","targetAspectRatio","fills","strokes","effects","opacity","blendMode","strokeWeight","strokeAlign","strokeCap","strokeJoin","strokeMiterLimit","dashPattern","independentStrokeWeights","borderTopWeight","borderRightWeight","borderBottomWeight","borderLeftWeight","cornerRadius","topLeftRadius","topRightRadius","bottomRightRadius","bottomLeftRadius","independentCorners","cornerSmoothing","layoutMode","layoutDirection","layoutWrap","primaryAxisAlign","counterAxisAlign","primaryAxisSizing","counterAxisSizing","itemSpacing","counterAxisSpacing","paddingTop","paddingRight","paddingBottom","paddingLeft","strokesIncludedInLayout","gridTemplateColumns","gridTemplateRows","gridColumnGap","gridRowGap","layoutAlignSelf","itemReverseZIndex","gridPosition","clipsContent","overflowDirection","scrollBehavior","layoutGrids","boundVariables","variableModes","fillStyleId","strokeStyleId","textStyleId","effectStyleId","gridStyleId"],"INSTANCE_OVERRIDE_FIELDS":["width","height","targetAspectRatio","fills","strokes","effects","opacity","blendMode","strokeWeight","strokeAlign","strokeCap","strokeJoin","strokeMiterLimit","dashPattern","independentStrokeWeights","borderTopWeight","borderRightWeight","borderBottomWeight","borderLeftWeight","cornerRadius","topLeftRadius","topRightRadius","bottomRightRadius","bottomLeftRadius","independentCorners","cornerSmoothing","layoutMode","layoutDirection","layoutWrap","primaryAxisAlign","counterAxisAlign","primaryAxisSizing","counterAxisSizing","itemSpacing","counterAxisSpacing","paddingTop","paddingRight","paddingBottom","paddingLeft","strokesIncludedInLayout","gridTemplateColumns","gridTemplateRows","gridColumnGap","gridRowGap","layoutAlignSelf","itemReverseZIndex","gridPosition","clipsContent","overflowDirection","scrollBehavior","layoutGrids","boundVariables","variableModes","fillStyleId","strokeStyleId","textStyleId","effectStyleId","gridStyleId","name","text","fontFamily","fontSize","fontWeight","italic","lineHeight","letterSpacing","paragraphSpacing","paragraphIndent","textAlignHorizontal","textAlignVertical","textCase","textDecoration","textDecorationStyle","textDecorationThickness","textUnderlineOffset","textDecorationFills","textDecorationSkipInk","fontFeatures","fontVariations","opticalSizeFromFontSize","textDirection","textAutoResize","textTruncation","maxLines","leadingTrim","listSpacing","hangingList","styleRuns","textParagraphs","layoutGrow","layoutAlignSelf","locked","visible"],"INSTANCE_SYNC_FIELDS":["width","height","targetAspectRatio","fills","strokes","effects","opacity","blendMode","strokeWeight","strokeAlign","strokeCap","strokeJoin","strokeMiterLimit","dashPattern","independentStrokeWeights","borderTopWeight","borderRightWeight","borderBottomWeight","borderLeftWeight","cornerRadius","topLeftRadius","topRightRadius","bottomRightRadius","bottomLeftRadius","independentCorners","cornerSmoothing","layoutMode","layoutDirection","layoutWrap","primaryAxisAlign","counterAxisAlign","primaryAxisSizing","counterAxisSizing","itemSpacing","counterAxisSpacing","paddingTop","paddingRight","paddingBottom","paddingLeft","strokesIncludedInLayout","gridTemplateColumns","gridTemplateRows","gridColumnGap","gridRowGap","layoutAlignSelf","itemReverseZIndex","gridPosition","clipsContent","overflowDirection","scrollBehavior","layoutGrids","boundVariables","variableModes","fillStyleId","strokeStyleId","textStyleId","effectStyleId","gridStyleId","name","text","fontFamily","fontSize","fontWeight","italic","lineHeight","letterSpacing","paragraphSpacing","paragraphIndent","textAlignHorizontal","textAlignVertical","textCase","textDecoration","textDecorationStyle","textDecorationThickness","textUnderlineOffset","textDecorationFills","textDecorationSkipInk","fontFeatures","fontVariations","opticalSizeFromFontSize","textDirection","textAutoResize","textTruncation","maxLines","leadingTrim","listSpacing","hangingList","styleRuns","textParagraphs","layoutGrow","layoutAlignSelf","locked","visible","x","y","rotation","flipX","flipY","minWidth","maxWidth","minHeight","maxHeight","horizontalConstraint","verticalConstraint","layoutPositioning","counterAxisAlignContent","isMask","maskType","arcData","pointCount","starInnerRadius","booleanOperation","shapeWithTextType","shapeUserHeight","shapeTruncates"],"INSTANCE_FRAME_FOLLOWED_FIELDS":["layoutPositioning","layoutGrow","minWidth","maxWidth","minHeight","maxHeight"]}"#;

    fn text(json: &Json) -> String {
        match json {
            Json::Str(units) => String::from_utf16_lossy(units),
            _ => String::new(),
        }
    }

    fn member<'a>(name: &str, root: &'a Json) -> Option<&'a Json> {
        let Json::Obj(entries) = root else {
            return None;
        };
        entries
            .iter()
            .find(|(key, _)| String::from_utf16_lossy(key) == name)
            .map(|(_, value)| value)
    }

    fn list(name: &str, root: &Json) -> Vec<String> {
        match member(name, root) {
            Some(Json::Arr(items)) => items.iter().map(text).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn lists_match_the_ts_module() {
        let units: Vec<u16> = FROM_NODE.encode_utf16().collect();
        let root = js_json::parse(&units).unwrap_or(Json::Null);
        let cases: [(&str, &[&str]); 6] = [
            ("INSTANCE_SYNC_TEXT_PROPS", INSTANCE_SYNC_TEXT_PROPS),
            ("INSTANCE_FOLLOWED_FIELDS", INSTANCE_FOLLOWED_FIELDS),
            ("INSTANCE_SYNC_PROPS", INSTANCE_SYNC_PROPS),
            ("INSTANCE_OVERRIDE_FIELDS", INSTANCE_OVERRIDE_FIELDS),
            ("INSTANCE_SYNC_FIELDS", INSTANCE_SYNC_FIELDS),
            (
                "INSTANCE_FRAME_FOLLOWED_FIELDS",
                INSTANCE_FRAME_FOLLOWED_FIELDS,
            ),
        ];
        for (name, rust) in cases {
            assert_eq!(list(name, &root), rust, "{name}");
        }
        let owners: Vec<(String, String)> = match member("INSTANCE_SYNC_FIELD_OWNERS", &root) {
            Some(Json::Obj(entries)) => entries
                .iter()
                .map(|(key, value)| (String::from_utf16_lossy(key), text(value)))
                .collect(),
            _ => Vec::new(),
        };
        let rust: Vec<(String, String)> = INSTANCE_SYNC_FIELD_OWNERS
            .iter()
            .map(|(field, owner)| ((*field).to_owned(), (*owner).to_owned()))
            .collect();
        assert_eq!(owners, rust);
        let child: Vec<&str> = INSTANCE_OVERRIDE_FIELDS[89..92].to_vec();
        assert_eq!(child, INSTANCE_SYNC_CHILD_PROPS);
    }
}
