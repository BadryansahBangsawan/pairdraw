//! The SVG extractors of `packages/core/src/icons/svg.ts`: the shapes and text an SVG draws, from
//! markup (`extractSVGContent`) or from JSX-like element input (`extractPathsFromElements`), on
//! the element walkers of this crate. Values are JSON with the marker spelling of the napi
//! wrappers (`{"$num":"NaN"}`, `{"$undefined":true}`).

use std::sync::LazyLock;

use crate::{
    Anchor, DEFAULT_PRESENTATION, Decoration, Element, Layer, LayerKind, NodeId, Presentation,
    TextPiece, Tree, collect_text_pieces, combined_transform, element_layer, fmt, num,
    presentation_for, presentation_visible, trim,
};
use core_svg_paint::{normalize_svg_paint, opacity_value, parse_float};
use js_value::{JsValue, ops};
use serde_json::{Value, json};

/// The two marker spellings these extractors write.
mod js {
    use serde_json::{Value, json};

    pub fn undefined() -> Value {
        json!({ "$undefined": true })
    }

    pub fn number(n: f64) -> Value {
        if n.is_nan() {
            json!({ "$num": "NaN" })
        } else if n.is_infinite() {
            json!({ "$num": if n > 0.0 { "Infinity" } else { "-Infinity" } })
        } else if n == 0.0 && n.is_sign_negative() {
            json!({ "$num": "-0" })
        } else if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
            Value::from(n as i64)
        } else {
            Value::from(n)
        }
    }
}

const SHAPE_NAMES: [&str; 7] = [
    "path", "circle", "ellipse", "rect", "line", "polygon", "polyline",
];
const NON_RENDERED_CONTAINERS: [&str; 4] = ["defs", "clipPath", "mask", "symbol"];

/// The `Traversal` of `scope.ts`.
struct Traversal<'a> {
    tree: &'a Tree,
    root: NodeId,
    elements_by_id: Vec<(String, NodeId)>,
    next_key: f64,
    texts: Vec<Value>,
    clip_stack: Vec<NodeId>,
    overflow: bool,
}

impl Traversal<'_> {
    fn by_id(&self, id: &str) -> Option<NodeId> {
        self.elements_by_id
            .iter()
            .rev()
            .find(|(key, _)| key == id)
            .map(|&(_, node)| node)
    }
}

/// The `Scope` of `scope.ts`: what an element inherits.
#[derive(Clone)]
struct Scope {
    presentation: Presentation,
    transform: Option<String>,
    clip_paths: Vec<Value>,
    elements: Vec<Value>,
    use_stack: Vec<NodeId>,
    referenced: bool,
}

fn number(n: f64) -> Value {
    js::number(n)
}

fn layer_json(layer: &Layer) -> Value {
    json!({
        "key": number(layer.key),
        "kind": match layer.kind { LayerKind::Group => "group", LayerKind::Shape => "shape" },
        "name": layer.name,
        "opacity": number(layer.opacity),
        "visible": layer.visible,
        "clip": layer.clip,
    })
}

fn clip_paths_json(clip_paths: &[Value]) -> Value {
    if clip_paths.is_empty() {
        js::undefined()
    } else {
        Value::Array(clip_paths.to_vec())
    }
}

/// A JS string: plain when well formed, the `$utf16` marker when a lone surrogate is inside.
fn string_json(units: &[u16]) -> Value {
    match String::from_utf16(units) {
        Ok(text) => Value::String(text),
        Err(_) => json!({ "$utf16": units }),
    }
}

fn piece_json(piece: &TextPiece) -> Value {
    let runs: Vec<Value> = piece
        .runs
        .iter()
        .map(|run| {
            json!({
                "text": string_json(&run.text),
                "fill": run.fill,
                "fillOpacity": number(run.fill_opacity),
                "fontFamily": run.font_family,
                "fontSize": number(run.font_size),
                "fontWeight": number(run.font_weight),
                "italic": run.italic,
                "letterSpacing": number(run.letter_spacing),
                "textDecoration": match run.text_decoration {
                    Decoration::None => "NONE",
                    Decoration::Underline => "UNDERLINE",
                    Decoration::Strikethrough => "STRIKETHROUGH",
                },
            })
        })
        .collect();
    json!({
        "x": number(piece.x),
        "y": number(piece.y),
        "anchor": match piece.anchor { Anchor::Start => "start", Anchor::Middle => "middle", Anchor::End => "end" },
        "runs": runs,
    })
}

