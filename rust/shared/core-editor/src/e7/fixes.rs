//! `lint/fixes.ts` through the editor (`editor/bridges/lint.ts`): lint fixes applied as one undo
//! step, with the binding action of `editor/variable-bindings.ts` and the group-to-frame change
//! of `editor/structure/layer-type.ts` they need.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{self, PatchExt};
use scene_graph::scene::undo::Program;
use scene_graph::scene::values::strict_eq;
use scene_graph::scene::variables::{Fallback, PaintList, VarValue, paint_binding_target};
use scene_graph::types::{
    Color, InstanceOverrideState, JsString, NodeField, NodePatch, NodeType, Record, SceneNode, Slot,
};

use crate::{Act as RootAct, Editor, R, kind};

/// `applyLintFixes(requests)` for callers outside the editor: the same one-step batch as
/// [`Editor::apply_lint_fixes`], returning how many fixes changed the graph.
pub fn apply_lint_fixes(
    editor: &mut Editor,
    g: &mut Graph,
    requests: &[(JsString, LintFix)],
) -> R<f64> {
    editor.apply_lint_fixes(g, requests)
}

/// A fix of `lint` (`LintFix`, lint/types.ts), as the driver gives it.
#[derive(Clone, Debug)]
pub enum LintFix {
    Set(NodePatch),
    BindVariable { path: String, variable_id: JsString },
    ConvertToFrame,
    Delete,
}

/// A binding's undo step (variable-bindings.ts:84): redo binds again, undo puts back what the
/// layer and its instance owners had.
#[derive(Debug)]
pub struct Binding {
    node_id: JsString,
    path: String,
    variable_id: JsString,
    previous: NodePatch,
    paint: Option<(PaintList, usize, Color, f64)>,
    owners: Vec<(JsString, InstanceOverrideState)>,
}

/// The number fields a binding restores on undo (`restoresValue`, `NUMERIC_FIELDS`) among the
/// paths a lint fix binds.
pub(crate) const NUMBER_PATHS: [&str; 7] = [
    "cornerRadius",
    "itemSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "fontSize",
];

fn color_json(c: &Color) -> serde_json::Value {
    serde_json::json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a })
}

fn paints_of(node: &SceneNode, list: PaintList) -> Vec<(String, Color, f64)> {
    match list {
        PaintList::Fills => node.fills.value().map_or_else(Vec::new, |p| {
            p.iter()
                .map(|f| (f.type_.as_str().to_owned(), f.color.clone(), f.opacity))
                .collect()
        }),
        PaintList::Strokes => node.strokes.value().map_or_else(Vec::new, |p| {
            p.iter()
                .map(|f| (f.type_.as_str().to_owned(), f.color.clone(), f.opacity))
                .collect()
        }),
    }
}

fn bound_to<'a>(node: &'a SceneNode, path: &str) -> Option<&'a JsString> {
    node.bound_variables.value().and_then(|record| {
        record
            .0
            .iter()
            .find(|(k, _)| k.0.iter().copied().eq(path.encode_utf16()))
            .map(|(_, v)| v)
    })
}

/// `canBind(graph, node, path, variableId)` (fixes.ts:53).
pub(crate) fn can_bind(g: &Graph, node: &SceneNode, path: &str, variable_id: &JsString) -> R<bool> {
    if bound_to(node, path) == Some(variable_id) {
        return Ok(false);
    }
    let id = crate::node_id(node);
    if NUMBER_PATHS.contains(&path) {
        if path == "fontSize"
            && node
                .text_style_id
                .value()
                .and_then(|s| s.as_ref())
                .is_some_and(|s| !s.0.is_empty())
        {
            return Ok(false);
        }
        let value = fields::get(node, path).and_then(|f| match f {
            NodeField::Cornerradius(Slot::Value(v))
            | NodeField::Itemspacing(Slot::Value(v))
            | NodeField::Paddingtop(Slot::Value(v))
            | NodeField::Paddingright(Slot::Value(v))
            | NodeField::Paddingbottom(Slot::Value(v))
            | NodeField::Paddingleft(Slot::Value(v))
            | NodeField::Fontsize(Slot::Value(v)) => Some(v),
            _ => None,
        });
        let resolved = match g.resolve_variable_for_node(&id, variable_id, Fallback::Active) {
            Some(VarValue::Num(n)) => Some(n),
            _ => None,
        };
        return Ok(matches!((value, resolved), (Some(a), Some(b)) if a == b));
    }
    let Some((list, index)) = paint_binding_target(path) else {
        return Ok(false);
    };
    let paint = paints_of(node, list).into_iter().nth(index as usize);
    let color = match g.resolve_variable_for_node(&id, variable_id, Fallback::Active) {
        Some(VarValue::Color(c)) => Some(c),
        _ => None,
    };
    let (Some((paint_type, paint_color, opacity)), Some(color)) = (paint, color) else {
        return Ok(false);
    };
    if paint_type != "SOLID" {
        return Ok(false);
    }
    let shown = Color {
        a: opacity * paint_color.a,
        ..paint_color
    };
    Ok(sg_color::color_to_hex8(color_json(&shown), None)?
        == sg_color::color_to_hex8(color_json(&color), None)?)
}

