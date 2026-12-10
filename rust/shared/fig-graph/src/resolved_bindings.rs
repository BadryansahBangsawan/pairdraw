//! Port of `exportedNode` (`node-change/export/resolved-bindings.ts`),
//! `applyDocumentValueBindings` (`document/bindings/values.ts`), and
//! `applyDocumentLayoutBindings` (`document/bindings/layout.ts`).

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::set;
use scene_graph::scene::instances::has_instance_override;
use scene_graph::scene::variables::formula::tree::Literal as FormulaLiteral;
use scene_graph::scene::variables::text::{js_space, variable_text, variable_truthy};
use scene_graph::scene::variables::{Fallback, VarValue};

fn to_formula_literal(val: &VarValue) -> Option<FormulaLiteral> {
    match val {
        VarValue::Num(n) => Some(FormulaLiteral::Num(*n)),
        VarValue::Str(s) => Some(FormulaLiteral::Str(s.clone())),
        VarValue::Bool(b) => Some(FormulaLiteral::Bool(*b)),
        VarValue::Color(c) => Some(FormulaLiteral::Color(c.clone())),
        _ => None,
    }
}
use scene_graph::types::{
    CharacterStyleOverrideVariableBindingScales, CharacterStyleOverrideVariableBindingScalesEntry,
    Field, JsString, NodeField, NodePatch, NodeType, Record, SceneNode, Slot, TextBoundVariables,
    TextBoundVariablesEntry, TextLength, TextLengthUnit,
};

use crate::variable_bindings::{OPACITY_UNIT_PER_PERCENT, numeric_binding_unit};

const NUMERIC_FIELDS: &[&str] = &[
    "opacity",
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "rotation",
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
    "fontWeight",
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
    "paragraphSpacing",
    "paragraphIndent",
];

fn is_numeric_variable_binding_field(field: &str) -> bool {
    NUMERIC_FIELDS.contains(&field)
}

fn overridden_in_instance(graph: &Graph, node_id: &JsString, field: &str) -> bool {
    let mut current = graph.node(node_id);
    while let Some(node) = current {
        if matches!(node.type_.value(), Some(NodeType::Instance)) {
            let inst_id = node.id.value().cloned().unwrap_or_default();
            return node
                .instance_overrides
                .value()
                .is_some_and(|state| has_instance_override(state, &inst_id, node_id, field));
        }
        current = node
            .parent_id
            .value()
            .and_then(|p| p.as_ref())
            .filter(|p| !p.0.is_empty())
            .and_then(|p| graph.node(p));
    }
    false
}

fn variable_font_family(value: &VarValue) -> Option<JsString> {
    let VarValue::Str(s) = value else {
        return None;
    };
    let units = &s.0;
    let start = units.iter().position(|u| !js_space(*u))?;
    let end = units
        .iter()
        .rposition(|u| !js_space(*u))
        .map_or(start, |e| e + 1);
    if start >= end {
        None
    } else {
        Some(JsString(units[start..end].to_vec()))
    }
}

fn text_bound_var<'a>(bound: &'a TextBoundVariables, field: &str) -> Option<&'a JsString> {
    bound.0.iter().rev().find_map(|entry| {
        let slot = match (field, entry) {
            ("fontFamily", TextBoundVariablesEntry::Fontfamily(s))
            | ("fontSize", TextBoundVariablesEntry::Fontsize(s))
            | ("fontStyle", TextBoundVariablesEntry::Fontstyle(s))
            | ("fontWeight", TextBoundVariablesEntry::Fontweight(s))
            | ("letterSpacing", TextBoundVariablesEntry::Letterspacing(s))
            | ("lineHeight", TextBoundVariablesEntry::Lineheight(s)) => s,
            _ => return None,
        };
        match slot {
            Slot::Value(id) if !id.0.is_empty() => Some(id),
            _ => None,
        }
    })
}

fn run_binding_scale_of(
    scales: &CharacterStyleOverrideVariableBindingScales,
    field: &str,
) -> Option<f64> {
    scales.0.iter().rev().find_map(|entry| {
        let slot = match (field, entry) {
            ("fontSize", CharacterStyleOverrideVariableBindingScalesEntry::Fontsize(s))
            | ("fontWeight", CharacterStyleOverrideVariableBindingScalesEntry::Fontweight(s))
            | (
                "letterSpacing",
                CharacterStyleOverrideVariableBindingScalesEntry::Letterspacing(s),
            )
            | ("lineHeight", CharacterStyleOverrideVariableBindingScalesEntry::Lineheight(s)) => s,
            _ => return None,
        };
        match slot {
            Slot::Value(n) => Some(*n),
            Slot::Undefined => None,
        }
    })
}

