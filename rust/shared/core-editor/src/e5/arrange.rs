//! `layout/arrange/{layers,apply,routes}.ts`: arranging layers with ELK. The box layout itself
//! is `core-arrange` (`boxes.ts`) running elkjs in the shared QuickJS sandbox; this module reads
//! the layers and connectors, applies what the layout answered, and routes the edges.

use std::collections::{HashMap, HashSet};

use scene_graph::matrix::{IDENTITY, invert, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::{
    CONNECTOR_LABEL_PADDING, Piece, Pt, Side, elbow_control_points,
};
use scene_graph::types::{
    ConnectorControlPoint, ConnectorEndpoint, ConnectorLineType, ConnectorMagnet, JsString,
    NodeField, SceneNode, Slot, Vector,
};

use crate::{Editor, R, child_ids, kind, patch};

/// Room between layers (`SPACING` in `layers.ts`).
const SPACING: f64 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Spread,
    Compact,
    Pack,
    Flow,
    Tree,
    Radial,
    Network,
    Grid,
    Row,
    Column,
    /// A name none of the above: ELK gets no algorithm and runs its default (`unknown` here is
    /// not one of core-arrange's names either).
    Unknown,
}

impl Layout {
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "spread" => Self::Spread,
            "compact" => Self::Compact,
            "pack" => Self::Pack,
            "flow" => Self::Flow,
            "tree" => Self::Tree,
            "radial" => Self::Radial,
            "network" => Self::Network,
            "grid" => Self::Grid,
            "row" => Self::Row,
            "column" => Self::Column,
            _ => Self::Unknown,
        })
    }

    fn is_line(self) -> bool {
        matches!(self, Self::Grid | Self::Row | Self::Column)
    }

    fn elk(self) -> &'static str {
        match self {
            Self::Spread => "spread",
            Self::Compact => "compact",
            Self::Pack => "pack",
            Self::Flow => "flow",
            Self::Tree => "tree",
            Self::Radial => "radial",
            Self::Network => "network",
            Self::Unknown => "unknown",
            _ => "spread",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Tb,
    Bt,
    Lr,
    Rl,
}

