//! `export/bindings.ts` and `variables/props.ts`: the variables a layer binds, written through the
//! props that set those fields, and the modes it pins.

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::variables::VariableExport;
use crate::values::{eq, get, n, ne, prop, s};

/// A prop a variable binds through, and the fields it sets.
struct BoundProp {
    prop: &'static str,
    fields: &'static [&'static str],
}

const PADDING_FIELDS: [&str; 4] = ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"];

/// The corner props, which make the corners independent wherever one of them is written.
const CORNER_PROPS: [&str; 4] = ["roundedTL", "roundedTR", "roundedBR", "roundedBL"];

/// What decides which props bind a variable on a layer.
struct BindingContext {
    text: bool,
    grid: bool,
    wrap: bool,
}

fn context(node: &JsValue) -> BindingContext {
    let is = |key: &str, want: &str| eq(&field(node, key), &s(want));
    BindingContext {
        text: is("type", "TEXT"),
        grid: is("layoutMode", "GRID"),
        wrap: is("layoutWrap", "WRAP"),
    }
}

fn field(node: &JsValue, key: &str) -> JsValue {
    get(node, key).unwrap_or(JsValue::Undefined)
}

const fn bound(prop: &'static str, fields: &'static [&'static str]) -> BoundProp {
    BoundProp { prop, fields }
}

/// `scalarProps(context)`: the number props a FLOAT variable binds, in the order rendering reads them.
fn scalar_props(context: &BindingContext) -> Vec<BoundProp> {
    let mut props = vec![
        bound("w", &["width"]),
        bound("h", &["height"]),
        bound("p", &PADDING_FIELDS),
        bound("px", &["paddingLeft", "paddingRight"]),
        bound("py", &["paddingTop", "paddingBottom"]),
        bound("pt", &["paddingTop"]),
        bound("pr", &["paddingRight"]),
        bound("pb", &["paddingBottom"]),
        bound("pl", &["paddingLeft"]),
        bound("rounded", &["cornerRadius"]),
        bound("roundedTL", &["topLeftRadius"]),
        bound("roundedTR", &["topRightRadius"]),
        bound("roundedBL", &["bottomLeftRadius"]),
        bound("roundedBR", &["bottomRightRadius"]),
        bound("strokeWidth", &["strokeWeight"]),
        bound("opacity", &["opacity"]),
    ];
    if context.grid {
        props.push(bound("columnGap", &["gridColumnGap"]));
        props.push(bound("rowGap", &["gridRowGap"]));
        props.push(bound("gap", &["gridColumnGap", "gridRowGap"]));
    } else {
        props.push(bound("gap", &["itemSpacing"]));
        if context.wrap {
            props.push(bound("rowGap", &["counterAxisSpacing"]));
        }
    }
    if context.text {
        props.push(bound("fontSize", &["fontSize"]));
        props.push(bound("size", &["fontSize"]));
        props.push(bound("lineHeight", &["lineHeight"]));
        props.push(bound("letterSpacing", &["letterSpacing"]));
    }
    props
}

/// `paintProps(context)`: the first fill's colour, or the first stroke's.
fn paint_props(context: &BindingContext) -> Vec<BoundProp> {
    let mut props = vec![
        bound("bg", &["fills/0/color"]),
        bound("fill", &["fills/0/color"]),
        bound("background", &["fills/0/color"]),
        bound("backgroundColor", &["fills/0/color"]),
    ];
    if context.text {
        props.push(bound("color", &["fills/0/color"]));
    }
    props.push(bound("stroke", &["strokes/0/color"]));
    props.push(bound("border", &["strokes/0/color"]));
    props.push(bound("borderColor", &["strokes/0/color"]));
    props
}

fn prop_name(entry: &JsValue) -> Option<&JsValue> {
    match entry {
        JsValue::Array(items) => items.first(),
        _ => None,
    }
}

fn named_as(entry: &JsValue, name: &str) -> bool {
    prop_name(entry).is_some_and(|key| eq(key, &s(name)))
}

fn value_of(entry: &JsValue) -> JsValue {
    match entry {
        JsValue::Array(items) => items.get(1).cloned().unwrap_or(JsValue::Undefined),
        _ => JsValue::Undefined,
    }
}

/// `isEqual(a, b)` of es-toolkit for the plain values props hold: SameValueZero for primitives,
/// elements in order for arrays, and equal key sets with equal values for objects.
#[must_use]
pub fn is_equal(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Array(x), JsValue::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| is_equal(p, q))
        }
        (JsValue::Object(x), JsValue::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| is_equal(value, other)))
        }
        _ => ops::same_value_zero(a, b),
    }
}