fn resolve_for_node(
    graph: &Graph,
    node_id: &JsString,
    variable_id: &JsString,
    fallback: Fallback,
) -> Option<VarValue> {
    graph.resolve_variable_for_node(node_id, variable_id, fallback)
}

fn resolved_value_bindings(graph: &Graph, node: &SceneNode, fallback: Fallback) -> NodePatch {
    let node_id = node.id.value().cloned().unwrap_or_default();
    let mut updates = NodePatch::default();
    let Some(bound) = node.bound_variables.value() else {
        return updates;
    };
    let lookup = |field: &str| -> Option<VarValue> {
        let var_id = bound.get(field)?;
        if var_id.0.is_empty() || overridden_in_instance(graph, &node_id, field) {
            return None;
        }
        resolve_for_node(graph, &node_id, var_id, fallback)
    };
    if matches!(node.type_.value(), Some(NodeType::Text)) {
        if let Some(val) = lookup("text")
            && let Some(lit) = to_formula_literal(&val)
            && let Some(text) = variable_text(&lit)
            && node.text.value() != Some(&text)
        {
            updates.0.push(NodeField::Text(Slot::Value(text)));
        }
        if let Some(val) = lookup("fontFamily")
            && let Some(family) = variable_font_family(&val)
            && node.font_family.value() != Some(&family)
        {
            updates.0.push(NodeField::Fontfamily(Slot::Value(family)));
        }
    }
    if let Some(val) = lookup("visible")
        && let Some(lit) = to_formula_literal(&val)
        && let Some(vis) = variable_truthy(&lit)
        && node.visible.value() != Some(&vis)
    {
        updates.0.push(NodeField::Visible(Slot::Value(vis)));
    }
    updates
}

fn resolved_run_bindings(graph: &Graph, node: &SceneNode, fallback: Fallback) -> NodePatch {
    let node_id = node.id.value().cloned().unwrap_or_default();
    let Some(runs) = node.style_runs.value() else {
        return NodePatch::default();
    };
    let mut next_runs = Vec::with_capacity(runs.len());
    let mut any_changed = false;
    for run in runs {
        let Some(bound) = run.style.bound_variables.value() else {
            next_runs.push(run.clone());
            continue;
        };
        let mut style = run.style.clone();
        let mut run_changed = false;
        for field in ["fontSize", "fontWeight", "letterSpacing", "lineHeight"] {
            let Some(var_id) = text_bound_var(bound, field) else {
                continue;
            };
            let Some(VarValue::Num(value)) = resolve_for_node(graph, &node_id, var_id, fallback)
            else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let scale = if field == "fontWeight" {
                1.0
            } else {
                style
                    .variable_binding_scales
                    .value()
                    .and_then(|s| run_binding_scale_of(s, field))
                    .or_else(|| {
                        node.variable_binding_scales
                            .value()
                            .and_then(|r| r.get(field))
                            .and_then(|s| match s {
                                Slot::Value(n) => Some(*n),
                                Slot::Undefined => None,
                            })
                    })
                    .unwrap_or(1.0)
            };
            let effective = value * scale;
            if !effective.is_finite() {
                continue;
            }
            match field {
                "fontSize" => {
                    if style.font_size.value() != Some(&effective) {
                        style.font_size = Field::Value(effective);
                        run_changed = true;
                    }
                }
                "fontWeight" => {
                    if style.font_weight.value() != Some(&effective) {
                        style.font_weight = Field::Value(effective);
                        run_changed = true;
                    }
                }
                "letterSpacing" => {
                    let next = TextLength {
                        unit: TextLengthUnit::Pixels,
                        value: effective,
                    };
                    if style.letter_spacing.value() != Some(&next) {
                        style.letter_spacing = Field::Value(next);
                        run_changed = true;
                    }
                }
                "lineHeight" => {
                    let next = Some(TextLength {
                        unit: TextLengthUnit::Pixels,
                        value: effective,
                    });
                    if style.line_height.value() != Some(&next) {
                        style.line_height = Field::Value(next);
                        run_changed = true;
                    }
                }
                _ => {}
            }
        }
        if let Some(family_id) = text_bound_var(bound, "fontFamily")
            && let Some(val) = resolve_for_node(graph, &node_id, family_id, fallback)
            && let Some(family) = variable_font_family(&val)
            && style.font_family.value() != Some(&family)
        {
            style.font_family = Field::Value(family);
            run_changed = true;
        }
        if run_changed {
            any_changed = true;
            let mut updated_run = run.clone();
            updated_run.style = style;
            next_runs.push(updated_run);
        } else {
            next_runs.push(run.clone());
        }
    }
    if any_changed {
        NodePatch(vec![NodeField::Styleruns(Slot::Value(next_runs))])
    } else {
        NodePatch::default()
    }
}

