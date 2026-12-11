//! `DesignTokens` (`packages/dom-css/src/tokens/references.ts`): a bound field becomes
//! `var(--name)` where the stylesheet resolves it to what the canvas draws, and a mode attribute
//! puts an element in the modes the canvas draws it in.

use std::cell::RefCell;

use core_design_tokens_css::names::mode_attribute;
use core_design_tokens_css::{
    collection_variables, variable_css_names, variable_namespace, variable_unit,
};
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{Fallback, VarValue, Variable};
use scene_graph::types::{Color, Fill, FillType, JsString, SceneNode, Stroke, TextLengthUnit};

/// The mode CSS applies for each collection, by collection id.
pub type CssModes = IndexMap<JsString, JsString>;

/// Bound fields drawn as a length; any other numeric binding is unitless or not exported.
const LENGTH_FIELDS: [&str; 27] = [
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "itemSpacing",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
];

/// Color channels are stored as floats; a bound paint copies them, so this only absorbs rounding.
const CHANNEL_TOLERANCE: f64 = 1.0 / 512.0;

fn text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn member<'a>(members: &'a [(JsString, JsValue)], key: &str) -> Option<&'a JsValue> {
    members
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

/// `variable.expressions?.[modeId]`: the author's CSS for the value in that mode.
fn expression_of(variable: &Variable, mode_id: &JsString) -> bool {
    let Some(JsValue::Object(expressions)) = member(&variable.rest, "expressions") else {
        return false;
    };
    expressions.get(&mode_id.0).is_some()
}

/// A paint the export reads a color binding from.
struct Paint<'a> {
    color: &'a Color,
    opacity: f64,
    kind: FillType,
    visible: bool,
}

/// `{...paint.color, a: paint.opacity}`, compared channel by channel.
fn same_color(paint: &Paint<'_>, value: &Color) -> bool {
    let channels = [
        (paint.color.r, value.r),
        (paint.color.g, value.g),
        (paint.color.b, value.b),
        (paint.opacity, value.a),
    ];
    channels
        .iter()
        .all(|(drawn, token)| (drawn - token).abs() <= CHANNEL_TOLERANCE)
}

/// Where an alias chain ends in the modes the canvas draws: a value, or a CSS expression.
struct TokenChain {
    ids: Vec<JsString>,
    value: Option<VarValue>,
    end: Variable,
    expression: bool,
}

pub struct DesignTokens<'a> {
    graph: &'a Graph,
    /// Every variable's custom property name, without `--`.
    pub names: IndexMap<String, String>,
    /// Tokens the output references, with every variable their aliases reach.
    pub used: RefCell<Vec<JsString>>,
    theme: Vec<String>,
}

