//! A node's fields and the values a new node starts with (`node-defaults.ts`).

use crate::js::{Js, Obj};

/// A layer: every `SceneNode` field, in creation order, as JavaScript values.
pub type Node = Obj;

/// Field read; a missing field reads as `undefined`.
pub fn field<'a>(node: &'a Node, key: &str) -> &'a Js {
    node.get(key).unwrap_or(&Js::Undefined)
}

pub fn type_is(node: &Node, kind: &str) -> bool {
    field(node, "type").as_str() == Some(kind)
}

/// The node's `parentId` when it is set (truthy).
pub fn parent_of(node: &Node) -> Option<&Js> {
    let parent = field(node, "parentId");
    parent.truthy().then_some(parent)
}

/// The fields auto layout sets, with the values a node holds without it (`FRAME_LAYOUT_DEFAULTS`).
pub const FRAME_LAYOUT_DEFAULTS: [(&str, Lit); 13] = [
    ("layoutMode", Lit::S("NONE")),
    ("layoutDirection", Lit::S("AUTO")),
    ("layoutWrap", Lit::S("NO_WRAP")),
    ("primaryAxisAlign", Lit::S("MIN")),
    ("counterAxisAlign", Lit::S("MIN")),
    ("primaryAxisSizing", Lit::S("FIXED")),
    ("counterAxisSizing", Lit::S("FIXED")),
    ("itemSpacing", Lit::N(0.0)),
    ("counterAxisSpacing", Lit::N(0.0)),
    ("paddingTop", Lit::N(0.0)),
    ("paddingRight", Lit::N(0.0)),
    ("paddingBottom", Lit::N(0.0)),
    ("paddingLeft", Lit::N(0.0)),
];