impl Direction {
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "TB" => Self::Tb,
            "BT" => Self::Bt,
            "LR" => Self::Lr,
            "RL" => Self::Rl,
            _ => return None,
        })
    }

    fn text(self) -> &'static str {
        match self {
            Self::Tb => "TB",
            Self::Bt => "BT",
            Self::Lr => "LR",
            Self::Rl => "RL",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Options {
    pub layout: Layout,
    pub direction: Option<Direction>,
    pub spacing: Option<f64>,
    pub columns: Option<f64>,
    /// The script named a direction none of TB, BT, LR, RL: `ELK_DIRECTION[...]` is then
    /// `undefined`, and the ELK graph's `FLOW_SIDES[...]` destructure throws.
    pub invalid_direction: bool,
}

/// What an arrangement moved (`LayerArrangement`).
pub struct Moved {
    pub layers: usize,
    pub groups: usize,
    pub connectors: usize,
}

fn parent_id(node: &SceneNode) -> Option<JsString> {
    node.parent_id.value().and_then(|value| value.clone())
}

fn end_node(end: Option<&ConnectorEndpoint>) -> Option<JsString> {
    end.and_then(|end| end.node_id.clone())
}

fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn box_of(node: &SceneNode) -> (f64, f64, f64, f64) {
    (
        number(&node.x),
        number(&node.y),
        number(&node.width),
        number(&node.height),
    )
}

/// `uniq(ids)` keeping the first occurrence.
fn unique(ids: &[JsString]) -> Vec<JsString> {
    let mut seen = HashSet::new();
    ids.iter()
        .filter(|id| seen.insert((*id).clone()))
        .cloned()
        .collect()
}

/// A chosen section lays out around its children when all of them were chosen too (`groupsAmong`).
fn groups_among(g: &Graph, chosen: &HashSet<JsString>) -> HashSet<JsString> {
    let mut groups = HashSet::new();
    for id in chosen {
        let Some(node) = g.node(id) else { continue };
        if kind(node) != "SECTION" {
            continue;
        }
        let children: Vec<JsString> = g
            .get_children(id)
            .into_iter()
            .filter(|child| g.node(child).is_some_and(|c| kind(c) != "CONNECTOR"))
            .collect();
        if !children.is_empty() && children.iter().all(|child| chosen.contains(child)) {
            groups.insert(id.clone());
        }
    }
    groups
}

fn moves_with_ancestor(
    g: &Graph,
    node: &SceneNode,
    given: &HashSet<JsString>,
    groups: &HashSet<JsString>,
) -> bool {
    let mut ancestor = parent_id(node);
    while let Some(id) = ancestor {
        if given.contains(&id) && !groups.contains(&id) {
            return true;
        }
        let Some(parent) = g.node(&id) else { break };
        ancestor = parent_id(parent);
    }
    false
}

struct Chosen {
    nodes: Vec<SceneNode>,
    groups: HashSet<JsString>,
    top: Vec<SceneNode>,
}

fn chosen_layers(g: &Graph, ids: &[JsString]) -> Chosen {
    let given: Vec<SceneNode> = unique(ids)
        .iter()
        .filter_map(|id| g.node(id).cloned())
        .filter(|node| kind(node) != "CONNECTOR" && kind(node) != "CANVAS")
        .collect();
    let chosen: HashSet<JsString> = given.iter().filter_map(|n| n.id.value().cloned()).collect();
    let groups = groups_among(g, &chosen);
    let nodes: Vec<SceneNode> = given
        .iter()
        .filter(|node| !moves_with_ancestor(g, node, &chosen, &groups))
        .cloned()
        .collect();
    let top = nodes
        .iter()
        .filter(|node| !parent_id(node).is_some_and(|parent| groups.contains(&parent)))
        .cloned()
        .collect();
    Chosen { nodes, groups, top }
}

/// Why `arrangeLayers` would refuse these layers with `layout`, or `None` (`arrangeProblem`).
pub fn arrange_problem(g: &Graph, ids: &[JsString], layout: Layout) -> Option<&'static str> {
    let chosen = chosen_layers(g, ids);
    let parents = |nodes: &[SceneNode]| -> HashSet<Option<JsString>> {
        nodes.iter().map(parent_id).collect()
    };
    if layout.is_line() {
        return (parents(&chosen.nodes).len() > 1)
            .then_some("Layers to place in a grid, row, or column must share a parent");
    }
    (parents(&chosen.top).len() > 1)
        .then_some("Layers to arrange must share a parent, apart from those in chosen sections")
}

struct Edge {
    id: JsString,
    from: JsString,
    to: JsString,
    label: Option<(f64, f64)>,
}

fn chosen_owner(g: &Graph, node_id: &JsString, chosen: &HashSet<JsString>) -> Option<JsString> {
    let mut current = Some(node_id.clone());
    while let Some(id) = current {
        if chosen.contains(&id) {
            return Some(id);
        }
        let node = g.node(&id)?;
        current = parent_id(node);
    }
    None
}

/// `connectorLabelSize`, or `None` for a connector without a label.
fn connector_label_size(g: &Graph, connector: &SceneNode) -> Option<(f64, f64)> {
    let sublayers = g.connector_sublayers(connector)?;
    let label = g.node(&sublayers.label)?;
    let text = label.text.value()?;
    if text.0.is_empty() {
        return None;
    }
    Some((
        number(&label.width) + 2.0 * CONNECTOR_LABEL_PADDING,
        number(&label.height) + 2.0 * CONNECTOR_LABEL_PADDING,
    ))
}