/// The prop `field` is written through on `node`: `(prop, add)`.
fn field_prop(node: &JsValue, field_name: &str, props: &[JsValue]) -> Option<(&'static str, bool)> {
    let context = context(node);
    let sets = |item: &BoundProp| item.fields.len() == 1 && item.fields[0] == field_name;
    let scalar: Vec<BoundProp> = scalar_props(&context).into_iter().filter(sets).collect();
    let printed_as = |prop: &str, numeric: bool| {
        props.iter().any(|entry| {
            named_as(entry, prop) && (!numeric || matches!(value_of(entry), JsValue::Number(_)))
        })
    };
    let printed = scalar
        .iter()
        .find(|item| printed_as(item.prop, true))
        .map(|item| item.prop)
        .or_else(|| {
            paint_props(&context)
                .into_iter()
                .filter(sets)
                .find(|item| printed_as(item.prop, false))
                .map(|item| item.prop)
        });
    if let Some(printed) = printed {
        return Some((printed, false));
    }
    // Sizes are not added when the export left them out, as a fixed size would replace Hug or Fill.
    scalar
        .last()
        .filter(|_| field_name != "width" && field_name != "height")
        .map(|last| (last.prop, true))
}

/// `setProp(props, name, value, add)`.
fn set_prop(props: &mut Vec<JsValue>, name: &str, value: JsValue, add: bool) -> bool {
    let index = props.iter().position(|entry| named_as(entry, name));
    match index {
        Some(at) => props[at] = prop(name, value),
        None if add => props.push(prop(name, value)),
        None => {}
    }
    index.is_some() || add
}

/// The `Map` `collectBindingProps` walks: `(field, variable id)` in insertion order.
type Remaining = Vec<(JsString, JsString)>;

fn remaining_get<'r>(remaining: &'r Remaining, key: &str) -> Option<&'r JsString> {
    remaining.iter().find(|(k, _)| k == key).map(|(_, id)| id)
}

fn remaining_delete(remaining: &mut Remaining, key: &str) {
    remaining.retain(|(k, _)| k != key);
}

/// `writePadding(node, props, remaining, variables, named)`.
fn write_padding(
    graph: &Graph,
    node: &JsValue,
    props: &mut Vec<JsValue>,
    remaining: &mut Remaining,
    variables: &VariableExport,
) {
    let named = |id: &JsString| !matches!(variables.variable(graph, id), JsValue::String(_));
    let sides: Vec<JsValue> = PADDING_FIELDS
        .iter()
        .map(|name| match remaining_get(remaining, name) {
            Some(id) if named(id) => variables.variable(graph, id),
            _ => field(node, name),
        })
        .collect();
    if sides.iter().all(|side| matches!(side, JsValue::Number(_))) {
        return;
    }
    let padding_props: Vec<&str> = scalar_props(&context(node))
        .iter()
        .filter(|item| item.fields.iter().all(|f| PADDING_FIELDS.contains(f)))
        .map(|item| item.prop)
        .collect();
    props.retain(|entry| !padding_props.iter().any(|name| named_as(entry, name)));
    let [top, right, bottom, left] = [&sides[0], &sides[1], &sides[2], &sides[3]];
    if [right, bottom, left].iter().all(|side| is_equal(side, top)) {
        props.push(prop("p", top.clone()));
    } else if is_equal(top, bottom) && is_equal(left, right) {
        props.push(prop("py", top.clone()));
        props.push(prop("px", left.clone()));
    } else {
        for (name, side) in ["pt", "pr", "pb", "pl"].iter().zip(&sides) {
            if ne(side, &n(0.0)) {
                props.push(prop(name, side.clone()));
            }
        }
    }
    for name in PADDING_FIELDS {
        if remaining_get(remaining, name).is_some_and(named) {
            remaining_delete(remaining, name);
        }
    }
}