/// The ancestors of `node`, nearest first.
fn ancestors<'a>(g: &'a Graph, node: &SceneNode) -> Vec<&'a SceneNode> {
    let mut out = Vec::new();
    let mut id = node.parent_id.value().cloned().flatten();
    while let Some(parent) = id.filter(|p| !p.0.is_empty()).and_then(|p| g.node(&p)) {
        out.push(parent);
        id = parent.parent_id.value().cloned().flatten();
    }
    out
}

/// `canRestructure(graph, node)` (fixes.ts:85).
pub(crate) fn can_restructure(g: &Graph, node: &SceneNode) -> bool {
    if node.locked.value().copied().unwrap_or(false) {
        return false;
    }
    !ancestors(g, node)
        .iter()
        .any(|p| matches!(kind(p), "COMPONENT" | "COMPONENT_SET" | "INSTANCE"))
}

impl Editor {
    /// `refreshBindings(nodeId)` (variable-bindings.ts:29); bound icons load asynchronously.
    fn refresh_bindings(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let changed =
            self.reconcile_variable_layouts(g, &super::Scope::Subtrees(vec![id.clone()]))?;
        crate::e6::load_bound_fonts(g, &changed)?;
        self.request_render();
        Ok(())
    }

    /// The binding's `apply` (variable-bindings.ts:73).
    fn apply_binding(&mut self, g: &mut Graph, step: &Binding) -> R<()> {
        g.bind_variable(&step.node_id, &step.path, &step.variable_id)?;
        let field = step.path.split('/').next().unwrap_or(&step.path);
        g.record_instance_override(&step.node_id, &[JsString::from(field)])?;
        self.refresh_bindings(g, &step.node_id)
    }

    /// `bindVariable(nodeId, path, variableId)` (variable-bindings.ts:121) for the paths a lint fix
    /// binds.
    pub(crate) fn bind_variable(
        &mut self,
        g: &mut Graph,
        node_id: &JsString,
        path: &str,
        variable_id: &JsString,
    ) -> R<()> {
        let Some(node) = g.node(node_id) else {
            return Ok(());
        };
        let mut previous = NodePatch(vec![
            NodeField::Boundvariables(Slot::Value(
                node.bound_variables.value().cloned().unwrap_or_default(),
            )),
            NodeField::Variablebindingscales(Slot::Value(
                node.variable_binding_scales
                    .value()
                    .cloned()
                    .unwrap_or_default(),
            )),
        ]);
        if NUMBER_PATHS.contains(&path)
            && let Some(value) = fields::get(node, path).or_else(|| fields::undefined_field(path))
        {
            previous.put(value);
        }
        let paint = paint_binding_target(path).and_then(|(list, index)| {
            let at = index as usize;
            paints_of(node, list)
                .into_iter()
                .nth(at)
                .map(|(_, color, opacity)| (list, at, color, opacity))
        });
        let owner = g.variable_binding_owner(node_id);
        let nearest = g.find_instance_ancestor(node_id);
        let mut owners: Vec<(JsString, InstanceOverrideState)> = Vec::new();
        for id in owner.into_iter().chain(nearest) {
            let Some(state) = g
                .node(&id)
                .and_then(|n| n.instance_overrides.value().cloned())
            else {
                continue;
            };
            match owners.iter_mut().find(|(o, _)| *o == id) {
                Some(entry) => entry.1 = state,
                None => owners.push((id, state)),
            }
        }
        let step = Rc::new(Binding {
            node_id: node_id.clone(),
            path: path.to_owned(),
            variable_id: variable_id.clone(),
            previous,
            paint,
            owners,
        });
        self.apply_binding(g, &step)?;
        self.push(
            g,
            &JsString::from("Bind variable"),
            Program::Run(RootAct::E7(super::Act::Binding(step.clone(), true))),
            Program::Run(RootAct::E7(super::Act::Binding(step, false))),
        );
        Ok(())
    }