/// `circleToD`, `ellipseToD`, `rectToD`, `pointsToD` and `shapeToD`.
fn shape_to_d(tag: &str, el: &Element) -> Option<String> {
    let n = |attr: &str| num(el, attr, 0.0);
    match tag {
        "circle" => {
            let (cx, cy, r) = (n("cx"), n("cy"), n("r"));
            (r > 0.0).then(|| {
                let (a, b, c) = (fmt(cx - r), fmt(cy), fmt(cx + r));
                let r = fmt(r);
                format!("M{a},{b}A{r},{r},0,1,0,{c},{b}A{r},{r},0,1,0,{a},{b}Z")
            })
        }
        "ellipse" => {
            let (cx, cy, rx, ry) = (n("cx"), n("cy"), n("rx"), n("ry"));
            (rx > 0.0 && ry > 0.0).then(|| {
                let (a, b, c) = (fmt(cx - rx), fmt(cy), fmt(cx + rx));
                let (rx, ry) = (fmt(rx), fmt(ry));
                format!("M{a},{b}A{rx},{ry},0,1,0,{c},{b}A{rx},{ry},0,1,0,{a},{b}Z")
            })
        }
        "rect" => rect_to_d(el),
        "line" => Some(format!(
            "M{},{}L{},{}",
            fmt(n("x1")),
            fmt(n("y1")),
            fmt(n("x2")),
            fmt(n("y2"))
        )),
        "polygon" => points_to_d(el, true),
        "polyline" => points_to_d(el, false),
        _ => None,
    }
}

fn rect_to_d(el: &Element) -> Option<String> {
    let (x, y) = (num(el, "x", 0.0), num(el, "y", 0.0));
    let (width, height) = (num(el, "width", 0.0), num(el, "height", 0.0));
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let rx = num(el, "rx", 0.0).min(width / 2.0);
    let ry = num(el, "ry", rx).min(height / 2.0);
    if rx > 0.0 || ry > 0.0 {
        let ax = if rx != 0.0 { rx } else { ry };
        let ay = if ry != 0.0 { ry } else { rx };
        let (a, b) = (fmt(ax), fmt(ay));
        return Some(format!(
            "M{},{}H{}A{a},{b},0,0,1,{},{}V{}A{a},{b},0,0,1,{},{}H{}A{a},{b},0,0,1,{},{}V{}A{a},{b},0,0,1,{},{}Z",
            fmt(x + ax),
            fmt(y),
            fmt(x + width - ax),
            fmt(x + width),
            fmt(y + ay),
            fmt(y + height - ay),
            fmt(x + width - ax),
            fmt(y + height),
            fmt(x + ax),
            fmt(x),
            fmt(y + height - ay),
            fmt(y + ay),
            fmt(x + ax),
            fmt(y),
        ));
    }
    Some(format!(
        "M{},{}H{}V{}H{}Z",
        fmt(x),
        fmt(y),
        fmt(x + width),
        fmt(y + height),
        fmt(x)
    ))
}

fn points_to_d(el: &Element, close: bool) -> Option<String> {
    let points = el.get_attribute("points").filter(|p| !p.is_empty())?;
    // `.trim().split(/[\s,]+/).map(Number)`
    let mut values = Vec::new();
    let mut field = String::new();
    let mut in_separator = false;
    for c in trim(points).chars() {
        if c == ',' || ops::is_js_space(c) {
            if !in_separator {
                values.push(ops::string_to_number(&js_value::units(&field)));
                field.clear();
            }
            in_separator = true;
        } else {
            field.push(c);
            in_separator = false;
        }
    }
    values.push(ops::string_to_number(&js_value::units(&field)));
    if values.len() < 4 || values.len() % 2 != 0 {
        return None;
    }
    let mut path = format!("M{},{}", fmt(values[0]), fmt(values[1]));
    for pair in values[2..].chunks(2) {
        path.push_str(&format!("L{},{}", fmt(pair[0]), fmt(pair[1])));
    }
    if close {
        path.push('Z');
    }
    Some(path)
}