impl<'a> DesignTokens<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        let variables = collection_variables(graph);
        let names = variable_css_names(&variables);
        let theme = variables
            .iter()
            .filter(|variable| variable_namespace(variable).is_some())
            .filter_map(|variable| {
                names
                    .get(&text(&variable.id))
                    .map(|name| format!("--{name}"))
            })
            .collect();
        Self {
            graph,
            names,
            used: RefCell::new(Vec::new()),
            theme,
        }
    }

    /// The modes CSS applies outside the exported nodes: every collection's default.
    pub fn default_modes(&self) -> CssModes {
        let mut modes = CssModes::new();
        for collection in self.graph.vars().collections().values() {
            modes.insert(collection.id.clone(), collection.default_mode_id.clone());
        }
        modes
    }

    /// Attributes that put an element in the modes the canvas draws it in, and the modes CSS then
    /// applies to it. An exported root takes the editor's active modes; below it, a node changes
    /// modes only where it sets one. Only a mode without its own condition can be set this way.
    pub fn enter(
        &self,
        node: &SceneNode,
        inherited: &CssModes,
        root: bool,
    ) -> (IndexMap<String, String>, CssModes) {
        let mut attrs = IndexMap::new();
        let mut modes = inherited.clone();
        let Some(node_id) = node.id.value() else {
            return (attrs, modes);
        };
        for collection in self.graph.vars().collections().values() {
            if !root
                && !node
                    .variable_modes
                    .value()
                    .is_some_and(|explicit| explicit.get(&text(&collection.id)).is_some())
            {
                continue;
            }
            let mode_id =
                self.graph
                    .get_node_variable_mode_id(node_id, &collection.id, Fallback::Active);
            let Some(mode) = collection
                .modes
                .iter()
                .find(|candidate| candidate.mode_id == mode_id)
            else {
                continue;
            };
            if inherited.get(&collection.id) == Some(&mode_id) {
                continue;
            }
            let has_condition = mode
                .condition
                .value()
                .is_some_and(|condition| !condition.0.is_empty());
            if mode_id == collection.default_mode_id || has_condition {
                continue;
            }
            let (name, value) = mode_attribute(collection, mode);
            attrs.insert(name, value);
            modes.insert(collection.id.clone(), mode_id);
        }
        (attrs, modes)
    }

    /// `var(--name)` for a bound field, or `None` where the literal value must stay.
    pub fn reference(&self, node: &SceneNode, field: &str, modes: &CssModes) -> Option<String> {
        let variable_id = node.bound_variables.value()?.get(field)?.clone();
        let variable = self.graph.vars().variables().get(&variable_id)?;
        let name = self.names.get(&text(&variable.id))?;
        let chain = self.chain(node, variable, modes)?;
        if !self.draws_resolved(node, field, &chain) {
            return None;
        }
        self.used.borrow_mut().extend(chain.ids.iter().cloned());
        Some(format!("var(--{name})"))
    }

    /// Follow aliases in the modes the canvas draws the node in, stopping at a value or at a CSS
    /// expression, which is what the stylesheet writes for that mode.
    fn chain(&self, node: &SceneNode, start: &Variable, modes: &CssModes) -> Option<TokenChain> {
        let node_id = node.id.value()?;
        let mut ids: Vec<JsString> = Vec::new();
        let mut variable = start;
        loop {
            if ids.contains(&variable.id) {
                return None;
            }
            ids.push(variable.id.clone());
            let mode_id = self.graph.get_node_variable_mode_id(
                node_id,
                &variable.collection_id,
                Fallback::Active,
            );
            let collection = self.graph.vars().collections().get(&variable.collection_id);
            let css_mode_id = modes
                .get(&variable.collection_id)
                .cloned()
                .or_else(|| collection.map(|collection| collection.default_mode_id.clone()))?;
            if mode_id != css_mode_id {
                return None;
            }
            let value = variable
                .values_by_mode
                .get(&text(&mode_id))
                .cloned()
                .or_else(|| {
                    collection.and_then(|collection| {
                        variable
                            .values_by_mode
                            .get(&text(&collection.default_mode_id))
                            .cloned()
                    })
                });
            if expression_of(variable, &mode_id) {
                return Some(TokenChain {
                    ids,
                    value,
                    end: variable.clone(),
                    expression: true,
                });
            }
            match value {
                Some(VarValue::Alias(alias)) => {
                    variable = self.graph.vars().variables().get(&alias)?;
                }
                value => {
                    return Some(TokenChain {
                        ids,
                        value,
                        end: variable.clone(),
                        expression: false,
                    });
                }
            }
        }
    }

    fn draws_resolved(&self, node: &SceneNode, field: &str, chain: &TokenChain) -> bool {
        if let Some(rest) = field.strip_suffix("/color") {
            let Some(paint) = bound_paint(node, rest) else {
                return false;
            };
            if !paint.visible || paint.kind != FillType::Solid {
                return false;
            }
            let Some(VarValue::Color(value)) = &chain.value else {
                return false;
            };
            return same_color(&paint, value);
        }
        let (Some(drawn), Some(VarValue::Num(value))) = (drawn_number(node, field), &chain.value)
        else {
            return false;
        };
        if f64::from(drawn as f32) != f64::from(*value as f32) {
            return false;
        }
        // An expression is the author's CSS for the value, whatever unit the token stores.
        if field == "opacity" {
            return chain.expression || variable_unit(&chain.end) == "none";
        }
        LENGTH_FIELDS.contains(&field)
            && (chain.expression || matches!(variable_unit(&chain.end).as_str(), "px" | "rem"))
    }

    /// The variables a stylesheet for this output declares: the referenced ones and every variable
    /// their aliases reach in any mode.
    pub fn stylesheet_variables(&self) -> Vec<JsString> {
        let mut ids: Vec<JsString> = Vec::new();
        let mut pending = self.used.borrow().clone();
        while let Some(id) = pending.pop() {
            if ids.contains(&id) {
                continue;
            }
            ids.push(id.clone());
            if let Some(variable) = self.graph.vars().variables().get(&id) {
                for value in variable.values_by_mode.0.iter().map(|(_, value)| value) {
                    if let VarValue::Alias(alias) = value {
                        pending.push(alias.clone());
                    }
                }
            }
        }
        ids
    }

    /// Custom properties the Tailwind stylesheet declares in `@theme`, which name utilities.
    pub fn theme_variables(&self) -> Vec<String> {
        self.theme.clone()
    }
}

