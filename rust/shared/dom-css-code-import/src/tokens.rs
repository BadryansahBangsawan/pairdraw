//! The code paste's token steps (`packages/core/src/io/formats/code/read.ts:135`,
//! `tokens.ts:42`): the layers a paste drew, and binding their colors and numbers to variables
//! the target document already holds.

use std::collections::HashSet;

use scene_graph::scene::Graph;
use scene_graph::types::{
    Color, Field, FillType, JsString, Record, SceneNode, TextLength, TextLengthUnit,
};

/// `TokenBindingReport` (`tokens.ts:36`).
#[derive(Default)]
pub struct TokenBindingReport {
    pub tokens_bound: usize,
    pub tokens_ambiguous: usize,
}

/// `codeLayerCount(graph)` (`read.ts:135`): every layer the paste drew, without the document
/// node or its pages.
pub fn code_layer_count(graph: &Graph) -> f64 {
    let pages: HashSet<JsString> = graph.get_pages(false).into_iter().collect();
    let root = graph.root_id();
    let count = graph
        .nodes()
        .filter(|node| {
            node.id.value() != Some(root) && node.id.value().is_none_or(|id| !pages.contains(id))
        })
        .count();
    count as f64
}

/// `codeLayerNodes(graph, rootIds)` (`tokens.ts:56`): the roots and their children, depth first.
pub fn code_layer_nodes(graph: &Graph, root_ids: &[JsString]) -> Vec<JsString> {
    fn visit(graph: &Graph, id: &JsString, out: &mut Vec<JsString>) {
        let Some(node) = graph.node(id) else { return };
        out.push(id.clone());
        if let Some(children) = node.child_ids.value() {
            for child in children {
                visit(graph, child, out);
            }
        }
    }
    let mut out = Vec::new();
    for id in root_ids {
        visit(graph, id, &mut out);
    }
    out
}

/// The Tailwind namespace a variable belongs to (`namespaceOf`, `tokens.ts:84`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Namespace {
    Color,
    Radius,
    Spacing,
    Text,
    Leading,
    Tracking,
}

impl Namespace {
    fn as_str(self) -> &'static str {
        match self {
            Namespace::Color => "color",
            Namespace::Radius => "radius",
            Namespace::Spacing => "spacing",
            Namespace::Text => "text",
            Namespace::Leading => "leading",
            Namespace::Tracking => "tracking",
        }
    }
}

/// The numeric node properties a pasted layer binds (`PROPERTY_NAMESPACES`, `tokens.ts:9`).
const NUMERIC_FIELDS: [(&str, Namespace); 14] = [
    ("cornerRadius", Namespace::Radius),
    ("topLeftRadius", Namespace::Radius),
    ("topRightRadius", Namespace::Radius),
    ("bottomLeftRadius", Namespace::Radius),
    ("bottomRightRadius", Namespace::Radius),
    ("fontSize", Namespace::Text),
    ("lineHeight", Namespace::Leading),
    ("letterSpacing", Namespace::Tracking),
    ("itemSpacing", Namespace::Spacing),
    ("counterAxisSpacing", Namespace::Spacing),
    ("gridColumnGap", Namespace::Spacing),
    ("gridRowGap", Namespace::Spacing),
    ("paddingLeft", Namespace::Spacing),
    ("paddingRight", Namespace::Spacing),
];

/// The rest of `PROPERTY_NAMESPACES`: the four paddings after the first two.
const MORE_NUMERIC_FIELDS: [(&str, Namespace); 2] = [
    ("paddingTop", Namespace::Spacing),
    ("paddingBottom", Namespace::Spacing),
];

fn scopes(variable: &scene_graph::scene::variables::Variable) -> Vec<Vec<u16>> {
    for (key, value) in &variable.rest {
        if *key == JsString(text_units("scopes"))
            && let js_value::JsValue::Array(items) = value
        {
            return items
                .iter()
                .filter_map(|item| match item {
                    js_value::JsValue::String(units) => Some(units.clone()),
                    _ => None,
                })
                .collect();
        }
    }
    Vec::new()
}

fn text_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `namespaceOf(variable)` (`tokens.ts:84`).
fn namespace_of(variable: &scene_graph::scene::variables::Variable) -> Option<Namespace> {
    use scene_graph::scene::variables::VarType;
    if variable.type_ == VarType::Color {
        return Some(Namespace::Color);
    }
    if variable.type_ != VarType::Float {
        return None;
    }
    for scope in scopes(variable) {
        if scope == text_units("CORNER_RADIUS") {
            return Some(Namespace::Radius);
        }
        if scope == text_units("GAP") || scope == text_units("WIDTH_HEIGHT") {
            return Some(Namespace::Spacing);
        }
        if scope == text_units("FONT_SIZE") {
            return Some(Namespace::Text);
        }
        if scope == text_units("LINE_HEIGHT") {
            return Some(Namespace::Leading);
        }
        if scope == text_units("LETTER_SPACING") {
            return Some(Namespace::Tracking);
        }
    }
    None
}