/// `appendShapePath`.
fn append_shape_path(
    tag: &str,
    el: &Element,
    scope: &Scope,
    layer: &Layer,
    result: &mut Vec<Value>,
) {
    let path_data = if tag == "path" {
        el.get_attribute("d").map(str::to_owned)
    } else {
        shape_to_d(tag, el)
    };
    let Some(path_data) = path_data.filter(|d| !d.is_empty()) else {
        return;
    };
    let p = &scope.presentation;
    let stroke_width = parse_float(&p.stroke_width);
    let mut elements = scope.elements.clone();
    elements.push(layer_json(layer));
    result.push(json!({
        "d": path_data,
        "fill": normalize_svg_paint(Some(&p.fill), Some(&p.color)),
        "stroke": normalize_svg_paint(Some(&p.stroke), Some(&p.color)),
        "strokeWidth": number(if stroke_width.is_finite() { stroke_width } else { 1.0 }),
        "strokeCap": p.stroke_cap,
        "strokeJoin": p.stroke_join,
        "fillRule": if p.fill_rule == "evenodd" { "EVENODD" } else { "NONZERO" },
        "fillOpacity": number(opacity_value(Some(&p.fill_opacity))),
        "strokeOpacity": number(opacity_value(Some(&p.stroke_opacity))),
        "transform": scope.transform,
        "clipPaths": clip_paths_json(&scope.clip_paths),
        "elements": elements,
    }));
}

/// `collectUsePaths`.
fn collect_use_paths(el: &Element, scope: &Scope, t: &mut Traversal, result: &mut Vec<Value>) {
    let (x, y) = (num(el, "x", 0.0), num(el, "y", 0.0));
    let transform = if x != 0.0 || y != 0.0 {
        let joined = format!(
            "{} translate({} {})",
            scope.transform.as_deref().unwrap_or(""),
            fmt(x),
            fmt(y)
        );
        Some(trim(&joined).to_owned())
    } else {
        scope.transform.clone()
    };
    let href = el
        .get_attribute("href")
        .or_else(|| el.get_attribute("xlink:href"));
    let target = href
        .and_then(|h| h.strip_prefix('#'))
        .and_then(|id| t.by_id(id));
    if let Some(target) = target
        && !scope.use_stack.contains(&target)
    {
        let mut use_stack = scope.use_stack.clone();
        use_stack.push(target);
        let inner = Scope {
            transform,
            use_stack,
            referenced: true,
            ..scope.clone()
        };
        collect_paths(target, &inner, t, result);
    }
}

/// JavaScript's `\s`, as a regex class body.
const JS_SPACE: &str = r"\t\n\x0B\x0C\r    -     　﻿";

static CLIP_URL: LazyLock<Option<regex::Regex>> = LazyLock::new(|| {
    regex::Regex::new(&format!(
        r#"^url\([{JS_SPACE}]*['"]?#([^'"){JS_SPACE}]+)['"]?[{JS_SPACE}]*\)$"#
    ))
    .ok()
});

/// `collectClipPath`.
fn collect_clip_path(
    value: Option<&str>,
    parent_transform: Option<&str>,
    t: &mut Traversal,
) -> Option<Value> {
    let value = trim(value?);
    let id = CLIP_URL
        .as_ref()?
        .captures(value)?
        .get(1)?
        .as_str()
        .to_owned();
    let target = t.by_id(&id)?;
    let target_el = t.tree.element(target)?;
    if !target_el.is("clipPath") {
        return None;
    }
    if t.clip_stack.contains(&target) {
        t.overflow = true;
        return None;
    }
    let units = if target_el.get_attribute("clipPathUnits") == Some("objectBoundingBox") {
        "objectBoundingBox"
    } else {
        "userSpaceOnUse"
    };
    let visible = presentation_visible(&presentation_for(target_el, &DEFAULT_PRESENTATION));
    let scope = Scope {
        presentation: Presentation {
            fill: "#000000".into(),
            ..DEFAULT_PRESENTATION.clone()
        },
        transform: if units == "objectBoundingBox" {
            None
        } else {
            parent_transform.map(str::to_owned)
        },
        clip_paths: Vec::new(),
        elements: Vec::new(),
        use_stack: vec![target],
        referenced: true,
    };
    t.clip_stack.push(target);
    let mut paths = Vec::new();
    collect_paths(target, &scope, t, &mut paths);
    t.clip_stack.pop();
    let paths: Vec<Value> = paths
        .iter()
        .map(|path| {
            json!({
                "d": path["d"],
                "fillRule": path["fillRule"],
                "transform": path["transform"],
                "visible": shown(path),
            })
        })
        .collect();
    Some(json!({ "id": id, "paths": paths, "units": units, "visible": visible }))
}

/// `isSVGPathShown` for a path this module built.
fn shown(path: &Value) -> bool {
    path["elements"]
        .as_array()
        .is_none_or(|layers| layers.iter().all(|l| l["visible"] == Value::Bool(true)))
}

