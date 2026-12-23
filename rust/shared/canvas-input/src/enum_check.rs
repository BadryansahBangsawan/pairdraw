// Generated from rust/shared/scene-graph/src/types/generated.rs (js_enum! and decode_* fields).
// Do not edit by hand; regenerate when the generated types change.
use serde_json::Value;

const NODE_PATCH_ENUMS: &[(&str, &[&str])] = &[
    (
        "blendMode",
        &[
            "COLOR",
            "COLOR_BURN",
            "COLOR_DODGE",
            "DARKEN",
            "DIFFERENCE",
            "EXCLUSION",
            "HARD_LIGHT",
            "HUE",
            "LIGHTEN",
            "LINEAR_BURN",
            "LINEAR_DODGE",
            "LUMINOSITY",
            "MULTIPLY",
            "NORMAL",
            "OVERLAY",
            "PASS_THROUGH",
            "SATURATION",
            "SCREEN",
            "SOFT_LIGHT",
        ],
    ),
    (
        "booleanOperation",
        &["EXCLUDE", "INTERSECT", "SUBTRACT", "UNION"],
    ),
    (
        "connectorEndCap",
        &[
            "ARROW_EQUILATERAL",
            "ARROW_LINES",
            "CIRCLE_FILLED",
            "DIAMOND_FILLED",
            "NONE",
            "ROUND",
            "SQUARE",
            "TRIANGLE_FILLED",
        ],
    ),
    ("connectorLineType", &["CURVED", "ELBOWED", "STRAIGHT"]),
    (
        "connectorStartCap",
        &[
            "ARROW_EQUILATERAL",
            "ARROW_LINES",
            "CIRCLE_FILLED",
            "DIAMOND_FILLED",
            "NONE",
            "ROUND",
            "SQUARE",
            "TRIANGLE_FILLED",
        ],
    ),
    (
        "counterAxisAlign",
        &["BASELINE", "CENTER", "MAX", "MIN", "STRETCH"],
    ),
    ("counterAxisAlignContent", &["AUTO", "SPACE_BETWEEN"]),
    ("counterAxisSizing", &["FIXED", "HUG"]),
    (
        "gridChildHorizontalAlign",
        &["AUTO", "CENTER", "MAX", "MIN"],
    ),
    ("gridChildVerticalAlign", &["AUTO", "CENTER", "MAX", "MIN"]),
    ("handleMirroring", &["ANGLE", "ANGLE_AND_LENGTH", "NONE"]),
    (
        "horizontalConstraint",
        &["CENTER", "MAX", "MIN", "SCALE", "STRETCH"],
    ),
    (
        "layoutAlignSelf",
        &["AUTO", "BASELINE", "CENTER", "MAX", "MIN", "STRETCH"],
    ),
    ("layoutDirection", &["AUTO", "LTR", "RTL"]),
    ("layoutMode", &["GRID", "HORIZONTAL", "NONE", "VERTICAL"]),
    ("layoutPositioning", &["ABSOLUTE", "AUTO"]),
    ("layoutWrap", &["NO_WRAP", "WRAP"]),
    ("leadingTrim", &["CAP_HEIGHT", "NONE"]),
    ("maskType", &["ALPHA", "LUMINANCE", "VECTOR"]),
    (
        "overflowDirection",
        &["BOTH", "HORIZONTAL", "NONE", "VERTICAL"],
    ),
    (
        "primaryAxisAlign",
        &["CENTER", "MAX", "MIN", "SPACE_AROUND", "SPACE_BETWEEN"],
    ),
    ("primaryAxisSizing", &["FIXED", "HUG"]),
    ("scrollBehavior", &["FIXED", "SCROLLS", "STICKY_SCROLLS"]),
    (
        "shapeWithTextType",
        &[
            "ARROW_LEFT",
            "ARROW_RIGHT",
            "CHEVRON",
            "DIAMOND",
            "DOCUMENT_MULTIPLE",
            "DOCUMENT_SINGLE",
            "ELLIPSE",
            "ENG_DATABASE",
            "ENG_FILE",
            "ENG_FOLDER",
            "ENG_QUEUE",
            "HEXAGON",
            "INTERNAL_STORAGE",
            "MANUAL_INPUT",
            "OCTAGON",
            "OR",
            "PARALLELOGRAM_LEFT",
            "PARALLELOGRAM_RIGHT",
            "PENTAGON",
            "PLUS",
            "PREDEFINED_PROCESS",
            "ROUNDED_RECTANGLE",
            "SHIELD",
            "SPEECH_BUBBLE",
            "SQUARE",
            "STAR",
            "SUMMING_JUNCTION",
            "TRAPEZOID",
            "TRIANGLE_DOWN",
            "TRIANGLE_UP",
        ],
    ),
    ("strokeAlign", &["CENTER", "INSIDE", "OUTSIDE"]),
    (
        "strokeCap",
        &[
            "ARROW_EQUILATERAL",
            "ARROW_LINES",
            "CIRCLE_FILLED",
            "DIAMOND_FILLED",
            "NONE",
            "ROUND",
            "SQUARE",
            "TRIANGLE_FILLED",
        ],
    ),
    ("strokeJoin", &["BEVEL", "MITER", "ROUND"]),
    (
        "textAlignHorizontal",
        &["CENTER", "JUSTIFIED", "LEFT", "RIGHT"],
    ),
    ("textAlignVertical", &["BOTTOM", "CENTER", "TOP"]),
    (
        "textAutoResize",
        &["HEIGHT", "NONE", "TRUNCATE", "WIDTH_AND_HEIGHT"],
    ),
    ("textCase", &["LOWER", "ORIGINAL", "TITLE", "UPPER"]),
    ("textDecoration", &["NONE", "STRIKETHROUGH", "UNDERLINE"]),
    ("textDecorationStyle", &["DOTTED", "SOLID", "WAVY"]),
    ("textDirection", &["AUTO", "LTR", "RTL"]),
    ("textTruncation", &["DISABLED", "ENDING"]),
    (
        "type",
        &[
            "BOOLEAN_OPERATION",
            "CANVAS",
            "COMPONENT",
            "COMPONENT_SET",
            "CONNECTOR",
            "ELLIPSE",
            "FRAME",
            "GROUP",
            "INSTANCE",
            "LINE",
            "POLYGON",
            "RECTANGLE",
            "ROUNDED_RECTANGLE",
            "SCRIPT",
            "SECTION",
            "SHAPE_WITH_TEXT",
            "SLICE",
            "STAR",
            "STICKY",
            "TEXT",
            "VECTOR",
        ],
    ),
    (
        "verticalConstraint",
        &["CENTER", "MAX", "MIN", "SCALE", "STRETCH"],
    ),
];