fn value_key(
    namespace: Namespace,
    value: &scene_graph::scene::variables::VarValue,
) -> Option<String> {
    use scene_graph::scene::variables::VarValue;
    match value {
        VarValue::Num(n) => Some(format!(
            "{}:{}",
            namespace.as_str(),
            svgpath::to_fixed(*n, 3)
        )),
        VarValue::Color(color) => Some(format!(
            "{}:{},{},{},{}",
            namespace.as_str(),
            svgpath::to_fixed(color.r, 4),
            svgpath::to_fixed(color.g, 4),
            svgpath::to_fixed(color.b, 4),
            svgpath::to_fixed(color.a, 4)
        )),
        _ => None,
    }
}

/// The value index (`variableIndex`, `tokens.ts:65`): key to the variables holding it.
fn variable_index(graph: &Graph) -> Vec<(String, JsString)> {
    let mut index: Vec<(String, JsString)> = Vec::new();
    for variable in graph.vars().variables().values() {
        if variable.is_deleted() {
            continue;
        }
        let Some(namespace) = namespace_of(variable) else {
            continue;
        };
        let mode = graph
            .vars()
            .collections()
            .get(&variable.collection_id)
            .map(|collection| collection.default_mode_id.clone())
            .unwrap_or_default();
        let Some(value) = graph.variable_value_in_mode(&variable.id, &mode) else {
            continue;
        };
        let Some(key) = value_key(namespace, &value) else {
            continue;
        };
        index.push((key, variable.id.clone()));
    }
    index
}

fn number_of(node: &SceneNode, field: &str) -> Option<f64> {
    let value: Option<f64> = match field {
        "cornerRadius" => node.corner_radius.value().copied(),
        "topLeftRadius" => node.top_left_radius.value().copied(),
        "topRightRadius" => node.top_right_radius.value().copied(),
        "bottomLeftRadius" => node.bottom_left_radius.value().copied(),
        "bottomRightRadius" => node.bottom_right_radius.value().copied(),
        "fontSize" => node.font_size.value().copied(),
        "itemSpacing" => node.item_spacing.value().copied(),
        "counterAxisSpacing" => node.counter_axis_spacing.value().copied(),
        "gridColumnGap" => node.grid_column_gap.value().copied(),
        "gridRowGap" => node.grid_row_gap.value().copied(),
        "paddingLeft" => node.padding_left.value().copied(),
        "paddingRight" => node.padding_right.value().copied(),
        "paddingTop" => node.padding_top.value().copied(),
        "paddingBottom" => node.padding_bottom.value().copied(),
        _ => None,
    };
    value.filter(|value| *value != 0.0)
}

fn length_number(length: &TextLength) -> Option<f64> {
    match length.unit {
        TextLengthUnit::Pixels => Some(length.value),
        TextLengthUnit::Percent => None,
    }
}

fn bind_field(
    node: &SceneNode,
    field: &str,
    key: Option<String>,
    index: &[(String, JsString)],
    report: &mut TokenBindingReport,
) -> Option<JsString> {
    let key = key?;
    let bound = node.bound_variables.value();
    if bound.is_some_and(|record| record.get(field).is_some()) {
        return None;
    }
    let candidates: Vec<&JsString> = index
        .iter()
        .filter(|(candidate, _)| *candidate == key)
        .map(|(_, id)| id)
        .collect();
    match candidates.len() {
        0 => None,
        1 => {
            report.tokens_bound += 1;
            candidates.first().map(|id| (*id).clone())
        }
        _ => {
            report.tokens_ambiguous += 1;
            None
        }
    }
}

