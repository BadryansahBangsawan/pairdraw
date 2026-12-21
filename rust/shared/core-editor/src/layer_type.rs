//! `editor/structure/layer-type.ts`: the types Figma's layer type menu switches between, the
//! options a node offers, and switching a layer to another type in place.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::fields;
use scene_graph::scene::group_bounds::GroupFit;
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, LayoutMode, NodeField, NodePatch, NodeType, SceneNode, Slot};

use crate::{Act as RootAct, Editor, R, child_ids, kind, truthy_parent};

/// The types Figma's layer type menu switches between (`LayerType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerType {
    Frame,
    Group,
    Section,
}

impl LayerType {
    /// The TypeScript spelling of the type.
    pub fn as_str(self) -> &'static str {
        match self {
            LayerType::Frame => "FRAME",
            LayerType::Group => "GROUP",
            LayerType::Section => "SECTION",
        }
    }

    /// Reads a TypeScript spelling (`FRAME`, `GROUP` or `SECTION`).
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "FRAME" => Some(LayerType::Frame),
            "GROUP" => Some(LayerType::Group),
            "SECTION" => Some(LayerType::Section),
            _ => None,
        }
    }
}

/// The types a layer can switch to (`layerTypeOptions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerTypeOptions {
    pub frame: bool,
    pub group: bool,
    pub section: bool,
}

impl LayerTypeOptions {
    /// Whether `ty` is offered for this node.
    pub fn allows(self, ty: LayerType) -> bool {
        match ty {
            LayerType::Frame => self.frame,
            LayerType::Group => self.group,
            LayerType::Section => self.section,
        }
    }
}

/// `layerTypeOptions(graph, node)` (layer-type.ts:48): a section sits on the page or in a section,
/// a group needs layers, a section never becomes a group, and one holding a section never becomes
/// a frame.
pub fn layer_type_options(g: &Graph, node: &SceneNode) -> LayerTypeOptions {
    let top_level = truthy_parent(node)
        .and_then(|p| g.node(p))
        .is_some_and(|parent| matches!(kind(parent), "CANVAS" | "SECTION"));
    // A frame cannot hold a section, so a section holding one stays a section.
    let holds_section = child_ids(node)
        .iter()
        .any(|id| g.node(id).is_some_and(|child| kind(child) == "SECTION"));
    LayerTypeOptions {
        frame: !holds_section,
        group: kind(node) != "SECTION" && !child_ids(node).is_empty(),
        section: top_level,
    }
}

/// What a frame has and a group does not, restored when the change to a group is undone
/// (`FRAME_ONLY_FIELDS`, layer-type.ts:12).
const FRAME_ONLY_FIELDS: [&str; 15] = [
    "type",
    "fills",
    "strokes",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "layoutMode",
    "clipsContent",
    "layoutGrids",
    "fillStyleId",
    "strokeStyleId",
    "gridStyleId",
];

/// What a frame or group has and a section does not, restored when the change is undone
/// (`NON_SECTION_FIELDS`, layer-type.ts:32).
const NON_SECTION_FIELDS: [&str; 8] = [
    "type",
    "opacity",
    "effects",
    "effectStyleId",
    "clipsContent",
    "layoutMode",
    "strokeWeight",
    "strokes",
];

/// One thing a layer type conversion's undo step does.
#[derive(Clone, Debug)]
pub enum Act {
    /// `pushChange`'s apply (layer-type.ts:66): `graph.updateNode(id, patch)` then
    /// `runLayoutForNode(id)`.
    Apply(JsString, NodePatch),
    /// frame -> group's `graph.updateNode(id, patch)`, before the fit and layout.
    Update(JsString, NodePatch),
    /// frame -> group's `redoGroupFit` (`true`) or `undoGroupFit` (`false`).
    Fit(Rc<GroupFit>, bool),
    /// frame -> group's `runLayoutForNode(id)`.
    Layout(JsString),
}

/// `pick(node, fields)`: the node's fields by name, in the order given, as a patch.
fn pick(node: &SceneNode, names: &[&str]) -> NodePatch {
    NodePatch(
        names
            .iter()
            .filter_map(|name| fields::get(node, name))
            .collect(),
    )
}

fn patch(fields: Vec<NodeField>) -> NodePatch {
    NodePatch(fields)
}

impl Editor {
    /// `convertLayerType(nodeId, type)` (layer-type.ts:160): switches a layer to another type in
    /// place, as Figma's layer type menu does.
    pub fn convert_layer_type(&mut self, g: &mut Graph, id: &JsString, ty: LayerType) -> R<()> {
        match ty {
            LayerType::Group => self.convert_frame_to_group(g, id),
            LayerType::Section => self.convert_to_section(g, id),
            LayerType::Frame => self.convert_to_frame(g, id),
        }
    }

    /// `pushChange(label, nodeId, before, after)` (layer-type.ts:61).
    fn push_change(
        &mut self,
        g: &mut Graph,
        label: &str,
        id: &JsString,
        before: NodePatch,
        after: NodePatch,
    ) -> R<()> {
        self.run_layer_type_conversion(g, &Act::Apply(id.clone(), after.clone()))?;
        let forward = Program::Run(RootAct::LayerType(Act::Apply(id.clone(), after)));
        let inverse = Program::Run(RootAct::LayerType(Act::Apply(id.clone(), before)));
        self.push(g, &JsString::from(label), forward, inverse);
        Ok(())
    }