/// `expandCorners(node, props, remaining, named)`.
fn expand_corners(
    graph: &Graph,
    node: &JsValue,
    props: &mut Vec<JsValue>,
    remaining: &Remaining,
    variables: &VariableExport,
) {
    let corners: Vec<&str> = scalar_props(&context(node))
        .iter()
        .filter(|item| CORNER_PROPS.contains(&item.prop))
        .flat_map(|item| item.fields.iter().copied())
        .collect();
    let bound = remaining.iter().any(|(field_name, id)| {
        field_name
            .to_rust()
            .is_some_and(|f| corners.contains(&f.as_str()))
            && !matches!(variables.variable(graph, id), JsValue::String(_))
    });
    let index = props.iter().position(|entry| named_as(entry, "rounded"));
    let (true, Some(index)) = (bound, index) else {
        return;
    };
    let radius = value_of(&props[index]);
    let expanded: Vec<JsValue> = CORNER_PROPS
        .iter()
        .map(|name| prop(name, radius.clone()))
        .collect();
    props.splice(index..=index, expanded);
}

/// `collectBindingProps(node, props, variables)`.
///
/// # Errors
/// The node value's `boundVariables` is not an object of strings.
pub fn collect_binding_props(
    graph: &Graph,
    node: &JsValue,
    props: &mut Vec<JsValue>,
    variables: &VariableExport,
) -> Result<(), String> {
    let mut remaining: Remaining = Vec::new();
    if let JsValue::Object(bound) = field(node, "boundVariables") {
        for (key, value) in bound.iter() {
            if let JsValue::String(units) = value {
                remaining.push((JsString(key.to_vec()), JsString(units.clone())));
            }
        }
    }
    let named = |id: &JsString| !matches!(variables.variable(graph, id), JsValue::String(_));
    let laid_out = ne(&field(node, "layoutMode"), &s("NONE"));
    if laid_out {
        write_padding(graph, node, props, &mut remaining, variables);
    }
    expand_corners(graph, node, props, &remaining, variables);
    let walk: Remaining = remaining.clone();
    for (field_name, id) in &walk {
        let name = field_name.to_string();
        if !named(id) || (!laid_out && PADDING_FIELDS.contains(&name.as_str())) {
            continue;
        }
        if let Some((target, add)) = field_prop(node, &name, props)
            && set_prop(props, target, variables.variable(graph, id), add)
        {
            remaining_delete(&mut remaining, &name);
        }
    }
    if remaining.is_empty() {
        return Ok(());
    }
    remaining.sort_by(|a, b| locale_order(&a.0.0, &b.0.0));
    let mut bind = js_value::JsObject::new();
    for (name, id) in &remaining {
        bind.insert(&name.0, variables.variable(graph, id));
    }
    props.push(prop("bind", JsValue::Object(bind)));
    Ok(())
}

/// `a.localeCompare(b)` with V8's default (ICU root) collator.
fn locale_order(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    match icu_collator::Collator::try_new(Default::default(), Default::default()) {
        Ok(collator) => collator.compare_utf16(a, b),
        Err(_) => a.cmp(b),
    }
}

/// `collectModeProps(node, props, variables)`.
pub fn collect_mode_props(
    graph: &Graph,
    node: &JsValue,
    props: &mut Vec<JsValue>,
    variables: &VariableExport,
) {
    let mut modes = Vec::new();
    if let JsValue::Object(pinned) = field(node, "variableModes") {
        for (collection, mode) in pinned.iter() {
            if let JsValue::String(mode) = mode {
                modes.push(variables.mode(
                    graph,
                    &JsString(collection.to_vec()),
                    &JsString(mode.clone()),
                ));
            }
        }
    }
    if modes.len() == 1 {
        props.push(prop("mode", modes.remove(0)));
    } else if !modes.is_empty() {
        props.push(prop("mode", JsValue::Array(modes)));
    }
}