    pub(crate) fn run_binding_act(&mut self, g: &mut Graph, step: &Binding, redo: bool) -> R<()> {
        if redo {
            // A failed redo only warns (variable-bindings.ts:88).
            let _ = self.apply_binding(g, step);
            return Ok(());
        }
        for (id, state) in &step.owners {
            g.update_node(
                id,
                NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(
                    state.clone(),
                ))]),
            )?;
        }
        let mut restored = step.previous.clone();
        let live = |id: &JsString| g.vars().variables().contains_key(id);
        let mut kept: Vec<JsString> = Vec::new();
        if let Some(NodeField::Boundvariables(Slot::Value(record))) =
            restored.field("boundVariables")
        {
            let record = Record(record.0.iter().filter(|(_, v)| live(v)).cloned().collect());
            kept = record.0.iter().map(|(k, _)| k.clone()).collect();
            restored.put(NodeField::Boundvariables(Slot::Value(record)));
        }
        if let Some(NodeField::Variablebindingscales(Slot::Value(record))) =
            restored.field("variableBindingScales")
        {
            let record = Record(
                record
                    .0
                    .iter()
                    .filter(|(k, _)| kept.contains(k))
                    .cloned()
                    .collect(),
            );
            restored.put(NodeField::Variablebindingscales(Slot::Value(record)));
        }
        if let (Some((list, index, color, opacity)), Some(current)) =
            (&step.paint, g.node(&step.node_id))
        {
            match list {
                PaintList::Fills => {
                    let mut paints = current.fills.value().cloned().unwrap_or_default();
                    if let Some(p) = paints.get_mut(*index) {
                        p.color = color.clone();
                        p.opacity = *opacity;
                        restored.put(NodeField::Fills(Slot::Value(paints)));
                    }
                }
                PaintList::Strokes => {
                    let mut paints = current.strokes.value().cloned().unwrap_or_default();
                    if let Some(p) = paints.get_mut(*index) {
                        p.color = color.clone();
                        p.opacity = *opacity;
                        restored.put(NodeField::Strokes(Slot::Value(paints)));
                    }
                }
            }
        }
        g.update_node(&step.node_id, restored)?;
        self.refresh_bindings(g, &step.node_id)
    }

    /// `convertToFrame(nodeId)` (layer-type.ts:83) for a group.
    fn convert_group_to_frame(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if !matches!(kind(node), "GROUP" | "SECTION") {
            return Ok(());
        }
        let holds_section = crate::child_ids(node)
            .iter()
            .any(|c| g.node(c).is_some_and(|c| kind(c) == "SECTION"));
        if holds_section {
            return Ok(());
        }
        let before = NodePatch(vec![
            fields::get(node, "type").unwrap_or(NodeField::Type(Slot::Undefined)),
            fields::get(node, "clipsContent").unwrap_or(NodeField::Clipscontent(Slot::Undefined)),
        ]);
        let after = NodePatch(vec![
            NodeField::Type(Slot::Value(NodeType::Frame)),
            NodeField::Clipscontent(Slot::Value(true)),
        ]);
        g.update_node(id, after.clone())?;
        self.run_layout_for_node(g, id)?;
        self.push(
            g,
            &JsString::from("Convert to frame"),
            Program::Run(RootAct::E7(super::Act::LayerType(id.clone(), after))),
            Program::Run(RootAct::E7(super::Act::LayerType(id.clone(), before))),
        );
        Ok(())
    }

    pub(crate) fn run_layer_type_act(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<()> {
        g.update_node(id, changes.clone())?;
        self.run_layout_for_node(g, id)
    }

    /// `applyLintFixes(requests)` (bridges/lint.ts:18, lint/fixes.ts:107): how many applied.
    pub fn apply_lint_fixes(&mut self, g: &mut Graph, requests: &[(JsString, LintFix)]) -> R<f64> {
        self.run_batch(g, &JsString::from("Fix design issues"), |e, g| {
            let mut updates: Vec<(JsString, NodePatch)> = Vec::new();
            let mut conversions: Vec<JsString> = Vec::new();
            let mut deletions: Vec<JsString> = Vec::new();
            let mut applied = 0.0;
            for (id, fix) in requests {
                let Some(node) = g.node(id) else {
                    continue;
                };
                match fix {
                    LintFix::BindVariable { path, variable_id } => {
                        if !can_bind(g, node, path, variable_id)? {
                            continue;
                        }
                        e.bind_variable(g, id, path, variable_id)?;
                    }
                    LintFix::Set(changes) => {
                        let changed = NodePatch(
                            changes
                                .0
                                .iter()
                                .filter(|f| {
                                    !strict_eq(fields::get(node, f.name()).as_ref(), Some(f))
                                })
                                .cloned()
                                .collect(),
                        );
                        if changed.0.is_empty() {
                            continue;
                        }
                        match updates.iter_mut().find(|(u, _)| u == id) {
                            Some(entry) => entry.1 = entry.1.spread(&changed),
                            None => updates.push((id.clone(), changed)),
                        }
                    }
                    LintFix::ConvertToFrame => {
                        if kind(node) != "GROUP"
                            || conversions.contains(id)
                            || !can_restructure(g, node)
                        {
                            continue;
                        }
                        conversions.push(id.clone());
                    }
                    LintFix::Delete => {
                        if node.visible.value().copied().unwrap_or(false)
                            || deletions.contains(id)
                            || !can_restructure(g, node)
                        {
                            continue;
                        }
                        deletions.push(id.clone());
                    }
                }
                applied += 1.0;
            }
            for (id, changes) in &updates {
                e.update_node_with_undo(g, id, changes, JsString::from("Fix design issue"))?;
            }
            for id in &conversions {
                e.convert_group_to_frame(g, id)?;
            }
            let roots: Vec<JsString> = deletions
                .iter()
                .filter(|id| {
                    g.node(id).is_some_and(|n| {
                        !ancestors(g, n)
                            .iter()
                            .any(|p| deletions.contains(&crate::node_id(p)))
                    })
                })
                .cloned()
                .collect();
            if !roots.is_empty() {
                e.delete_nodes(g, &roots, None)?;
            }
            Ok(applied)
        })
    }
}