fn connector_edges(
    g: &Graph,
    page: &JsString,
    chosen: &HashSet<JsString>,
) -> (Vec<Edge>, HashMap<JsString, JsString>) {
    let mut edges = Vec::new();
    let mut joined = HashMap::new();
    for (id, _) in g.flatten_tree(Some(page), 0.0) {
        let Some(node) = g.node(&id) else { continue };
        if kind(node) != "CONNECTOR" {
            continue;
        }
        let start = end_node(
            node.connector_start
                .value()
                .and_then(|value| value.as_ref()),
        );
        let end = end_node(node.connector_end.value().and_then(|value| value.as_ref()));
        let (Some(start), Some(end)) = (start, end) else {
            continue;
        };
        let (Some(from), Some(to)) = (
            chosen_owner(g, &start, chosen),
            chosen_owner(g, &end, chosen),
        ) else {
            continue;
        };
        if from == to {
            continue;
        }
        edges.push(Edge {
            id: id.clone(),
            from: from.clone(),
            to: to.clone(),
            label: connector_label_size(g, node),
        });
        if from == start && to == end {
            joined.insert(id.clone(), id.clone());
        }
    }
    (edges, joined)
}

/// `readFrom`: everything an arrangement reads, as a stable string.
fn read_from(
    g: &Graph,
    page: &JsString,
    nodes: &[SceneNode],
    groups: &HashSet<JsString>,
) -> String {
    let chosen: HashSet<JsString> = nodes.iter().filter_map(|n| n.id.value().cloned()).collect();
    let layer = |node: &SceneNode| {
        let (x, y, width, height) = box_of(node);
        let parent = parent_id(node).unwrap_or_default();
        let id = node.id.value().cloned().unwrap_or_default();
        if groups.contains(&id) {
            format!(
                "[{parent:?},{x:?},{y:?},{width:?},{height:?},{:?}]",
                child_ids(node)
            )
        } else {
            format!("[{parent:?},{x:?},{y:?},{width:?},{height:?}]")
        }
    };
    let connector = |id: &JsString| {
        let Some(node) = g.node(id) else {
            return "null".to_owned();
        };
        let parent = parent_id(node).unwrap_or_default();
        format!(
            "[{id:?},{parent:?},{:?},{:?},{:?},{:?}]",
            node.connector_start.value(),
            node.connector_end.value(),
            node.connector_line_type.value(),
            connector_label_size(g, node)
        )
    };
    let (edges, _) = connector_edges(g, page, &chosen);
    let layers: Vec<String> = nodes.iter().map(layer).collect();
    let edges: Vec<String> = edges.iter().map(|edge| connector(&edge.id)).collect();
    format!("[{layers:?},{edges:?}]")
}

fn position(g: &Graph, node: &SceneNode, groups: &HashSet<JsString>) -> (f64, f64) {
    let (x, y, _, _) = box_of(node);
    let parent = parent_id(node)
        .filter(|parent| groups.contains(parent))
        .and_then(|parent| g.node(&parent));
    match parent {
        Some(parent) => {
            let (px, py) = position(g, parent, groups);
            (px + x, py + y)
        }
        None => (x, y),
    }
}

fn js_number(value: f64) -> String {
    if value.is_finite() {
        serde_json::Number::from_f64(value).map_or_else(|| "null".to_owned(), |n| n.to_string())
    } else {
        "null".to_owned()
    }
}

fn point_json(point: (f64, f64)) -> String {
    format!(
        "{{\"x\":{},\"y\":{}}}",
        js_number(point.0),
        js_number(point.1)
    )
}

fn member_json(
    id: &JsString,
    position: Option<(f64, f64)>,
    group: Option<&JsString>,
    size: Option<(f64, f64)>,
) -> String {
    let mut fields = vec![format!(
        "\"id\":{}",
        serde_json::to_string(&String::from_utf16_lossy(&id.0)).unwrap_or_default()
    )];
    if let Some((x, y)) = position {
        fields.push(format!("\"position\":{}", point_json((x, y))));
    }
    if let Some(group) = group {
        fields.push(format!(
            "\"group\":{}",
            serde_json::to_string(&String::from_utf16_lossy(&group.0)).unwrap_or_default()
        ));
    }
    if let Some((width, height)) = size {
        fields.push(format!(
            "\"width\":{},\"height\":{}",
            js_number(width),
            js_number(height)
        ));
    }
    format!("{{{}}}", fields.join(","))
}