/// `exportedNode({ graph }, node)` (`resolved-bindings.ts:29`).
pub fn exported_node(graph: &Graph, node: &SceneNode) -> SceneNode {
    let mut resolved = node.clone();
    let numeric = graph.resolved_numeric_bindings(node, Fallback::Default);
    let value = resolved_value_bindings(graph, node, Fallback::Default);
    let runs = resolved_run_bindings(graph, node, Fallback::Default);
    for patch in [numeric, value, runs] {
        for field in patch.0 {
            set(&mut resolved, field);
        }
    }
    resolved
}

/// `applyDocumentValueBindings(graph, materialized)` (`values.ts:10`).
pub fn apply_document_value_bindings(
    graph: &mut Graph,
    materialized_ids: &[JsString],
) -> Result<(), String> {
    for id in materialized_ids {
        let Some(node) = graph.node(id).cloned() else {
            continue;
        };
        if node
            .bound_variables
            .value()
            .and_then(|r| r.get("visible"))
            .is_some_and(|v| !v.0.is_empty())
        {
            let patch = resolved_value_bindings(graph, &node, Fallback::Active);
            for field in patch.0 {
                if let NodeField::Visible(Slot::Value(vis)) = field {
                    graph.update_node(id, NodePatch(vec![NodeField::Visible(Slot::Value(vis))]))?;
                }
            }
        }
        let Some(node) = graph.node(id).cloned() else {
            continue;
        };
        if !matches!(node.type_.value(), Some(NodeType::Text)) {
            continue;
        }
        let Some(var_id) = node
            .bound_variables
            .value()
            .and_then(|r| r.get("text"))
            .filter(|v| !v.0.is_empty())
            .cloned()
        else {
            continue;
        };
        let Some(val) = graph.resolve_variable_for_node(id, &var_id, Fallback::Active) else {
            continue;
        };
        let Some(lit) = to_formula_literal(&val) else {
            continue;
        };
        let Some(text) = variable_text(&lit) else {
            continue;
        };
        if node.text.value() == Some(&text) {
            continue;
        }
        graph.update_node(id, NodePatch(vec![NodeField::Text(Slot::Value(text))]))?;
    }
    Ok(())
}

fn resolved_numeric_update_field(field: &str, value: f64) -> Option<NodeField> {
    if field == "opacity" {
        let clamped = (value * OPACITY_UNIT_PER_PERCENT).clamp(0.0, 1.0);
        return Some(NodeField::Opacity(Slot::Value(clamped)));
    }
    let px = || TextLength {
        unit: TextLengthUnit::Pixels,
        value,
    };
    let v = Slot::Value(value);
    let o = Slot::Value(Some(value));
    Some(match field {
        "width" => NodeField::Width(v),
        "height" => NodeField::Height(v),
        "minWidth" => NodeField::Minwidth(o),
        "maxWidth" => NodeField::Maxwidth(o),
        "minHeight" => NodeField::Minheight(o),
        "maxHeight" => NodeField::Maxheight(o),
        "x" => NodeField::X(v),
        "y" => NodeField::Y(v),
        "rotation" => NodeField::Rotation(v),
        "cornerRadius" => NodeField::Cornerradius(v),
        "topLeftRadius" => NodeField::Topleftradius(v),
        "topRightRadius" => NodeField::Toprightradius(v),
        "bottomLeftRadius" => NodeField::Bottomleftradius(v),
        "bottomRightRadius" => NodeField::Bottomrightradius(v),
        "strokeWeight" => NodeField::Strokeweight(v),
        "borderTopWeight" => NodeField::Bordertopweight(v),
        "borderBottomWeight" => NodeField::Borderbottomweight(v),
        "borderLeftWeight" => NodeField::Borderleftweight(v),
        "borderRightWeight" => NodeField::Borderrightweight(v),
        "fontSize" => NodeField::Fontsize(v),
        "fontWeight" => NodeField::Fontweight(v),
        "letterSpacing" => NodeField::Letterspacing(Slot::Value(px())),
        "lineHeight" => NodeField::Lineheight(Slot::Value(Some(px()))),
        "paddingLeft" => NodeField::Paddingleft(v),
        "paddingRight" => NodeField::Paddingright(v),
        "paddingTop" => NodeField::Paddingtop(v),
        "paddingBottom" => NodeField::Paddingbottom(v),
        "itemSpacing" => NodeField::Itemspacing(v),
        "counterAxisSpacing" => NodeField::Counteraxisspacing(v),
        "gridRowGap" => NodeField::Gridrowgap(v),
        "gridColumnGap" => NodeField::Gridcolumngap(v),
        "paragraphSpacing" => NodeField::Paragraphspacing(v),
        "paragraphIndent" => NodeField::Paragraphindent(v),
        _ => return None,
    })
}