    /// `convertToFrame(nodeId)` (layer-type.ts:83): a group or section becomes a frame in place.
    fn convert_to_frame(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if !matches!(kind(node), "GROUP" | "SECTION") || !layer_type_options(g, node).frame {
            return Ok(());
        }
        let before = pick(node, &["type", "clipsContent"]);
        let after = patch(vec![
            NodeField::Type(Slot::Value(NodeType::Frame)),
            NodeField::Clipscontent(Slot::Value(true)),
        ]);
        self.push_change(g, "Convert to frame", id, before, after)
    }

    /// `convertFrameToGroup(nodeId)` (layer-type.ts:100): a frame becomes a group in place, fitted
    /// to its children.
    fn convert_frame_to_group(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if kind(node) != "FRAME" || child_ids(node).is_empty() {
            return Ok(());
        }
        let before = pick(node, &FRAME_ONLY_FIELDS);
        let after = patch(vec![
            NodeField::Type(Slot::Value(NodeType::Group)),
            NodeField::Fills(Slot::Value(Vec::new())),
            NodeField::Strokes(Slot::Value(Vec::new())),
            NodeField::Cornerradius(Slot::Value(0.0)),
            NodeField::Topleftradius(Slot::Value(0.0)),
            NodeField::Toprightradius(Slot::Value(0.0)),
            NodeField::Bottomrightradius(Slot::Value(0.0)),
            NodeField::Bottomleftradius(Slot::Value(0.0)),
            NodeField::Independentcorners(Slot::Value(false)),
            NodeField::Layoutmode(Slot::Value(LayoutMode::None)),
            NodeField::Clipscontent(Slot::Value(false)),
            NodeField::Layoutgrids(Slot::Value(Vec::new())),
            NodeField::Fillstyleid(Slot::Value(None)),
            NodeField::Strokestyleid(Slot::Value(None)),
            NodeField::Gridstyleid(Slot::Value(None)),
        ]);
        g.update_node(id, after.clone())?;
        let mut fits = 0.0;
        let fit = g
            .fit_enclosing_groups(std::slice::from_ref(id), &mut fits)?
            .map(Rc::new);
        self.run_layout_for_node(g, id)?;
        let mut forward = vec![Program::Run(RootAct::LayerType(Act::Update(
            id.clone(),
            after,
        )))];
        if let Some(fit) = &fit {
            forward.push(Program::Run(RootAct::LayerType(Act::Fit(
                fit.clone(),
                true,
            ))));
        }
        forward.push(Program::Run(RootAct::LayerType(Act::Layout(id.clone()))));
        let mut inverse = Vec::new();
        if let Some(fit) = &fit {
            inverse.push(Program::Run(RootAct::LayerType(Act::Fit(
                fit.clone(),
                false,
            ))));
        }
        inverse.push(Program::Run(RootAct::LayerType(Act::Update(
            id.clone(),
            before,
        ))));
        inverse.push(Program::Run(RootAct::LayerType(Act::Layout(id.clone()))));
        self.push(
            g,
            &JsString::from("Convert to group"),
            Program::Seq(forward),
            Program::Seq(inverse),
        );
        Ok(())
    }

    /// `convertToSection(nodeId)` (layer-type.ts:141): a frame or group on the page or in a
    /// section becomes a section in place.
    fn convert_to_section(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if !matches!(kind(node), "FRAME" | "GROUP") || !layer_type_options(g, node).section {
            return Ok(());
        }
        let before = pick(node, &NON_SECTION_FIELDS);
        let Some(strokes) = node.strokes.value() else {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'map')".to_owned(),
            );
        };
        let strokes = strokes
            .iter()
            .cloned()
            .map(|mut stroke| {
                stroke.weight = 1.0;
                stroke
            })
            .collect();
        let after = patch(vec![
            NodeField::Type(Slot::Value(NodeType::Section)),
            NodeField::Opacity(Slot::Value(1.0)),
            NodeField::Effects(Slot::Value(Vec::new())),
            NodeField::Effectstyleid(Slot::Value(None)),
            NodeField::Clipscontent(Slot::Value(false)),
            NodeField::Layoutmode(Slot::Value(LayoutMode::None)),
            NodeField::Strokeweight(Slot::Value(1.0)),
            NodeField::Strokes(Slot::Value(strokes)),
        ]);
        self.push_change(g, "Convert to section", id, before, after)
    }

    /// Runs one step of a layer type conversion's undo entry.
    pub(crate) fn run_layer_type_conversion(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Apply(id, changes) => {
                g.update_node(id, changes.clone())?;
                self.run_layout_for_node(g, id)
            }
            Act::Update(id, changes) => g.update_node(id, changes.clone()),
            Act::Fit(fit, redo) => {
                if *redo {
                    g.redo_group_fit(fit)
                } else {
                    g.undo_group_fit(fit)
                }
            }
            Act::Layout(id) => self.run_layout_for_node(g, id),
        }
    }
}
