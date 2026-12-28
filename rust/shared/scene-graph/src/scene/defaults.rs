//! The node a layer starts as (`node-defaults.ts`).

use std::sync::OnceLock;

use super::fields::{assign, assign_owned, set};
use super::rules::normalize_effects;
use crate::types::{
    Field, JsString, NodeField, NodePatch, SceneNode, Slot, decode_node, decode_node_patch,
};

/// `createDefaultNode(() => "ID", "RECTANGLE")` as canonical text; the type-dependent fields are
/// set per node below.
const TEMPLATE: &str = r#"{"annotations":[],"arcData":null,"autoRename":true,"blendMode":"PASS_THROUGH","booleanOperation":{"$undefined":true},"borderBottomWeight":0,"borderLeftWeight":0,"borderRightWeight":0,"borderTopWeight":0,"bottomLeftRadius":0,"bottomRightRadius":0,"boundVariables":{},"childIds":[],"clipsContent":false,"componentId":null,"componentKey":null,"componentPropertyAssignments":{},"componentPropertyDefinitions":[],"componentPropertyReferences":[],"componentPropertyValues":{},"componentScale":1,"connectorControlPoints":[],"connectorCurveHandles":null,"connectorEnd":null,"connectorEndCap":"ARROW_LINES","connectorLabelPosition":null,"connectorLineType":"ELBOWED","connectorStart":null,"connectorStartCap":"ROUND","cornerRadius":0,"cornerSmoothing":0,"counterAxisAlign":"MIN","counterAxisAlignContent":"AUTO","counterAxisSizing":"FIXED","counterAxisSpacing":0,"dashPattern":[],"derivedLayout":null,"derivedTextGlyphs":null,"derivedTextHeight":null,"effectStyleId":null,"effects":[],"expanded":true,"exportSettings":[],"fillGeometry":[],"fillStyleId":null,"fills":[],"flipX":false,"flipY":false,"fontFamily":"Inter","fontFeatures":[],"fontSize":14,"fontStyle":null,"fontVariations":[],"fontWeight":400,"gridChildHorizontalAlign":"AUTO","gridChildVerticalAlign":"AUTO","gridColumnGap":0,"gridPosition":null,"gridRowGap":0,"gridStyleId":null,"gridTemplateColumns":[],"gridTemplateRows":[],"guides":[],"handleMirroring":"NONE","hangingList":false,"height":100,"horizontalConstraint":"MIN","id":"ID","independentCorners":false,"independentStrokeWeights":false,"instanceOverrides":{"descendants":{"$map":[]},"self":{"$map":[]}},"internalOnly":false,"isExposedInstance":false,"isMask":false,"isPublishable":false,"isSymbolPublishable":false,"italic":false,"itemReverseZIndex":false,"itemSpacing":0,"layoutAlignSelf":"AUTO","layoutDirection":"AUTO","layoutGrids":[],"layoutGrow":0,"layoutMode":"NONE","layoutPositioning":"AUTO","layoutWrap":"NO_WRAP","leadingTrim":"NONE","letterSpacing":{"value":0,"unit":"PERCENT"},"librarySource":null,"lineHeight":null,"listSpacing":0,"locked":false,"maskIsOutline":false,"maskType":"ALPHA","maxHeight":null,"maxLines":null,"maxWidth":null,"measurements":[],"minHeight":null,"minWidth":null,"name":"Rectangle","opacity":1,"opticalSizeFromFontSize":true,"overflowDirection":"NONE","overrideKey":null,"paddingBottom":0,"paddingLeft":0,"paddingRight":0,"paddingTop":0,"paragraphIndent":0,"paragraphSpacing":0,"parentId":null,"pluginData":[],"pluginRelaunchData":[],"pointCount":5,"primaryAxisAlign":"MIN","primaryAxisSizing":"FIXED","prototypeReactions":[],"publishId":null,"publishedVersion":null,"rotation":0,"scrollBehavior":"SCROLLS","shapeTruncates":false,"shapeUserHeight":0,"shapeWithTextType":"SQUARE","sharedStyleType":null,"sharedSymbolVersion":null,"source":{"drawio":null,"editedFields":[],"fig":{"componentPropAssignments":[],"derivedSymbolData":[],"derivedSymbolDataLayoutVersion":null,"layout":null,"rawNodeFields":{},"rawSize":null,"rawTransform":null,"symbolOverrides":[],"uniformScaleFactor":null},"format":null,"id":null,"orderKey":null},"sourceLibraryKey":null,"starInnerRadius":0.38,"status":null,"strokeAlign":"INSIDE","strokeCap":"NONE","strokeGeometry":[],"strokeJoin":"MITER","strokeMiterLimit":4,"strokeStyleId":null,"strokeWeight":1,"strokes":[],"strokesIncludedInLayout":false,"styleRuns":[],"symbolDescription":"","symbolLinks":[],"targetAspectRatio":null,"text":"","textAlignHorizontal":"LEFT","textAlignVertical":"TOP","textAutoResize":"NONE","textCase":"ORIGINAL","textDecoration":"NONE","textDecorationFills":[],"textDecorationSkipInk":true,"textDecorationStyle":"SOLID","textDecorationThickness":null,"textDirection":"AUTO","textLanguage":null,"textParagraphs":[],"textPathBox":null,"textPathData":null,"textPicture":null,"textStyleId":null,"textTruncation":"DISABLED","textUnderlineOffset":null,"topLeftRadius":0,"topRightRadius":0,"type":"RECTANGLE","variableAssignmentScales":{},"variableBindingScales":{},"variableModes":{},"variantPropSpecs":[],"vectorNetwork":null,"verticalConstraint":"MIN","visible":true,"width":100,"x":0,"y":0}"#;