/// A scalar default.
#[derive(Clone, Copy, Debug)]
pub enum Lit {
    S(&'static str),
    N(f64),
    B(bool),
    Null,
    /// An empty list.
    List,
    /// An empty record.
    Record,
}

impl Lit {
    pub fn value(self) -> Js {
        match self {
            Lit::S(text) => Js::str(text),
            Lit::N(n) => Js::Num(n),
            Lit::B(flag) => Js::Bool(flag),
            Lit::Null => Js::Null,
            Lit::List => Js::Arr(Vec::new()),
            Lit::Record => Js::Obj(Obj::new()),
        }
    }
}

use Lit::{B, List, N, Null, Record, S};

/// Defaults from `derivedLayout` to `lineHeight`, in `createDefaultNode` order.
const LEADING: &[(&str, Lit)] = &[
    ("derivedLayout", Null),
    ("fills", List),
    ("strokes", List),
    ("effects", List),
    ("layoutGrids", List),
    ("guides", List),
    ("fillStyleId", Null),
    ("strokeStyleId", Null),
    ("textStyleId", Null),
    ("effectStyleId", Null),
    ("gridStyleId", Null),
    ("sharedStyleType", Null),
    ("opacity", N(1.0)),
    ("cornerRadius", N(0.0)),
    ("topLeftRadius", N(0.0)),
    ("topRightRadius", N(0.0)),
    ("bottomRightRadius", N(0.0)),
    ("bottomLeftRadius", N(0.0)),
    ("independentCorners", B(false)),
    ("cornerSmoothing", N(0.0)),
    ("visible", B(true)),
    ("locked", B(false)),
    ("clipsContent", B(false)),
    ("overflowDirection", S("NONE")),
    ("scrollBehavior", S("SCROLLS")),
    ("text", S("")),
    ("fontSize", N(14.0)),
    ("fontFamily", S("Inter")),
    ("fontWeight", N(400.0)),
    ("italic", B(false)),
    ("fontStyle", Null),
    ("textAlignHorizontal", S("LEFT")),
    ("textDirection", S("AUTO")),
    ("textLanguage", Null),
    ("leadingTrim", S("NONE")),
    ("lineHeight", Null),
];

/// Defaults after the auto layout fields, in `createDefaultNode` order (`strokeAlign`,
/// `instanceOverrides` and `booleanOperation` are set below).
const TRAILING: &[(&str, Lit)] = &[
    ("blendMode", S("PASS_THROUGH")),
    ("layoutPositioning", S("AUTO")),
    ("layoutGrow", N(0.0)),
    ("layoutAlignSelf", S("AUTO")),
    ("vectorNetwork", Null),
    ("handleMirroring", S("NONE")),
    ("fillGeometry", List),
    ("strokeGeometry", List),
    ("arcData", Null),
    ("textAlignVertical", S("TOP")),
    ("textAutoResize", S("NONE")),
    ("textCase", S("ORIGINAL")),
    ("textDecoration", S("NONE")),
    ("textDecorationStyle", S("SOLID")),
    ("textDecorationThickness", Null),
    ("textDecorationFills", List),
    ("textDecorationSkipInk", B(true)),
    ("textUnderlineOffset", Null),
    ("maxLines", Null),
    ("textParagraphs", List),
    ("listSpacing", N(0.0)),
    ("paragraphSpacing", N(0.0)),
    ("paragraphIndent", N(0.0)),
    ("hangingList", B(false)),
    ("styleRuns", List),
    ("fontVariations", List),
    ("opticalSizeFromFontSize", B(true)),
    ("fontFeatures", List),
    ("horizontalConstraint", S("MIN")),
    ("verticalConstraint", S("MIN")),
    ("strokeCap", S("NONE")),
    ("strokeJoin", S("MITER")),
    ("dashPattern", List),
    ("borderTopWeight", N(0.0)),
    ("borderRightWeight", N(0.0)),
    ("borderBottomWeight", N(0.0)),
    ("borderLeftWeight", N(0.0)),
    ("independentStrokeWeights", B(false)),
    ("strokeWeight", N(1.0)),
    ("strokeAlign", Null),
    ("strokeMiterLimit", N(4.0)),
    ("minWidth", Null),
    ("maxWidth", Null),
    ("minHeight", Null),
    ("maxHeight", Null),
    ("targetAspectRatio", Null),
    ("connectorStart", Null),
    ("connectorEnd", Null),
    ("connectorLineType", S("ELBOWED")),
    ("connectorStartCap", S("ROUND")),
    ("connectorEndCap", S("ARROW_LINES")),
    ("connectorControlPoints", List),
    ("connectorCurveHandles", Null),
    ("connectorLabelPosition", Null),
    ("isMask", B(false)),
    ("maskType", S("ALPHA")),
    ("maskIsOutline", B(false)),
    ("gridTemplateColumns", List),
    ("gridChildHorizontalAlign", S("AUTO")),
    ("gridChildVerticalAlign", S("AUTO")),
    ("gridTemplateRows", List),
    ("gridColumnGap", N(0.0)),
    ("gridRowGap", N(0.0)),
    ("gridPosition", Null),
    ("counterAxisAlignContent", S("AUTO")),
    ("itemReverseZIndex", B(false)),
    ("strokesIncludedInLayout", B(false)),
    ("expanded", B(true)),
    ("textTruncation", S("DISABLED")),
    ("autoRename", B(true)),
    ("pointCount", N(5.0)),
    ("starInnerRadius", N(0.38)),
    ("shapeWithTextType", S("SQUARE")),
    ("shapeUserHeight", N(0.0)),
    ("shapeTruncates", B(false)),
    ("componentId", Null),
    ("instanceOverrides", Null),
    ("componentPropertyDefinitions", List),
    ("componentPropertyReferences", List),
    ("componentPropertyAssignments", Record),
    ("componentPropertyValues", Record),
    ("componentKey", Null),
    ("sourceLibraryKey", Null),
    ("publishId", Null),
    ("overrideKey", Null),
    ("sharedSymbolVersion", Null),
    ("publishedVersion", Null),
    ("librarySource", Null),
    ("isPublishable", B(false)),
    ("isSymbolPublishable", B(false)),
    ("isExposedInstance", B(false)),
    ("symbolDescription", S("")),
    ("symbolLinks", List),
    ("annotations", List),
    ("measurements", List),
    ("variantPropSpecs", List),
    ("boundVariables", Record),
    ("variableBindingScales", Record),
    ("variableAssignmentScales", Record),
    ("componentScale", N(1.0)),
    ("variableModes", Record),
    ("exportSettings", List),
    ("status", Null),
    ("pluginData", List),
    ("pluginRelaunchData", List),
    ("prototypeReactions", List),
    ("internalOnly", B(false)),
    ("flipX", B(false)),
    ("flipY", B(false)),
    ("textPicture", Null),
    ("derivedTextGlyphs", Null),
    ("derivedTextHeight", Null),
    ("textPathData", Null),
    ("textPathBox", Null),
    ("booleanOperation", Null),
];

/// `createDefaultSourceMetadata()`.
pub fn default_source_metadata() -> Js {
    let empty = |pairs: &[(&str, Lit)]| -> Obj {
        pairs
            .iter()
            .map(|(key, lit)| ((*key).to_owned(), lit.value()))
            .collect()
    };
    let fig = empty(&[
        ("rawSize", Null),
        ("rawTransform", Null),
        ("rawNodeFields", Record),
        ("layout", Null),
        ("symbolOverrides", List),
        ("componentPropAssignments", List),
        ("derivedSymbolData", List),
        ("derivedSymbolDataLayoutVersion", Null),
        ("uniformScaleFactor", Null),
    ]);
    let mut source = empty(&[
        ("format", Null),
        ("id", Null),
        ("orderKey", Null),
        ("editedFields", List),
    ]);
    source.insert("fig".into(), Js::Obj(fig));
    source.insert("drawio".into(), Js::Null);
    Js::Obj(source)
}

/// `defaultStrokeAlign(type)`.
fn default_stroke_align(kind: &str) -> &'static str {
    match kind {
        "LINE" | "VECTOR" => "CENTER",
        "TEXT" => "OUTSIDE",
        _ => "INSIDE",
    }
}