fn input_json(
    g: &Graph,
    input_layout: Layout,
    options: &Options,
    nodes: &[SceneNode],
    groups: &HashSet<JsString>,
    edges: &[Edge],
) -> String {
    let mut members = Vec::new();
    let mut group_members = Vec::new();
    for node in nodes {
        let id = node.id.value().cloned().unwrap_or_default();
        let group = parent_id(node).filter(|parent| groups.contains(parent));
        let position = position(g, node, groups);
        if groups.contains(&id) {
            group_members.push(member_json(&id, Some(position), group.as_ref(), None));
        } else {
            let (_, _, width, height) = box_of(node);
            members.push(member_json(
                &id,
                Some(position),
                group.as_ref(),
                Some((width, height)),
            ));
        }
    }
    let edges: Vec<String> = edges
        .iter()
        .map(|edge| {
            let mut fields = vec![
                format!(
                    "\"id\":{}",
                    serde_json::to_string(&String::from_utf16_lossy(&edge.id.0))
                        .unwrap_or_default()
                ),
                format!(
                    "\"from\":{}",
                    serde_json::to_string(&String::from_utf16_lossy(&edge.from.0))
                        .unwrap_or_default()
                ),
                format!(
                    "\"to\":{}",
                    serde_json::to_string(&String::from_utf16_lossy(&edge.to.0))
                        .unwrap_or_default()
                ),
            ];
            if let Some((width, height)) = edge.label {
                fields.push(format!(
                    "\"label\":{{\"width\":{},\"height\":{}}}",
                    js_number(width),
                    js_number(height)
                ));
            }
            format!("{{{}}}", fields.join(","))
        })
        .collect();
    let direction = options
        .direction
        .map(|direction| {
            format!(
                ",\"direction\":{}",
                serde_json::to_string(direction.text()).unwrap_or_default()
            )
        })
        .unwrap_or_default();
    let spacing = options
        .spacing
        .map(|spacing| format!(",\"spacing\":{}", js_number(spacing)))
        .unwrap_or_default();
    format!(
        "{{\"input\":{{\"layout\":{}{direction}{spacing},\"boxes\":[{}],\"groups\":[{}],\"edges\":[{}]}}}}",
        serde_json::to_string(input_layout.elk()).unwrap_or_default(),
        members.join(","),
        group_members.join(","),
        edges.join(",")
    )
}

type Rect = (f64, f64, f64, f64);
type Route<'a> = (Side, Side, &'a [(f64, f64)]);

/// An arranged edge: its id, the two sides it leaves and enters, and its route points.
type ArrangedEdge = (JsString, (Side, Side, Vec<(f64, f64)>));

struct Arrangement {
    boxes: Vec<(JsString, Rect)>,
    groups: Vec<(JsString, Rect)>,
    edges: Vec<ArrangedEdge>,
}