/// The paint a `fills/0/color` or `strokes/1/color` binding names.
fn bound_paint<'a>(node: &'a SceneNode, rest: &str) -> Option<Paint<'a>> {
    let (list, index) = rest.split_once('/')?;
    let index: usize = index.parse().ok()?;
    let paint = |fill: &'a Fill| Paint {
        color: &fill.color,
        opacity: fill.opacity,
        kind: fill.type_,
        visible: fill.visible,
    };
    let stroke = |stroke: &'a Stroke| Paint {
        color: &stroke.color,
        opacity: stroke.opacity,
        kind: stroke.type_,
        visible: stroke.visible,
    };
    match list {
        "fills" => node
            .fills
            .value()
            .and_then(|fills| fills.get(index))
            .map(paint),
        "strokes" => node
            .strokes
            .value()
            .and_then(|strokes| strokes.get(index))
            .map(stroke),
        _ => None,
    }
}

/// A field's value as the number a token gives it. A text's letter spacing and line height are
/// lengths: in pixels they match by their value, while a percent of the font size, or automatic
/// line height, has no length token to match and stays literal.
fn drawn_number(node: &SceneNode, field: &str) -> Option<f64> {
    if field == "letterSpacing" {
        return node
            .letter_spacing
            .value()
            .filter(|length| length.unit == TextLengthUnit::Pixels)
            .map(|length| length.value);
    }
    if field == "lineHeight" {
        return node
            .line_height
            .value()
            .and_then(|length| length.as_ref())
            .filter(|length| length.unit == TextLengthUnit::Pixels)
            .map(|length| length.value);
    }
    number_field(node, field)
}

fn plain(field: &scene_graph::types::Field<f64>) -> Option<f64> {
    field.value().copied()
}

fn optional(field: &scene_graph::types::Field<Option<f64>>) -> Option<f64> {
    field.value().copied().flatten()
}

fn number_field(node: &SceneNode, field: &str) -> Option<f64> {
    Some(match field {
        "width" => plain(&node.width)?,
        "height" => plain(&node.height)?,
        "minWidth" => optional(&node.min_width)?,
        "maxWidth" => optional(&node.max_width)?,
        "minHeight" => optional(&node.min_height)?,
        "maxHeight" => optional(&node.max_height)?,
        "cornerRadius" => plain(&node.corner_radius)?,
        "topLeftRadius" => plain(&node.top_left_radius)?,
        "topRightRadius" => plain(&node.top_right_radius)?,
        "bottomLeftRadius" => plain(&node.bottom_left_radius)?,
        "bottomRightRadius" => plain(&node.bottom_right_radius)?,
        "strokeWeight" => plain(&node.stroke_weight)?,
        "borderTopWeight" => plain(&node.border_top_weight)?,
        "borderBottomWeight" => plain(&node.border_bottom_weight)?,
        "borderLeftWeight" => plain(&node.border_left_weight)?,
        "borderRightWeight" => plain(&node.border_right_weight)?,
        "fontSize" => plain(&node.font_size)?,
        "paddingLeft" => plain(&node.padding_left)?,
        "paddingRight" => plain(&node.padding_right)?,
        "paddingTop" => plain(&node.padding_top)?,
        "paddingBottom" => plain(&node.padding_bottom)?,
        "itemSpacing" => plain(&node.item_spacing)?,
        "counterAxisSpacing" => plain(&node.counter_axis_spacing)?,
        "gridRowGap" => plain(&node.grid_row_gap)?,
        "gridColumnGap" => plain(&node.grid_column_gap)?,
        "opacity" => plain(&node.opacity)?,
        _ => return None,
    })
}