/// `bindCodeTokens(nodes, target, report)` (`tokens.ts:42`): binds each layer's colours and
/// numbers to the one variable that holds that exact value, changing nothing where none or
/// several do.
pub fn bind_code_tokens(graph: &mut Graph, nodes: &[JsString], report: &mut TokenBindingReport) {
    let index = variable_index(graph);
    if index.is_empty() {
        return;
    }
    let mut updates: Vec<(JsString, Record<JsString>)> = Vec::new();
    for id in nodes {
        let Some(node) = graph.node(id) else { continue };
        let mut bound = node.bound_variables.value().cloned().unwrap_or_default();
        let mut changed = false;
        let mut solid: Vec<(&str, usize, &Color)> = Vec::new();
        if let Some(fills) = node.fills.value() {
            for (at, paint) in fills.iter().enumerate() {
                if paint.type_ == FillType::Solid {
                    solid.push(("fills", at, &paint.color));
                }
            }
        }
        if let Some(strokes) = node.strokes.value() {
            for (at, paint) in strokes.iter().enumerate() {
                if paint.type_ == FillType::Solid {
                    solid.push(("strokes", at, &paint.color));
                }
            }
        }
        for (list, paint_index, color) in solid {
            let key = format!(
                "color:{},{},{},{}",
                svgpath::to_fixed(color.r, 4),
                svgpath::to_fixed(color.g, 4),
                svgpath::to_fixed(color.b, 4),
                svgpath::to_fixed(color.a, 4)
            );
            let field = format!("{list}/{paint_index}/color");
            if let Some(variable) = bind_field(node, &field, Some(key), &index, report) {
                bound.insert(JsString(text_units(&field)), variable);
                changed = true;
            }
        }
        let numeric = NUMERIC_FIELDS
            .iter()
            .chain(MORE_NUMERIC_FIELDS.iter())
            .filter_map(|(field, namespace)| {
                let number = number_of(node, field).or_else(|| match *field {
                    "lineHeight" => node
                        .line_height
                        .value()
                        .and_then(|value| value.as_ref())
                        .and_then(length_number),
                    "letterSpacing" => node.letter_spacing.value().and_then(length_number),
                    _ => None,
                })?;
                Some((*field, *namespace, number))
            });
        for (field, namespace, number) in numeric {
            let key = format!("{}:{}", namespace.as_str(), svgpath::to_fixed(number, 3));
            if let Some(variable) = bind_field(node, field, Some(key), &index, report) {
                bound.insert(JsString(text_units(field)), variable);
                changed = true;
            }
        }
        if changed {
            updates.push((id.clone(), bound));
        }
    }
    for (id, bound) in updates {
        if let Some(node) = graph.node_mut(&id) {
            node.bound_variables = Field::Value(bound);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::scene::Graph;
    use scene_graph::scene::variables::{VarType, VarValue};
    use scene_graph::types::{JsString, decode_node_patch};

    use super::*;

    fn graph() -> Graph {
        let counter = Rc::new(RefCell::new(0u32));
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            let mut next = counter.borrow_mut();
            *next += 1;
            format!("9:{next}")
        }));
        Graph::new(ids).expect("graph")
    }

    #[test]
    fn a_radius_binds_to_the_one_variable_holding_it() {
        let mut g = graph();
        let page = g.get_pages(false)[0].clone();
        let collection = g.create_collection(JsString::from("Theme")).unwrap();
        let variable = g
            .create_variable(
                JsString::from("Radius"),
                VarType::Float,
                collection,
                Some(VarValue::Num(8.0)),
            )
            .unwrap();
        if let Some(variable) = g.variable_mut(&variable) {
            variable.rest.push((
                JsString::from("scopes"),
                js_value::JsValue::Array(vec![js_value::JsValue::string("CORNER_RADIUS")]),
            ));
        }
        let props = decode_node_patch(r#"{"cornerRadius":8}"#).unwrap();
        let node = g.create_node("RECTANGLE", &page, &props).unwrap();
        let mut report = TokenBindingReport::default();
        bind_code_tokens(&mut g, std::slice::from_ref(&node), &mut report);
        assert_eq!(report.tokens_bound, 1);
        let bound = g.node(&node).and_then(|n| n.bound_variables.value());
        assert_eq!(
            bound.and_then(|record| record.get("cornerRadius")),
            Some(&variable)
        );
    }

    #[test]
    fn two_variables_holding_a_value_bind_nothing() {
        let mut g = graph();
        let page = g.get_pages(false)[0].clone();
        let collection = g.create_collection(JsString::from("Colors")).unwrap();
        for name in ["Red", "Red again"] {
            g.create_variable(
                JsString::from(name),
                VarType::Color,
                collection.clone(),
                Some(VarValue::Color(scene_graph::types::Color {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                })),
            )
            .unwrap();
        }
        let props = decode_node_patch(
            r#"{"fills":[{"type":"SOLID","color":{"r":1,"g":0,"b":0,"a":1},"opacity":1,"visible":true}]}"#,
        )
        .unwrap();
        let node = g.create_node("RECTANGLE", &page, &props).unwrap();
        let mut report = TokenBindingReport::default();
        bind_code_tokens(&mut g, std::slice::from_ref(&node), &mut report);
        assert_eq!(report.tokens_bound, 0);
        assert_eq!(report.tokens_ambiguous, 1);
    }
}