const FILL_ENUMS: &[(&str, &[&str])] = &[
    (
        "blendMode",
        &[
            "COLOR",
            "COLOR_BURN",
            "COLOR_DODGE",
            "DARKEN",
            "DIFFERENCE",
            "EXCLUSION",
            "HARD_LIGHT",
            "HUE",
            "LIGHTEN",
            "LINEAR_BURN",
            "LINEAR_DODGE",
            "LUMINOSITY",
            "MULTIPLY",
            "NORMAL",
            "OVERLAY",
            "PASS_THROUGH",
            "SATURATION",
            "SCREEN",
            "SOFT_LIGHT",
        ],
    ),
    ("horizontalAlignment", &["CENTER", "END", "START"]),
    ("imageScaleMode", &["CROP", "FILL", "FIT", "TILE"]),
    ("noiseType", &["DUOTONE", "MONOTONE", "MULTITONE"]),
    (
        "patternTileType",
        &["HORIZONTAL_HEXAGONAL", "RECTANGULAR", "VERTICAL_HEXAGONAL"],
    ),
    (
        "type",
        &[
            "CUSTOM",
            "GRADIENT_ANGULAR",
            "GRADIENT_DIAMOND",
            "GRADIENT_LINEAR",
            "GRADIENT_RADIAL",
            "IMAGE",
            "MESH",
            "NOISE",
            "PATTERN",
            "SOLID",
            "VIDEO",
        ],
    ),
    ("verticalAlignment", &["CENTER", "END", "START"]),
];