/// `collectPaths`.
fn collect_paths(node: NodeId, inherited: &Scope, t: &mut Traversal, result: &mut Vec<Value>) {
    let tree = t.tree;
    let Some(el) = tree.element(node) else {
        return;
    };
    let tag = el.tag.as_deref();
    if tag.is_some_and(|tag| NON_RENDERED_CONTAINERS.contains(&tag)) && !inherited.referenced {
        return;
    }
    let transform = combined_transform(inherited.transform.as_deref(), el);
    let own_clip = collect_clip_path(el.get_attribute("clip-path"), transform.as_deref(), t);
    let mut clip_paths = inherited.clip_paths.clone();
    let clip = own_clip.map(|region| {
        clip_paths.push(region);
        clip_paths.len() - 1
    });
    let scope = Scope {
        presentation: presentation_for(el, &inherited.presentation),
        transform,
        clip_paths,
        ..inherited.clone()
    };
    let p = &scope.presentation;
    if tag == Some("text") {
        let pieces = collect_text_pieces(tree, node, p);
        if !pieces.is_empty() {
            let path_index = result.len();
            let layer = element_layer(
                &mut t.next_key,
                el,
                LayerKind::Shape,
                p,
                scope.referenced,
                clip,
            );
            let mut elements = scope.elements.clone();
            elements.push(layer_json(&layer));
            t.texts.push(json!({
                "pieces": pieces.iter().map(piece_json).collect::<Vec<_>>(),
                "transform": scope.transform,
                "clipPaths": clip_paths_json(&scope.clip_paths),
                "pathIndex": path_index,
                "elements": elements,
            }));
        }
        return;
    }
    if let Some(shape) = tag.filter(|tag| SHAPE_NAMES.contains(tag)) {
        let layer = element_layer(
            &mut t.next_key,
            el,
            LayerKind::Shape,
            p,
            scope.referenced,
            clip,
        );
        append_shape_path(shape, el, &scope, &layer, result);
        return;
    }
    // A group is a layer; another container only becomes one to keep its clip or opacity.
    let layer = element_layer(
        &mut t.next_key,
        el,
        LayerKind::Group,
        p,
        scope.referenced,
        clip,
    );
    let is_layer = tag == Some("g") || clip.is_some() || (layer.opacity != 1.0 && node != t.root);
    let mut child_scope = scope;
    if is_layer {
        child_scope.elements.push(layer_json(&layer));
    }
    if tag == Some("use") {
        collect_use_paths(el, &child_scope, t, result);
        return;
    }
    for &child in tree.children(node) {
        if tree.element(child).is_some() {
            collect_paths(child, &child_scope, t, result);
        }
    }
}

/// `collectDocument(root)`: the paths and texts.
fn collect_document(tree: &Tree, root: NodeId) -> (Vec<Value>, Vec<Value>, bool) {
    let mut elements_by_id = Vec::new();
    for node in tree.descendant_elements(root) {
        if let Some(id) = tree
            .element(node)
            .and_then(|e| e.get_attribute("id"))
            .filter(|id| !id.is_empty())
        {
            elements_by_id.push((id.to_owned(), node));
        }
    }
    let mut t = Traversal {
        tree,
        root,
        elements_by_id,
        next_key: 0.0,
        texts: Vec::new(),
        clip_stack: Vec::new(),
        overflow: false,
    };
    let scope = Scope {
        presentation: DEFAULT_PRESENTATION.clone(),
        transform: None,
        clip_paths: Vec::new(),
        elements: Vec::new(),
        use_stack: Vec::new(),
        referenced: false,
    };
    let mut paths = Vec::new();
    collect_paths(root, &scope, &mut t, &mut paths);
    (paths, t.texts, t.overflow)
}

/// `extractSVGContent(svgBody)`.
pub fn svg_content(svg_body: &str) -> (Vec<Value>, Vec<Value>) {
    try_svg_content(svg_body).unwrap_or_else(|_| (Vec::new(), Vec::new()))
}

/// `extractSVGContent` that reports the stack overflow V8 reports for a clip path cycle.
pub fn try_svg_content(svg_body: &str) -> Result<(Vec<Value>, Vec<Value>), String> {
    match crate::parse_svg_fragment(svg_body) {
        Some((tree, root)) => {
            let (paths, texts, overflow) = collect_document(&tree, root);
            if overflow {
                return Err("RangeError: Maximum call stack size exceeded".into());
            }
            Ok((paths, texts))
        }
        None => Ok((Vec::new(), Vec::new())),
    }
}