fn parse_arrangement(text: &str) -> Option<Arrangement> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let ok = value.get("ok")?;
    let rect = |value: &serde_json::Value| -> Option<Rect> {
        Some((
            value.get("x")?.as_f64()?,
            value.get("y")?.as_f64()?,
            value.get("width")?.as_f64()?,
            value.get("height")?.as_f64()?,
        ))
    };
    let list = |key: &str| -> Vec<(JsString, serde_json::Value)> {
        ok.get(key)
            .and_then(|value| value.as_array())
            .map(|pairs| {
                pairs
                    .iter()
                    .filter_map(|pair| {
                        let pair = pair.as_array()?;
                        Some((
                            JsString(pair.first()?.as_str()?.encode_utf16().collect()),
                            pair.get(1)?.clone(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut boxes = Vec::new();
    for (id, value) in list("boxes") {
        boxes.push((id, rect(&value)?));
    }
    let mut groups = Vec::new();
    for (id, value) in list("groups") {
        groups.push((id, rect(&value)?));
    }
    let mut edges = Vec::new();
    for (id, value) in list("edges") {
        let side = |key: &str| -> Option<Side> {
            Some(match value.get(key)?.as_str()? {
                "TOP" => Side::Top,
                "RIGHT" => Side::Right,
                "BOTTOM" => Side::Bottom,
                "LEFT" => Side::Left,
                _ => return None,
            })
        };
        let points = value
            .get("points")?
            .as_array()?
            .iter()
            .filter_map(|point| Some((point.get("x")?.as_f64()?, point.get("y")?.as_f64()?)))
            .collect();
        edges.push((id, (side("startSide")?, side("endSide")?, points)));
    }
    Some(Arrangement {
        boxes,
        groups,
        edges,
    })
}

fn side_magnet(side: Option<Side>) -> ConnectorMagnet {
    match side {
        Some(Side::Top) => ConnectorMagnet::Top,
        Some(Side::Right) => ConnectorMagnet::Right,
        Some(Side::Bottom) => ConnectorMagnet::Bottom,
        Some(Side::Left) => ConnectorMagnet::Left,
        None => ConnectorMagnet::Auto,
    }
}

fn bound(id: &JsString, magnet: ConnectorMagnet) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet,
        node_id: Some(id.clone()),
        position: Vector { x: 0.0, y: 0.0 },
    }
}

impl Editor {
    /// `arrangeLayers(graph, ids, options, commit)`: the layout runs before any layer moves.
    pub fn arrange_layers(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        options: &Options,
    ) -> R<Moved> {
        if let Some(problem) = arrange_problem(g, ids, options.layout) {
            return Err(format!("Error: {problem}"));
        }
        let chosen = chosen_layers(g, ids);
        let chosen_ids: Vec<JsString> = chosen
            .nodes
            .iter()
            .filter_map(|node| node.id.value().cloned())
            .collect();
        if options.layout.is_line() {
            let nodes = chosen.nodes.clone();
            let mut connectors = 0;
            self.record_edit(g, "Arrange", false, true, |e, g| {
                e.line(g, &nodes, options)?;
                connectors = e.relayout_affected(g, &chosen_ids)?;
                Ok(())
            })?;
            return Ok(Moved {
                layers: chosen.nodes.len(),
                groups: 0,
                connectors,
            });
        }
        if options.invalid_direction {
            return Err(
                "TypeError: undefined is not iterable (cannot read property Symbol(Symbol.iterator))"
                    .to_owned(),
            );
        }
        let Some(page) = chosen
            .top
            .first()
            .and_then(|node| node.id.value().and_then(|id| g.page_of(id)))
        else {
            return Ok(Moved {
                layers: 0,
                groups: 0,
                connectors: 0,
            });
        };
        let (edges, joined) = connector_edges(g, &page, &chosen_ids.iter().cloned().collect());
        let script = input_json(
            g,
            options.layout,
            options,
            &chosen.nodes,
            &chosen.groups,
            &edges,
        );
        let before = read_from(g, &page, &chosen.nodes, &chosen.groups);
        let answer = core_arrange::arrange_json(&script);
        let Some(arrangement) = parse_arrangement(&answer) else {
            return Err(format!("Error: {answer}"));
        };
        if read_from(g, &page, &chosen.nodes, &chosen.groups) != before {
            return Err(
                "Error: The layers changed while they were being arranged; nothing was moved"
                    .to_owned(),
            );
        }
        let top_left = (
            chosen
                .top
                .iter()
                .map(|node| number(&node.x))
                .fold(f64::INFINITY, f64::min),
            chosen
                .top
                .iter()
                .map(|node| number(&node.y))
                .fold(f64::INFINITY, f64::min),
        );
        let joined_before = joined.len();
        self.record_edit(g, "Arrange", false, true, |e, g| {
            e.apply_arrangement(g, options, &chosen, &edges, &joined, &arrangement, top_left)?;
            e.relayout_affected(g, &chosen_ids)?;
            Ok(())
        })?;
        let layers = chosen
            .nodes
            .iter()
            .filter(|node| {
                node.id
                    .value()
                    .is_some_and(|id| !chosen.groups.contains(id))
            })
            .count();
        Ok(Moved {
            layers,
            groups: chosen.groups.len(),
            connectors: joined_before,
        })
    }

    fn line(&mut self, g: &mut Graph, nodes: &[SceneNode], options: &Options) -> R<()> {
        let spacing = options.spacing.unwrap_or(SPACING);
        let Some(first) = nodes.first() else {
            return Ok(());
        };
        let mut columns = options
            .columns
            .unwrap_or_else(|| (nodes.len() as f64).sqrt().ceil());
        if options.layout == Layout::Row {
            columns = nodes.len() as f64;
        }
        if options.layout == Layout::Column {
            columns = 1.0;
        }
        let (first_x, first_y, _, _) = box_of(first);
        let mut x = first_x;
        let mut y = first_y;
        let mut row_height = 0.0f64;
        for (index, node) in nodes.iter().enumerate() {
            if index > 0 && (index as f64) % columns == 0.0 {
                x = first_x;
                y += row_height + spacing;
                row_height = 0.0;
            }
            let id = node.id.value().cloned().unwrap_or_default();
            g.update_node(
                &id,
                patch(vec![
                    NodeField::X(Slot::Value(x)),
                    NodeField::Y(Slot::Value(y)),
                ]),
            )?;
            let (_, _, width, height) = box_of(node);
            x += width + spacing;
            row_height = row_height.max(height);
        }
        Ok(())
    }

    fn relayout_affected(&mut self, g: &mut Graph, chosen: &[JsString]) -> R<usize> {
        let moved = g.connectors_affected_by(chosen);
        for id in &moved {
            if g.node(id).is_some() {
                g.layout_connector(id, false, false)?;
            }
        }
        Ok(moved.len())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "`applyArrangement`'s own arguments"
    )]
    fn apply_arrangement(
        &mut self,
        g: &mut Graph,
        options: &Options,
        chosen: &Chosen,
        edges: &[Edge],
        joined: &HashMap<JsString, JsString>,
        arrangement: &Arrangement,
        top_left: (f64, f64),
    ) -> R<()> {
        let mut boxes: Vec<(JsString, (f64, f64, f64, f64))> = arrangement.groups.clone();
        boxes.extend(arrangement.boxes.iter().cloned());
        if boxes.is_empty() {
            return Ok(());
        }
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for (_, (x, y, width, height)) in &boxes {
            min_x = min_x.min(*x);
            min_y = min_y.min(*y);
            max_x = max_x.max(*x + *width);
            max_y = max_y.max(*y + *height);
        }
        let delta = (top_left.0 - min_x, top_left.1 - min_y);
        let group_of: HashMap<JsString, Option<JsString>> = chosen
            .nodes
            .iter()
            .filter_map(|node| {
                let id = node.id.value().cloned()?;
                Some((
                    id,
                    parent_id(node).filter(|parent| chosen.groups.contains(parent)),
                ))
            })
            .collect();
        let boxes_of: HashMap<JsString, (f64, f64, f64, f64)> = boxes.iter().cloned().collect();
        // The layer the arrangement's top-level layers share.
        let top_layer = chosen
            .nodes
            .iter()
            .find(|node| {
                node.id
                    .value()
                    .and_then(|id| group_of.get(id).cloned().flatten())
                    .is_none()
            })
            .and_then(|node| node.id.value().cloned());
        let parent = top_layer.and_then(|id| g.node(&id)).and_then(parent_id);
        let layer_of: HashMap<JsString, JsString> = chosen
            .nodes
            .iter()
            .filter_map(|node| Some((node.id.value().cloned()?, node.id.value().cloned()?)))
            .collect();
        for (id, (box_x, box_y, width, height)) in &boxes {
            let Some(layer) = layer_of.get(id) else {
                continue;
            };
            let group = group_of.get(id).cloned().flatten();
            let outer = group.as_ref().and_then(|group| boxes_of.get(group));
            let (x, y) = match outer {
                Some((outer_x, outer_y, _, _)) => (box_x - outer_x, box_y - outer_y),
                None => (box_x + delta.0, box_y + delta.1),
            };
            let fields = if arrangement.groups.iter().any(|(group, _)| group == id) {
                vec![
                    NodeField::X(Slot::Value(x)),
                    NodeField::Y(Slot::Value(y)),
                    NodeField::Width(Slot::Value(*width)),
                    NodeField::Height(Slot::Value(*height)),
                ]
            } else {
                vec![NodeField::X(Slot::Value(x)), NodeField::Y(Slot::Value(y))]
            };
            g.update_node(layer, patch(fields))?;
        }
        for edge in edges {
            let Some(connector_id) = joined.get(&edge.id) else {
                continue;
            };
            let (Some(start), Some(end)) = (layer_of.get(&edge.from), layer_of.get(&edge.to))
            else {
                continue;
            };
            let route = arrangement
                .edges
                .iter()
                .find(|(id, _)| id == &edge.id)
                .map(|(_, route)| route);
            let connector = g.node(connector_id).cloned();
            let Some(connector) = connector else { continue };
            let connector_parent = parent_id(&connector);
            let to_parent =
                invert(&g.parent_world_matrix_of(connector_parent.as_ref())).unwrap_or(IDENTITY);
            let into = multiply(&to_parent, &g.parent_world_matrix_of(parent.as_ref()));
            let place = |point: (f64, f64)| -> (f64, f64) {
                map_point(&into, point.0 + delta.0, point.1 + delta.1)
            };
            self.join_connector(
                g,
                connector_id,
                start,
                end,
                route.map(|(a, b, c)| (*a, *b, c.as_slice())),
                &place,
            )?;
        }
        let _ = options;
        Ok(())
    }

    fn join_connector(
        &mut self,
        g: &mut Graph,
        connector_id: &JsString,
        start: &JsString,
        end: &JsString,
        route: Option<Route<'_>>,
        place: &dyn Fn((f64, f64)) -> (f64, f64),
    ) -> R<()> {
        let Some(connector) = g.node(connector_id).cloned() else {
            return Ok(());
        };
        let straight = connector.connector_line_type.value() == Some(&ConnectorLineType::Straight);
        if straight {
            g.layout_connector(connector_id, false, false)?;
            return Ok(());
        }
        let (start_side, end_side, points) = match route {
            Some((start_side, end_side, points)) => (Some(start_side), Some(end_side), points),
            None => (None, None, &[][..]),
        };
        g.update_node(
            connector_id,
            patch(vec![
                NodeField::Connectorstart(Slot::Value(Some(bound(start, side_magnet(start_side))))),
                NodeField::Connectorend(Slot::Value(Some(bound(end, side_magnet(end_side))))),
                NodeField::Connectorcurvehandles(Slot::Value(None)),
                NodeField::Connectorcontrolpoints(Slot::Value(Vec::new())),
            ]),
        )?;
        if connector.connector_line_type.value() == Some(&ConnectorLineType::Curved) {
            g.layout_connector(connector_id, false, false)?;
            return Ok(());
        }
        let placed: Vec<(f64, f64)> = points.iter().map(|point| place(*point)).collect();
        self.run_connector_along(g, connector_id, &placed)
    }

    /// `runConnectorAlong`: an elbow through right-angled route points.
    fn run_connector_along(
        &mut self,
        g: &mut Graph,
        connector_id: &JsString,
        route: &[(f64, f64)],
    ) -> R<()> {
        g.layout_connector(connector_id, false, false)?;
        let Some(node) = g.node(connector_id).cloned() else {
            return Ok(());
        };
        let pieces: Vec<Piece> = route
            .windows(2)
            .map(|pair| Piece {
                from: Pt {
                    x: pair[0].0,
                    y: pair[0].1,
                },
                to: Pt {
                    x: pair[1].0,
                    y: pair[1].1,
                },
                handle_from: Pt { x: 0.0, y: 0.0 },
                handle_to: Pt { x: 0.0, y: 0.0 },
            })
            .collect();
        let (node_x, node_y, _, _) = box_of(&node);
        let controls: Vec<ConnectorControlPoint> = elbow_control_points(&pieces)
            .into_iter()
            .map(|control| ConnectorControlPoint {
                position: Vector {
                    x: control.position.x - node_x,
                    y: control.position.y - node_y,
                },
                ..control
            })
            .collect();
        g.update_node(
            connector_id,
            patch(vec![NodeField::Connectorcontrolpoints(Slot::Value(
                controls,
            ))]),
        )?;
        g.layout_connector(connector_id, false, false)?;
        Ok(())
    }
}