const STROKE_ENUMS: &[(&str, &[&str])] = &[
    ("align", &["CENTER", "INSIDE", "OUTSIDE"]),
    (
        "blendMode",
        &[
            "COLOR",
            "COLOR_BURN",
            "COLOR_DODGE",
            "DARKEN",
            "DIFFERENCE",
            "EXCLUSION",
            "HARD_LIGHT",
            "HUE",
            "LIGHTEN",
            "LINEAR_BURN",
            "LINEAR_DODGE",
            "LUMINOSITY",
            "MULTIPLY",
            "NORMAL",
            "OVERLAY",
            "PASS_THROUGH",
            "SATURATION",
            "SCREEN",
            "SOFT_LIGHT",
        ],
    ),
    (
        "cap",
        &[
            "ARROW_EQUILATERAL",
            "ARROW_LINES",
            "CIRCLE_FILLED",
            "DIAMOND_FILLED",
            "NONE",
            "ROUND",
            "SQUARE",
            "TRIANGLE_FILLED",
        ],
    ),
    ("horizontalAlignment", &["CENTER", "END", "START"]),
    ("imageScaleMode", &["CROP", "FILL", "FIT", "TILE"]),
    ("join", &["BEVEL", "MITER", "ROUND"]),
    ("noiseType", &["DUOTONE", "MONOTONE", "MULTITONE"]),
    (
        "patternTileType",
        &["HORIZONTAL_HEXAGONAL", "RECTANGULAR", "VERTICAL_HEXAGONAL"],
    ),
    (
        "type",
        &[
            "CUSTOM",
            "GRADIENT_ANGULAR",
            "GRADIENT_DIAMOND",
            "GRADIENT_LINEAR",
            "GRADIENT_RADIAL",
            "IMAGE",
            "MESH",
            "NOISE",
            "PATTERN",
            "SOLID",
            "VIDEO",
        ],
    ),
    ("verticalAlignment", &["CENTER", "END", "START"]),
];

const ENDPOINT_ENUMS: &[(&str, &[&str])] = &[(
    "magnet",
    &[
        "ABSOLUTE",
        "AUTO",
        "AUTO_HORIZONTAL",
        "BOTTOM",
        "CENTER",
        "EDGE",
        "LEFT",
        "NONE",
        "RIGHT",
        "TOP",
    ],
)];

const CONTROL_POINT_ENUMS: &[(&str, &[&str])] = &[("direction", &["HORIZONTAL", "VERTICAL"])];

const LABEL_POSITION_ENUMS: &[(&str, &[&str])] = &[
    ("offAxis", &["ABOVE", "BELOW", "NONE"]),
    ("section", &["MIDDLE_TO_END", "MIDDLE_TO_START"]),
];

const GUIDE_ENUMS: &[(&str, &[&str])] = &[("axis", &["x", "y"])];

const VECTOR_VERTEX_ENUMS: &[(&str, &[&str])] =
    &[("handleMirroring", &["ANGLE", "ANGLE_AND_LENGTH", "NONE"])];

const VECTOR_REGION_ENUMS: &[(&str, &[&str])] = &[("windingRule", &["EVENODD", "NONZERO"])];

const HYPERLINK_TARGET_ENUMS: &[(&str, &[&str])] = &[("type", &["NODE", "URL"])];

const GEOMETRY_PATH_ENUMS: &[(&str, &[&str])] = &[("windingRule", &["EVENODD", "NONZERO"])];

const TEXT_LENGTH_ENUMS: &[(&str, &[&str])] = &[("unit", &["PERCENT", "PIXELS"])];

const GRID_TRACK_ENUMS: &[(&str, &[&str])] = &[("sizing", &["AUTO", "FIXED", "FR"])];

const TEXT_PARAGRAPH_ENUMS: &[(&str, &[&str])] = &[("listType", &["NONE", "ORDERED", "UNORDERED"])];

const LAYOUT_GRID_ENUMS: &[(&str, &[&str])] = &[
    ("alignment", &["CENTER", "MAX", "MIN", "STRETCH"]),
    ("axis", &["X", "Y"]),
    ("pattern", &["COLUMNS", "GRID", "ROWS", "STRIPES"]),
    ("type", &["CENTER", "MAX", "MIN", "STRETCH"]),
];

const ANNOTATION_ENUMS: &[(&str, &[&str])] =
    &[("fromNodeSide", &["BOTTOM", "LEFT", "RIGHT", "TOP"])];

const COMPONENT_PROP_DEF_ENUMS: &[(&str, &[&str])] = &[(
    "type",
    &["BOOLEAN", "INSTANCE_SWAP", "SLOT", "TEXT", "VARIANT"],
)];