/// `extractPaths(svgBody)`.
pub fn shown_paths(svg_body: &str) -> Vec<Value> {
    try_shown_paths(svg_body).unwrap_or_default()
}

/// `extractPaths` that reports the stack overflow V8 reports for a clip path cycle.
pub fn try_shown_paths(svg_body: &str) -> Result<Vec<Value>, String> {
    let (paths, _) = try_svg_content(svg_body)?;
    Ok(paths.into_iter().filter(shown).collect())
}

const JSX_ATTRIBUTE_NAMES: [(&str, &str); 6] = [
    ("className", "class"),
    ("fillRule", "fill-rule"),
    ("strokeLinecap", "stroke-linecap"),
    ("strokeLinejoin", "stroke-linejoin"),
    ("strokeWidth", "stroke-width"),
    ("xlinkHref", "xlink:href"),
];

/// Keys `JSX_ATTRIBUTE_NAMES[key]` finds on `Object.prototype`: they name a function or object,
/// so the attribute set under that name is one no reader asks for.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__proto__",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "toLocaleString",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// `/^[A-Za-z][\w:.-]*$/.test(name)`.
fn valid_type(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
}

/// `for (const x of value)`: an array's items or a string's characters (all strings).
fn iterate(value: &JsValue, name: &str) -> Result<Vec<JsValue>, String> {
    match value {
        JsValue::Array(items) => Ok(items.clone()),
        JsValue::String(units) => Ok(String::from_utf16_lossy(units)
            .chars()
            .map(|c| JsValue::string(&c.to_string()))
            .collect()),
        _ => Err(format!("TypeError: {name} is not iterable")),
    }
}

/// `appendSVGElement(svgDocument, parent, input)`.
fn append_svg_element(tree: &mut Tree, parent: NodeId, input: &JsValue) -> Result<(), String> {
    let kind = ops::get(input, "type")?;
    let name = String::from_utf16_lossy(&ops::to_js_string(&kind)?);
    if !valid_type(&name) {
        return Ok(());
    }
    let element = match &kind {
        JsValue::String(_) => tree.create_element_ns(&name)?,
        // `validateAndExtract` calls `qualifiedName.indexOf`, which an array has.
        JsValue::Array(_) => tree.create_opaque_element(&name)?,
        _ => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'indexOf')".into(),
            );
        }
    };
    let props = ops::get(input, "props")?;
    match &props {
        JsValue::Undefined | JsValue::Null => {
            return Err("TypeError: Cannot convert undefined or null to object".into());
        }
        JsValue::Object(object) => {
            for (key, value) in object.iter() {
                let value = match value {
                    JsValue::String(_) | JsValue::Number(_) => ops::to_js_string(value)?,
                    _ => continue,
                };
                let key = String::from_utf16_lossy(key);
                if PROTOTYPE_KEYS.contains(&key.as_str()) {
                    continue;
                }
                let attribute = JSX_ATTRIBUTE_NAMES
                    .iter()
                    .find(|(jsx, _)| *jsx == key)
                    .map_or(key.as_str(), |(_, attr)| attr);
                tree.set_attribute(element, attribute, &value);
            }
        }
        // A string's or array's index keys name no attribute anything reads.
        _ => {}
    }
    let has_d = tree.element(element).is_some_and(|e| e.has_attribute("d"));
    if matches!(&kind, JsValue::String(_))
        && name == "path"
        && !has_d
        && let JsValue::String(body) = ops::get(&props, "body")?
    {
        tree.set_attribute(element, "d", &body);
    }
    for child in iterate(&ops::get(input, "children")?, "input.children")? {
        if !matches!(child, JsValue::String(_)) {
            append_svg_element(tree, element, &child)?;
        }
    }
    tree.append_child(parent, element);
    Ok(())
}

/// `extractPathsFromElements(elements, rootProps)`.
pub fn paths_from_elements(elements: &JsValue, root_props: JsValue) -> Result<Vec<Value>, String> {
    let mut tree = Tree::new();
    let root = tree.create_element_ns("svg")?;
    let mut input = js_value::JsObject::new();
    input.insert("type", JsValue::string("svg"));
    input.insert("props", root_props);
    input.insert("children", elements.clone());
    append_svg_element(&mut tree, root, &JsValue::Object(input))?;
    let (paths, _, overflow) = collect_document(&tree, root);
    if overflow {
        return Err("RangeError: Maximum call stack size exceeded".into());
    }
    Ok(paths.into_iter().filter(shown).collect())
}