/// `type.charAt(0) + type.slice(1).toLowerCase()` for the ASCII type names.
fn default_name(kind: &str) -> String {
    let mut chars = kind.chars();
    chars.next().map_or_else(String::new, |first| {
        let mut name = first.to_string();
        name.push_str(&chars.as_str().to_lowercase());
        name
    })
}

/// `createDefaultNode(() => id, kind, overrides)` before `normalizeEffects`, which the graph
/// applies.
pub fn default_node(id: Js, kind: &str, overrides: &Obj) -> Node {
    let mut node = Node::new();
    node.insert("id".into(), id);
    node.insert("type".into(), Js::str(kind));
    node.insert("name".into(), Js::Str(default_name(kind)));
    node.insert("parentId".into(), Js::Null);
    node.insert("childIds".into(), Js::Arr(Vec::new()));
    for (key, n) in [
        ("x", 0.0),
        ("y", 0.0),
        ("width", 100.0),
        ("height", 100.0),
        ("rotation", 0.0),
    ] {
        node.insert(key.into(), Js::Num(n));
    }
    node.insert("source".into(), default_source_metadata());
    for (key, lit) in LEADING {
        node.insert((*key).into(), lit.value());
    }
    let mut spacing = Obj::new();
    spacing.insert("value".into(), Js::Num(0.0));
    spacing.insert("unit".into(), Js::str("PERCENT"));
    node.insert("letterSpacing".into(), Js::Obj(spacing));
    for (key, lit) in FRAME_LAYOUT_DEFAULTS {
        node.insert(key.into(), lit.value());
    }
    for (key, lit) in TRAILING {
        node.insert((*key).into(), lit.value());
    }
    if kind == "TEXT" {
        let mut black = Obj::new();
        for (key, n) in [("r", 0.0), ("g", 0.0), ("b", 0.0), ("a", 1.0)] {
            black.insert(key.into(), Js::Num(n));
        }
        let mut paint = Obj::new();
        paint.insert("type".into(), Js::str("SOLID"));
        paint.insert("color".into(), Js::Obj(black));
        paint.insert("opacity".into(), Js::Num(1.0));
        paint.insert("visible".into(), Js::Bool(true));
        node.insert("fills".into(), Js::Arr(vec![Js::Obj(paint)]));
    }
    node.insert("strokeAlign".into(), Js::str(default_stroke_align(kind)));
    let mut overrides_state = Obj::new();
    overrides_state.insert("self".into(), Js::Map(Vec::new()));
    overrides_state.insert("descendants".into(), Js::Map(Vec::new()));
    node.insert("instanceOverrides".into(), Js::Obj(overrides_state));
    node.insert("booleanOperation".into(), Js::Undefined);
    for (key, value) in overrides {
        node.insert(key.clone(), value.clone());
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_layout_defaults_sit_after_letter_spacing() {
        let node = default_node(Js::str("1:1"), "LINE", &Obj::new());
        let keys: Vec<&str> = node.keys().map(String::as_str).collect();
        let at = keys
            .iter()
            .position(|key| *key == "letterSpacing")
            .unwrap_or(0);
        assert_eq!(keys[at + 1], "layoutMode");
        assert_eq!(keys[at + 14], "blendMode");
        assert_eq!(node.get("strokeAlign"), Some(&Js::str("CENTER")));
        assert_eq!(node.get("name"), Some(&Js::str("Line")));
    }
}