/// `applyDocumentLayoutBindings(graph, savedSizeNodes, materialized, layoutScales)` (`layout.ts:10`).
pub fn apply_document_layout_bindings(
    graph: &mut Graph,
    saved_size_nodes: &HashSet<JsString>,
    materialized_ids: &[JsString],
    layout_scales: &IndexMap<JsString, f64>,
) -> Result<(), String> {
    let mut sizes_overridden: HashMap<JsString, HashSet<String>> = HashMap::new();
    for owner_id in materialized_ids {
        let Some(owner) = graph.node(owner_id) else {
            continue;
        };
        if !matches!(owner.type_.value(), Some(NodeType::Instance)) {
            continue;
        }
        let Some(overrides) = owner.instance_overrides.value() else {
            continue;
        };
        for (field_key, _) in &overrides.self_ {
            let f = field_key.to_string();
            if f == "width" || f == "height" {
                sizes_overridden
                    .entry(owner_id.clone())
                    .or_default()
                    .insert(f);
            }
        }
        for (desc_id, fields) in &overrides.descendants {
            for (field_key, _) in fields {
                let f = field_key.to_string();
                if f == "width" || f == "height" {
                    let target = if desc_id.0.is_empty() {
                        owner_id.clone()
                    } else {
                        desc_id.clone()
                    };
                    sizes_overridden.entry(target).or_default().insert(f);
                }
            }
        }
    }

    for node_id in materialized_ids {
        let Some(node) = graph.node(node_id).cloned() else {
            continue;
        };
        let layout_scale = layout_scales.get(node_id).copied().unwrap_or(1.0);
        let bound_entries = node
            .bound_variables
            .value()
            .map(|r| r.0.clone())
            .unwrap_or_default();
        let mut scales_rec: Vec<(JsString, Slot<f64>)> = Vec::new();
        let mut scales_lookup: HashMap<String, f64> = HashMap::new();
        for (field_js, _) in &bound_entries {
            let field = field_js.to_string();
            if !is_numeric_variable_binding_field(&field) {
                continue;
            }
            let decl = node
                .variable_binding_scales
                .value()
                .and_then(|r| r.get(&field))
                .and_then(|s| match s {
                    Slot::Value(n) => Some(*n),
                    Slot::Undefined => None,
                });
            let scale = decl.unwrap_or_else(|| numeric_binding_unit(&field, layout_scale));
            scales_rec.push((field_js.clone(), Slot::Value(scale)));
            scales_lookup.insert(field, scale);
        }
        graph.update_node(
            node_id,
            NodePatch(vec![NodeField::Variablebindingscales(Slot::Value(Record(
                scales_rec,
            )))]),
        )?;

        for (field_js, var_id) in &bound_entries {
            let field = field_js.to_string();
            if (field == "width" || field == "height") && saved_size_nodes.contains(node_id) {
                continue;
            }
            if sizes_overridden
                .get(node_id)
                .is_some_and(|s| s.contains(&field))
            {
                continue;
            }
            let Some(variable) = graph.vars().variables().get(var_id).cloned() else {
                continue;
            };
            let mode_id =
                graph.get_node_variable_mode_id(node_id, &variable.collection_id, Fallback::Active);
            let Some(VarValue::Num(value)) = graph.resolve_variable(var_id, Some(&mode_id), None)
            else {
                continue;
            };
            let effective = if field == "opacity" {
                value
            } else {
                value * scales_lookup.get(&field).copied().unwrap_or(1.0)
            };
            if let Some(nf) = resolved_numeric_update_field(&field, effective) {
                graph.update_node(node_id, NodePatch(vec![nf]))?;
            }
        }
    }
    Ok(())
}