const COMPONENT_PROP_REF_ENUMS: &[(&str, &[&str])] = &[(
    "field",
    &["INSTANCE_SWAP", "SLOT_CONTENT", "TEXT", "VISIBLE"],
)];

const CHARACTER_STYLE_ENUMS: &[(&str, &[&str])] = &[
    ("textCase", &["LOWER", "ORIGINAL", "TITLE", "UPPER"]),
    ("textDecoration", &["NONE", "STRIKETHROUGH", "UNDERLINE"]),
    ("textDecorationStyle", &["DOTTED", "SOLID", "WAVY"]),
];

const EXPORT_SETTING_ENUMS: &[(&str, &[&str])] = &[(
    "format",
    &["drawio", "html", "jpg", "pdf", "png", "pptx", "svg", "webp"],
)];

const BLEND_MODE_VALUES: &[&str] = &[
    "COLOR",
    "COLOR_BURN",
    "COLOR_DODGE",
    "DARKEN",
    "DIFFERENCE",
    "EXCLUSION",
    "HARD_LIGHT",
    "HUE",
    "LIGHTEN",
    "LINEAR_BURN",
    "LINEAR_DODGE",
    "LUMINOSITY",
    "MULTIPLY",
    "NORMAL",
    "OVERLAY",
    "PASS_THROUGH",
    "SATURATION",
    "SCREEN",
    "SOFT_LIGHT",
];
const NOISE_TYPE_VALUES: &[&str] = &["DUOTONE", "MONOTONE", "MULTITONE"];
const EFFECT_TYPE_VALUES: &[&str] = &[
    "BACKGROUND_BLUR",
    "DROP_SHADOW",
    "FOREGROUND_BLUR",
    "INNER_SHADOW",
    "LAYER_BLUR",
    "NOISE",
    "SHADER",
    "TEXTURE",
];

fn invalid(what: &str, value: &Value) -> String {
    format!("invalid enum {what}: {value}")
}

fn check_fields(
    obj: &serde_json::Map<String, Value>,
    fields: &[(&str, &[&str])],
    where_: &str,
) -> Result<(), String> {
    for (key, allowed) in fields {
        let Some(value) = obj.get(*key) else { continue };
        let Some(text) = value.as_str() else {
            return Err(invalid(&format!("{where_}.{key}"), value));
        };
        if !allowed.contains(&text) {
            return Err(invalid(&format!("{where_}.{key}"), value));
        }
    }
    Ok(())
}

fn check_array(
    value: Option<&Value>,
    fields: &[(&str, &[&str])],
    where_: &str,
) -> Result<(), String> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Ok(());
    };
    for (index, item) in items.iter().enumerate() {
        if let Some(obj) = item.as_object() {
            check_fields(obj, fields, &format!("{where_}[{index}]"))?;
        }
    }
    Ok(())
}

pub(crate) fn validate_patch_enums(value: &Value, where_: &str) -> Result<(), String> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    validate_patch_enums_obj(obj, where_)
}