fn template() -> Result<&'static SceneNode, String> {
    static NODE: OnceLock<Result<SceneNode, String>> = OnceLock::new();
    NODE.get_or_init(|| decode_node(TEMPLATE))
        .as_ref()
        .map_err(Clone::clone)
}

/// `FRAME_LAYOUT_DEFAULTS`: auto layout fields and the value each holds without auto layout.
pub const FRAME_LAYOUT_DEFAULTS: [(&str, &str); 13] = [
    ("layoutMode", "\"NONE\""),
    ("layoutDirection", "\"AUTO\""),
    ("layoutWrap", "\"NO_WRAP\""),
    ("primaryAxisAlign", "\"MIN\""),
    ("counterAxisAlign", "\"MIN\""),
    ("primaryAxisSizing", "\"FIXED\""),
    ("counterAxisSizing", "\"FIXED\""),
    ("itemSpacing", "0"),
    ("counterAxisSpacing", "0"),
    ("paddingTop", "0"),
    ("paddingRight", "0"),
    ("paddingBottom", "0"),
    ("paddingLeft", "0"),
];

/// `CONTAINER_TYPES`.
pub const CONTAINER_TYPES: [&str; 8] = [
    "CANVAS",
    "FRAME",
    "GROUP",
    "BOOLEAN_OPERATION",
    "SECTION",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
];

/// `defaultStrokeAlign(type)`.
fn default_stroke_align(kind: &str) -> &'static str {
    match kind {
        "LINE" | "VECTOR" => "CENTER",
        "TEXT" => "OUTSIDE",
        _ => "INSIDE",
    }
}

/// The type-dependent defaults of `kind`: type, name, fills and stroke alignment.
fn typed_defaults(kind: &str) -> Result<NodePatch, String> {
    let mut chars = kind.chars();
    let name: String = chars
        .next()
        .into_iter()
        .chain(chars.as_str().to_lowercase().chars())
        .collect();
    let fills = if kind == "TEXT" {
        r#"[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]"#
    } else {
        "[]"
    };
    decode_node_patch(&format!(
        r#"{{"type":"{kind}","name":"{name}","fills":{fills},"strokeAlign":"{}"}}"#,
        default_stroke_align(kind)
    ))
}

/// `createDefaultNode(generateId, type, overrides)` with the id already generated
/// (node-defaults.ts:106). Fails as JavaScript does when `overrides` sets `effects` to `undefined`.
pub fn create_default_node(
    id: JsString,
    kind: &str,
    overrides: &NodePatch,
) -> Result<SceneNode, String> {
    default_node_with(id, kind, overrides.clone())
}

/// [`create_default_node`] with overrides nobody needs after.
pub(super) fn default_node_with(
    id: JsString,
    kind: &str,
    overrides: NodePatch,
) -> Result<SceneNode, String> {
    let mut node = template()?.clone();
    assign(&mut node, &typed_defaults(kind)?);
    set(&mut node, NodeField::Id(Slot::Value(id)));
    assign_owned(&mut node, overrides);
    match &mut node.effects {
        Field::Value(effects) => normalize_effects(effects),
        Field::Absent | Field::Undefined => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'entries')".into(),
            );
        }
    }
    Ok(node)
}

#[cfg(test)]
mod tests {
    use super::template;

    #[test]
    fn default_text_letter_spacing_keeps_ts_key_order() {
        let node = template().expect("template decodes");
        let order = &node.text_length_orders.letter_spacing.0;
        assert_eq!(order.as_slice(), ["value", "unit"]);
    }
}