pub(crate) fn validate_patch_enums_obj(
    obj: &serde_json::Map<String, Value>,
    where_: &str,
) -> Result<(), String> {
    check_fields(obj, NODE_PATCH_ENUMS, where_)?;
    check_array(
        obj.get("strokes"),
        STROKE_ENUMS,
        &format!("{where_}.strokes"),
    )?;
    check_array(obj.get("fills"), FILL_ENUMS, &format!("{where_}.fills"))?;
    check_array(
        obj.get("connectorControlPoints"),
        CONTROL_POINT_ENUMS,
        &format!("{where_}.connectorControlPoints"),
    )?;
    check_array(obj.get("guides"), GUIDE_ENUMS, &format!("{where_}.guides"))?;
    check_array(
        obj.get("layoutGrids"),
        LAYOUT_GRID_ENUMS,
        &format!("{where_}.layoutGrids"),
    )?;
    check_array(
        obj.get("measurements"),
        ANNOTATION_ENUMS,
        &format!("{where_}.measurements"),
    )?;
    check_array(
        obj.get("componentPropertyDefinitions"),
        COMPONENT_PROP_DEF_ENUMS,
        &format!("{where_}.componentPropertyDefinitions"),
    )?;
    check_array(
        obj.get("componentPropertyReferences"),
        COMPONENT_PROP_REF_ENUMS,
        &format!("{where_}.componentPropertyReferences"),
    )?;
    check_array(
        obj.get("exportSettings"),
        EXPORT_SETTING_ENUMS,
        &format!("{where_}.exportSettings"),
    )?;
    for key in ["fillGeometry", "strokeGeometry"] {
        let Some(paths) = obj.get(key).and_then(Value::as_array) else {
            continue;
        };
        for (index, path) in paths.iter().enumerate() {
            let Some(item) = path.as_object() else {
                continue;
            };
            let at = format!("{where_}.{key}[{index}]");
            check_fields(item, GEOMETRY_PATH_ENUMS, &at)?;
            check_array(item.get("fills"), FILL_ENUMS, &format!("{at}.fills"))?;
        }
    }
    check_array(
        obj.get("gridTemplateRows"),
        GRID_TRACK_ENUMS,
        &format!("{where_}.gridTemplateRows"),
    )?;
    check_array(
        obj.get("gridTemplateColumns"),
        GRID_TRACK_ENUMS,
        &format!("{where_}.gridTemplateColumns"),
    )?;
    check_array(
        obj.get("textParagraphs"),
        TEXT_PARAGRAPH_ENUMS,
        &format!("{where_}.textParagraphs"),
    )?;
    for key in ["letterSpacing", "lineHeight"] {
        if let Some(inner) = obj.get(key).and_then(Value::as_object) {
            check_fields(inner, TEXT_LENGTH_ENUMS, &format!("{where_}.{key}"))?;
        }
    }
    for key in ["connectorStart", "connectorEnd"] {
        if let Some(inner) = obj.get(key).and_then(Value::as_object) {
            check_fields(inner, ENDPOINT_ENUMS, &format!("{where_}.{key}"))?;
        }
    }
    if let Some(inner) = obj.get("connectorLabelPosition").and_then(Value::as_object) {
        check_fields(
            inner,
            LABEL_POSITION_ENUMS,
            &format!("{where_}.connectorLabelPosition"),
        )?;
    }
    if let Some(network) = obj.get("vectorNetwork").and_then(Value::as_object) {
        check_array(
            network.get("vertices"),
            VECTOR_VERTEX_ENUMS,
            &format!("{where_}.vectorNetwork.vertices"),
        )?;
        check_array(
            network.get("regions"),
            VECTOR_REGION_ENUMS,
            &format!("{where_}.vectorNetwork.regions"),
        )?;
    }
    if let Some(effects) = obj.get("effects").and_then(Value::as_array) {
        for (index, effect) in effects.iter().enumerate() {
            let Some(item) = effect.as_object() else {
                continue;
            };
            let at = format!("{where_}.effects[{index}]");
            if let Some(value) = item.get("type") {
                let ok = value
                    .as_str()
                    .is_some_and(|s| EFFECT_TYPE_VALUES.contains(&s));
                if !ok {
                    return Err(invalid(&format!("{at}.type"), value));
                }
            }
            if let Some(value) = item.get("blendMode") {
                let ok = value
                    .as_str()
                    .is_some_and(|s| BLEND_MODE_VALUES.contains(&s));
                if !ok {
                    return Err(invalid(&format!("{at}.blendMode"), value));
                }
            }
            if let Some(value) = item.get("noiseType") {
                let ok = value
                    .as_str()
                    .is_some_and(|s| NOISE_TYPE_VALUES.contains(&s));
                if !ok {
                    return Err(invalid(&format!("{at}.noiseType"), value));
                }
            }
        }
    }
    if let Some(runs) = obj.get("styleRuns").and_then(Value::as_array) {
        for (index, run) in runs.iter().enumerate() {
            if let Some(style) = run
                .as_object()
                .and_then(|r| r.get("style"))
                .and_then(Value::as_object)
            {
                let at = format!("{where_}.styleRuns[{index}].style");
                check_fields(style, CHARACTER_STYLE_ENUMS, &at)?;
                check_array(style.get("fills"), FILL_ENUMS, &format!("{at}.fills"))?;
                if let Some(link) = style.get("hyperlink").and_then(Value::as_object) {
                    check_fields(link, HYPERLINK_TARGET_ENUMS, &format!("{at}.hyperlink"))?;
                }
            }
        }
    }
    Ok(())
}
