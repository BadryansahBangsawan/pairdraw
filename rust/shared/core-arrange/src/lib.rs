//! The Rust port of `arrange.ts`: the data-only `arrangeBoxes` from
//! `packages/core/src/layout/arrange/boxes.ts`, with elkjs 0.12.0 running in the shared QuickJS
//! sandbox (`js-sandbox`, ADR-019). The graph side of `layout/arrange/` stays TS.
//!
//! The graph handed to ELK is built here, box for box, as the TS builds it; only `layout()` runs
//! in JavaScript. ELK's numbers come back as JSON and are collected here, so `collect`, the
//! two-pass `compact` and `radial`/`network` paths, and the tree sides are all Rust.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use js_json::Json;
use js_sandbox::{Limits, Sandbox, SandboxError};

const SPACING: f64 = 40.0;
/// Room inside a group around what it holds, and above it for the group's title.
const GROUP_PADDING: f64 = 24.0;
const GROUP_TITLE: f64 = 48.0;
/// First move of the duplicate-centre nudge, in pixels.
const NUDGE: f64 = 0.5;

const LAYOUT_TIME: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Spread,
    Compact,
    Pack,
    Flow,
    Tree,
    Radial,
    Network,
    /// A name ELK does not know: the options carry no algorithm, so ELK runs its default
    /// (among the registered ones, `layered`).
    Unknown,
}

impl Layout {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "spread" => Self::Spread,
            "compact" => Self::Compact,
            "pack" => Self::Pack,
            "flow" => Self::Flow,
            "tree" => Self::Tree,
            "radial" => Self::Radial,
            "network" => Self::Network,
            // The editor's sentinel for a name ELK does not know (`e5/arrange.rs`); the
            // arrange-boxes script contract still rejects every other unknown name.
            "unknown" => Self::Unknown,
            _ => return None,
        })
    }

    /// The ELK algorithm, or `None` when the name is unknown: `ALGORITHMS[input.layout]` is then
    /// `undefined` (`boxes.ts`), and ELK runs its default.
    fn algorithm(self) -> Option<&'static str> {
        Some(match self {
            Self::Spread => "sporeOverlap",
            Self::Compact => "sporeCompaction",
            Self::Pack => "rectpacking",
            Self::Flow => "layered",
            Self::Tree => "mrtree",
            Self::Radial => "radial",
            Self::Network => "stress",
            Self::Unknown => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Tb,
    Bt,
    Lr,
    Rl,
}

impl Direction {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "TB" => Self::Tb,
            "BT" => Self::Bt,
            "LR" => Self::Lr,
            "RL" => Self::Rl,
            _ => return None,
        })
    }

    fn elk(self) -> &'static str {
        match self {
            Self::Tb => "DOWN",
            Self::Bt => "UP",
            Self::Lr => "RIGHT",
            Self::Rl => "LEFT",
        }
    }

    /// The side a flow's edges leave a box by, and the side they enter one by.
    fn flow_sides(self) -> (Side, Side) {
        match self {
            Self::Tb => (Side::Bottom, Side::Top),
            Self::Bt => (Side::Top, Side::Bottom),
            Self::Lr => (Side::Right, Side::Left),
            Self::Rl => (Side::Left, Side::Right),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    fn elk(self) -> &'static str {
        match self {
            Self::Top => "NORTH",
            Self::Right => "EAST",
            Self::Bottom => "SOUTH",
            Self::Left => "WEST",
        }
    }
}

#[derive(Clone, Copy)]
struct Vector {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone)]
struct Member {
    id: String,
    group: Option<String>,
    position: Option<Vector>,
}

#[derive(Clone)]
struct BoxMember {
    member: Member,
    size: Size,
}

#[derive(Clone)]
struct Edge {
    id: String,
    from: String,
    to: String,
    label: Option<Size>,
}

struct Input {
    layout: Layout,
    direction: Option<Direction>,
    spacing: Option<f64>,
    boxes: Vec<BoxMember>,
    groups: Vec<Member>,
    edges: Vec<Edge>,
}

impl Input {
    fn direction(&self) -> Direction {
        self.direction.unwrap_or(Direction::Tb)
    }

    fn with_layout(&self, layout: Layout) -> Self {
        Self {
            layout,
            direction: self.direction,
            spacing: self.spacing,
            boxes: self.boxes.clone(),
            groups: self.groups.clone(),
            edges: self.edges.clone(),
        }
    }
}

/// Runs one arrangement synchronously, for callers that are not napi: the same JSON the napi
/// export answers with (`{"ok": Arrangement}` or `{"error": message}`).
pub fn arrange_json(script: &str) -> String {
    let Some(input) = parse_input(script) else {
        return "{\"error\":\"invalid script\"}".to_owned();
    };
    match arrange(&input) {
        Ok(output) => json_to_string(&object(vec![("ok", output)])),
        Err(message) => json_to_string(&object(vec![(
            "error",
            Json::Str(message.encode_utf16().collect()),
        )])),
    }
}

/// Runs one arrangement from a `{"input": ArrangeInput}` script.
pub async fn run_arrange_boxes_script(script: String) -> Result<String, String> {
    Ok(arrange_json(&script))
}

fn arrange(input: &Input) -> Result<Json, String> {
    match input.layout {
        Layout::Compact => {
            let spread = layout_result(&input.with_layout(Layout::Spread))?;
            let compacted = placed_at(input, &spread);
            let compacted_result = layout_result(&compacted.with_layout(Layout::Compact))?;
            Ok(encode(&collect(&compacted_result, &compacted)))
        }
        Layout::Radial | Layout::Network => {
            let placed_result = layout_result(input)?;
            let placed = placed_at(input, &placed_result);
            let spread = layout_result(&placed.with_layout(Layout::Spread))?;
            Ok(encode(&collect(&spread, &placed)))
        }
        _ => {
            let result = layout_result(input)?;
            Ok(encode(&collect(&result, input)))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Script and graph input

fn parse_input(script: &str) -> Option<Input> {
    let parsed = js_json::parse(&utf16(script))?;
    let value = parsed.get("input")?;
    let input = Input {
        layout: Layout::parse(&string_of(value.get("layout")?)?)?,
        direction: match value.get("direction") {
            None => None,
            Some(value) => Some(Direction::parse(&string_of(value)?)?),
        },
        spacing: match value.get("spacing") {
            None => None,
            Some(value) => Some(number_of(value)?),
        },
        boxes: array_of(value.get("boxes")?)?
            .iter()
            .map(box_of)
            .collect::<Option<Vec<_>>>()?,
        groups: array_of(value.get("groups")?)?
            .iter()
            .map(member_of)
            .collect::<Option<Vec<_>>>()?,
        edges: array_of(value.get("edges")?)?
            .iter()
            .map(edge_of)
            .collect::<Option<Vec<_>>>()?,
    };
    // ELK keys its graph by id; a repeated id makes it throw a Java identity error naming its
    // internal `$H` counters, which JSON cannot reproduce. Reject as the TS driver does.
    let members: HashSet<&str> = input
        .boxes
        .iter()
        .map(|box_member| box_member.member.id.as_str())
        .chain(input.groups.iter().map(|group| group.id.as_str()))
        .collect();
    if members.len() != input.boxes.len() + input.groups.len() {
        return None;
    }
    let edges: HashSet<&str> = input.edges.iter().map(|edge| edge.id.as_str()).collect();
    if edges.len() != input.edges.len() {
        return None;
    }
    Some(input)
}

fn member_of(value: &Json) -> Option<Member> {
    Some(Member {
        id: string_of(value.get("id")?)?,
        group: match value.get("group") {
            None => None,
            Some(group) => Some(string_of(group)?),
        },
        position: match value.get("position") {
            None => None,
            Some(position) => Some(vector_of(position)?),
        },
    })
}

fn box_of(value: &Json) -> Option<BoxMember> {
    Some(BoxMember {
        member: member_of(value)?,
        size: Size {
            width: number_of(value.get("width")?)?,
            height: number_of(value.get("height")?)?,
        },
    })
}

fn edge_of(value: &Json) -> Option<Edge> {
    Some(Edge {
        id: string_of(value.get("id")?)?,
        from: string_of(value.get("from")?)?,
        to: string_of(value.get("to")?)?,
        label: match value.get("label") {
            None => None,
            Some(label) => Some(Size {
                width: number_of(label.get("width")?)?,
                height: number_of(label.get("height")?)?,
            }),
        },
    })
}

fn vector_of(value: &Json) -> Option<Vector> {
    Some(Vector {
        x: number_of(value.get("x")?)?,
        y: number_of(value.get("y")?)?,
    })
}

// ---------------------------------------------------------------------------------------------
// The ELK graph the TS builds

#[derive(Clone)]
struct ElkPort {
    id: String,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    side: Side,
}

#[derive(Clone)]
struct ElkEdge {
    id: String,
    sources: Vec<String>,
    targets: Vec<String>,
    label: Option<Size>,
}

#[derive(Clone, Default)]
struct ElkNode {
    id: String,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    options: Vec<(&'static str, String)>,
    /// `None` on a box, which is a leaf ELK must not read as a container.
    children: Option<Vec<ElkNode>>,
    /// `None` on a box, as above.
    edges: Option<Vec<ElkEdge>>,
    /// Always present on a group and a box, absent on the root.
    ports: Option<Vec<ElkPort>>,
}

fn port_id(box_id: &str, side: Side) -> String {
    format!("{box_id}\u{0}{}", side_name(side))
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Top => "TOP",
        Side::Right => "RIGHT",
        Side::Bottom => "BOTTOM",
        Side::Left => "LEFT",
    }
}

/// A port on the middle of each side a box's edges use, fixed there.
fn box_ports(box_id: &str, size: Size, sides: [Side; 2]) -> Vec<ElkPort> {
    sides
        .iter()
        .map(|&side| {
            let at = match side {
                Side::Top => Vector {
                    x: size.width / 2.0,
                    y: 0.0,
                },
                Side::Right => Vector {
                    x: size.width,
                    y: size.height / 2.0,
                },
                Side::Bottom => Vector {
                    x: size.width / 2.0,
                    y: size.height,
                },
                Side::Left => Vector {
                    x: 0.0,
                    y: size.height / 2.0,
                },
            };
            ElkPort {
                id: port_id(box_id, side),
                x: Some(at.x),
                y: Some(at.y),
                width: Some(0.0),
                height: Some(0.0),
                side,
            }
        })
        .collect()
}

/// Each box's place in the input: a box's own, a group's that of its first member.
fn input_order(input: &Input) -> HashMap<String, usize> {
    let mut order: HashMap<String, usize> = HashMap::new();
    let group_of: HashMap<&str, Option<&str>> = input
        .groups
        .iter()
        .map(|group| (group.id.as_str(), group.group.as_deref()))
        .collect();
    for (index, box_member) in input.boxes.iter().enumerate() {
        order.insert(box_member.member.id.clone(), index);
        let mut group = box_member.member.group.as_deref();
        let mut seen: HashSet<&str> = HashSet::new();
        while let Some(current) = group {
            if !seen.insert(current) {
                break;
            }
            order.entry(current.to_owned()).or_insert(index);
            group = group_of.get(current).copied().flatten();
        }
    }
    order
}

fn ordered_members(input: &Input) -> Vec<&Member> {
    let order = input_order(input);
    let mut members: Vec<&Member> = input
        .groups
        .iter()
        .chain(input.boxes.iter().map(|box_member| &box_member.member))
        .collect();
    members.sort_by_key(|member| order.get(&member.id).copied().unwrap_or(0));
    members
}

/// The edges of a spanning forest of the boxes and groups, breadth first from those no edge
/// enters, in the input's order, then from the first still unreached.
fn tree_edges(input: &Input) -> HashSet<String> {
    let members = ordered_members(input);
    let group_of: HashMap<&str, Option<&str>> = members
        .iter()
        .map(|member| (member.id.as_str(), member.group.as_deref()))
        .collect();
    let edges: Vec<&Edge> = input
        .edges
        .iter()
        .filter(|edge| {
            edge.from != edge.to
                && group_of.contains_key(edge.from.as_str())
                && group_of.contains_key(edge.to.as_str())
                && group_of.get(edge.from.as_str()) == group_of.get(edge.to.as_str())
        })
        .collect();
    let mut outgoing: HashMap<&str, Vec<&Edge>> = HashMap::new();
    for edge in &edges {
        outgoing.entry(edge.from.as_str()).or_default().push(edge);
    }
    let entered: HashSet<&str> = edges.iter().map(|edge| edge.to.as_str()).collect();
    let starts: Vec<&Member> = members
        .iter()
        .copied()
        .filter(|member| !entered.contains(member.id.as_str()))
        .chain(
            members
                .iter()
                .copied()
                .filter(|member| entered.contains(member.id.as_str())),
        )
        .collect();
    let mut reached: HashSet<String> = HashSet::new();
    let mut tree: HashSet<String> = HashSet::new();
    for start in starts {
        if reached.contains(&start.id) {
            continue;
        }
        reached.insert(start.id.clone());
        let mut queue: VecDeque<String> = VecDeque::new();
        queue.push_back(start.id.clone());
        while let Some(at) = queue.pop_front() {
            let Some(edges) = outgoing.get(at.as_str()) else {
                continue;
            };
            for edge in edges {
                if reached.contains(&edge.to) {
                    continue;
                }
                reached.insert(edge.to.clone());
                tree.insert(edge.id.clone());
                queue.push_back(edge.to.clone());
            }
        }
    }
    tree
}

fn laid_out_edges<'a>(input: &'a Input, tree: &HashSet<String>) -> Vec<&'a Edge> {
    if input.layout != Layout::Tree && input.layout != Layout::Radial {
        return input.edges.iter().collect();
    }
    input
        .edges
        .iter()
        .filter(|edge| tree.contains(&edge.id))
        .collect()
}

/// The layout options of the root and of each group, for the input's layout.
fn layout_options(input: &Input) -> Vec<(&'static str, String)> {
    let spacing = input.spacing.unwrap_or(SPACING);
    let direction = input.direction().elk();
    let mut options = vec![
        ("elk.spacing.nodeNode", js_json::number_to_string(spacing)),
        (
            "elk.spacing.componentComponent",
            js_json::number_to_string(spacing),
        ),
        (
            "elk.padding",
            format!(
                "[top={},left={},bottom={},right={}]",
                js_json::number_to_string(GROUP_TITLE),
                js_json::number_to_string(GROUP_PADDING),
                js_json::number_to_string(GROUP_PADDING),
                js_json::number_to_string(GROUP_PADDING)
            ),
        ),
    ];
    if let Some(algorithm) = input.layout.algorithm() {
        options.push(("elk.algorithm", algorithm.to_owned()));
    }
    match input.layout {
        Layout::Flow => {
            options.extend([
                ("elk.direction", direction.to_owned()),
                ("elk.hierarchyHandling", "INCLUDE_CHILDREN".to_owned()),
                ("elk.edgeRouting", "ORTHOGONAL".to_owned()),
                (
                    "elk.layered.spacing.nodeNodeBetweenLayers",
                    js_json::number_to_string(spacing * 1.5),
                ),
                ("elk.spacing.edgeNode", "20".to_owned()),
                ("elk.spacing.edgeEdge", "12".to_owned()),
                ("elk.layered.spacing.edgeNodeBetweenLayers", "20".to_owned()),
                (
                    "elk.layered.cycleBreaking.strategy",
                    "DEPTH_FIRST".to_owned(),
                ),
                (
                    "elk.layered.considerModelOrder.strategy",
                    "NODES_AND_EDGES".to_owned(),
                ),
                ("elk.edgeLabels.placement", "CENTER".to_owned()),
            ]);
        }
        Layout::Tree => {
            options.extend([
                ("elk.direction", direction.to_owned()),
                (
                    "elk.mrtree.spacing.nodeNode",
                    js_json::number_to_string(spacing),
                ),
            ]);
        }
        Layout::Network => {
            options.push((
                "elk.stress.desiredEdgeLength",
                js_json::number_to_string(spacing * 4.0),
            ));
        }
        _ => {}
    }
    options
}

fn with_options(
    base: &[(&'static str, String)],
    extra: &[(&'static str, &'static str)],
) -> Vec<(&'static str, String)> {
    let mut options = base.to_vec();
    options.extend(extra.iter().map(|(key, value)| (*key, (*value).to_owned())));
    options
}

/// The graph ELK lays `input` out from: nodes collected first, then wired into the tree the TS
/// builds in input order, then the edges.
fn elk_hierarchy(input: &Input, tree: &HashSet<String>) -> ElkNode {
    let flow = input.layout == Layout::Flow;
    let (out_side, in_side) = input.direction().flow_sides();
    let options = layout_options(input);
    let group_ids: HashSet<&str> = input.groups.iter().map(|group| group.id.as_str()).collect();
    let member_ids: HashSet<&str> = input
        .groups
        .iter()
        .map(|group| group.id.as_str())
        .chain(
            input
                .boxes
                .iter()
                .map(|box_member| box_member.member.id.as_str()),
        )
        .collect();
    let mut nodes: HashMap<String, ElkNode> = HashMap::new();
    for group in &input.groups {
        let (x, y) = match group.position {
            Some(position) => (Some(position.x), Some(position.y)),
            None => (None, None),
        };
        nodes.insert(
            group.id.clone(),
            ElkNode {
                id: group.id.clone(),
                x,
                y,
                width: None,
                height: None,
                options: if flow {
                    with_options(&options, &[("elk.portConstraints", "FIXED_SIDE")])
                } else {
                    options.clone()
                },
                children: Some(Vec::new()),
                edges: Some(Vec::new()),
                ports: Some(if flow {
                    [out_side, in_side]
                        .iter()
                        .map(|&side| ElkPort {
                            id: port_id(&group.id, side),
                            x: None,
                            y: None,
                            width: None,
                            height: None,
                            side,
                        })
                        .collect()
                } else {
                    Vec::new()
                }),
            },
        );
    }
    for box_member in &input.boxes {
        let (x, y) = match box_member.member.position {
            Some(position) => (Some(position.x), Some(position.y)),
            None => (None, None),
        };
        nodes.insert(
            box_member.member.id.clone(),
            ElkNode {
                id: box_member.member.id.clone(),
                x,
                y,
                width: Some(box_member.size.width),
                height: Some(box_member.size.height),
                options: if flow {
                    vec![("elk.portConstraints", "FIXED_POS".to_owned())]
                } else {
                    Vec::new()
                },
                children: None,
                edges: None,
                ports: Some(if flow {
                    box_ports(&box_member.member.id, box_member.size, [out_side, in_side])
                } else {
                    Vec::new()
                }),
            },
        );
    }
    // Children in the input's order, each under the group it names when that group exists.
    let mut order: HashMap<Option<String>, Vec<String>> = HashMap::new();
    for member in ordered_members(input) {
        let parent = member
            .group
            .as_deref()
            .filter(|group| group_ids.contains(group))
            .map(ToOwned::to_owned);
        order.entry(parent).or_default().push(member.id.clone());
    }
    let mut root = ElkNode {
        id: "\u{0}root".to_owned(),
        x: None,
        y: None,
        width: None,
        height: None,
        options: with_options(
            &options,
            &[
                ("elk.json.shapeCoords", "ROOT"),
                ("elk.json.edgeCoords", "ROOT"),
            ],
        ),
        children: Some(Vec::new()),
        edges: Some(Vec::new()),
        ports: None,
    };
    let mut built: HashMap<String, ElkNode> = HashMap::new();
    attach_children(&mut root, None, &mut nodes, &mut order, &mut built);
    // Edges stay on their container, which for a non-flow layout is the group both ends share.
    let mut edges_by_parent: HashMap<Option<String>, Vec<ElkEdge>> = HashMap::new();
    for edge in laid_out_edges(input, tree) {
        if !member_ids.contains(edge.from.as_str()) || !member_ids.contains(edge.to.as_str()) {
            continue;
        }
        if flow {
            root.edges
                .get_or_insert_with(Vec::new)
                .push(flow_edge(edge, out_side, in_side));
            continue;
        }
        let from_group = member_group(input, &edge.from);
        if from_group != member_group(input, &edge.to) {
            continue;
        }
        let parent = from_group
            .filter(|group| group_ids.contains(group))
            .map(ToOwned::to_owned);
        edges_by_parent
            .entry(parent)
            .or_default()
            .push(plain_edge(edge));
    }
    attach_edges(&mut root, None, &mut edges_by_parent);
    root
}

fn flow_edge(edge: &Edge, out_side: Side, in_side: Side) -> ElkEdge {
    ElkEdge {
        id: edge.id.clone(),
        sources: vec![port_id(&edge.from, out_side)],
        targets: vec![port_id(&edge.to, in_side)],
        label: edge.label,
    }
}

fn member_group<'a>(input: &'a Input, id: &str) -> Option<&'a str> {
    input
        .groups
        .iter()
        .map(|group| (&group.id, group.group.as_deref()))
        .chain(
            input
                .boxes
                .iter()
                .map(|box_member| (&box_member.member.id, box_member.member.group.as_deref())),
        )
        .find(|(member, _)| member.as_str() == id)
        .and_then(|(_, group)| group)
}

fn attach_children(
    node: &mut ElkNode,
    id: Option<&str>,
    nodes: &mut HashMap<String, ElkNode>,
    order: &mut HashMap<Option<String>, Vec<String>>,
    built: &mut HashMap<String, ElkNode>,
) {
    let children = order.remove(&id.map(ToOwned::to_owned)).unwrap_or_default();
    for child_id in children {
        // A repeated id pushes the same node again, as the TS's `container(...).children?.push`
        // does with the one object its map holds; ELK then rejects the duplicate.
        if let Some(done) = built.get(&child_id) {
            if let Some(list) = node.children.as_mut() {
                list.push(done.clone());
            }
            continue;
        }
        let Some(mut child) = nodes.remove(&child_id) else {
            continue;
        };
        attach_children(&mut child, Some(&child_id), nodes, order, built);
        built.insert(child_id.clone(), child.clone());
        if let Some(list) = node.children.as_mut() {
            list.push(child);
        }
    }
}

fn attach_edges(
    node: &mut ElkNode,
    id: Option<&str>,
    edges: &mut HashMap<Option<String>, Vec<ElkEdge>>,
) {
    if let Some(list) = edges.remove(&id.map(ToOwned::to_owned))
        && let Some(target) = node.edges.as_mut()
    {
        target.extend(list);
    }
    if let Some(children) = node.children.as_mut() {
        for child in children {
            let child_id = child.id.clone();
            attach_edges(child, Some(&child_id), edges);
        }
    }
}

fn plain_edge(edge: &Edge) -> ElkEdge {
    ElkEdge {
        id: edge.id.clone(),
        sources: vec![edge.from.clone()],
        targets: vec![edge.to.clone()],
        label: None,
    }
}

fn separate_centres(container: &mut ElkNode) {
    let mut repeats: HashMap<(u64, u64), usize> = HashMap::new();
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
    if let Some(children) = container.children.as_mut() {
        for node in children {
            separate_centres(node);
            let x = node.x.unwrap_or(0.0) + node.width.unwrap_or(0.0) / 2.0;
            let y = node.y.unwrap_or(0.0) + node.height.unwrap_or(0.0) / 2.0;
            let key = (canonical_bits(x), canonical_bits(y));
            let repeat = {
                let count = repeats.entry(key).or_insert(0);
                let repeat = *count;
                *count += 1;
                repeat
            };
            if repeat == 0 {
                continue;
            }
            let distance = NUDGE * (repeat as f64).sqrt();
            let angle = repeat as f64 * golden;
            node.x = Some(node.x.unwrap_or(0.0) + distance * ferrigura_jsmath::node::cos(angle));
            node.y = Some(node.y.unwrap_or(0.0) + distance * ferrigura_jsmath::node::sin(angle));
        }
    }
}

/// `-0` and `0` print and read the same in JS, so they share a centre key.
fn canonical_bits(value: f64) -> u64 {
    if value == 0.0 { 0 } else { value.to_bits() }
}

/// The graph ELK lays `input` out from.
fn elk_graph(input: &Input) -> ElkNode {
    let tree = tree_edges(input);
    let mut root = elk_hierarchy(input, &tree);
    if input.layout == Layout::Spread || input.layout == Layout::Compact {
        separate_centres(&mut root);
    }
    root
}

fn encode_elk_node(node: &ElkNode, out: &mut Vec<(Vec<u16>, Json)>) {
    out.push((utf16("id"), text(&node.id)));
    if let Some(x) = node.x {
        out.push((utf16("x"), Json::Num(x)));
    }
    if let Some(y) = node.y {
        out.push((utf16("y"), Json::Num(y)));
    }
    if let Some(width) = node.width {
        out.push((utf16("width"), Json::Num(width)));
    }
    if let Some(height) = node.height {
        out.push((utf16("height"), Json::Num(height)));
    }
    out.push((
        utf16("layoutOptions"),
        object(
            node.options
                .iter()
                .map(|(key, value)| (*key, text(value)))
                .collect(),
        ),
    ));
    if let Some(ports) = &node.ports {
        out.push((
            utf16("ports"),
            Json::Arr(ports.iter().map(encode_elk_port).collect()),
        ));
    }
    if let Some(children) = &node.children {
        out.push((
            utf16("children"),
            Json::Arr(children.iter().map(encode_elk_node_json).collect()),
        ));
    }
    if let Some(edges) = &node.edges {
        out.push((
            utf16("edges"),
            Json::Arr(edges.iter().map(encode_elk_edge).collect()),
        ));
    }
}

fn encode_elk_node_json(node: &ElkNode) -> Json {
    let mut entries = Vec::new();
    encode_elk_node(node, &mut entries);
    Json::Obj(entries)
}

fn encode_elk_port(port: &ElkPort) -> Json {
    let mut entries = vec![("id", text(&port.id))];
    if let Some(x) = port.x {
        entries.push(("x", Json::Num(x)));
    }
    if let Some(y) = port.y {
        entries.push(("y", Json::Num(y)));
    }
    if let Some(width) = port.width {
        entries.push(("width", Json::Num(width)));
    }
    if let Some(height) = port.height {
        entries.push(("height", Json::Num(height)));
    }
    entries.push((
        "layoutOptions",
        object(vec![("elk.port.side", text(port.side.elk()))]),
    ));
    object(entries)
}

fn encode_elk_edge(edge: &ElkEdge) -> Json {
    object(vec![
        ("id", text(&edge.id)),
        (
            "sources",
            Json::Arr(edge.sources.iter().map(|source| text(source)).collect()),
        ),
        (
            "targets",
            Json::Arr(edge.targets.iter().map(|target| text(target)).collect()),
        ),
        (
            "labels",
            Json::Arr(match edge.label {
                Some(label) => vec![object(vec![
                    ("text", text(&edge.id)),
                    ("width", Json::Num(label.width)),
                    ("height", Json::Num(label.height)),
                ])],
                None => Vec::new(),
            }),
        ),
    ])
}

// ---------------------------------------------------------------------------------------------
// The layout result and what it arranged

struct OutSection {
    start: Vector,
    bends: Vec<Vector>,
    end: Vector,
}

struct OutEdge {
    id: String,
    sections: Vec<OutSection>,
}

struct OutNode {
    id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    children: Vec<OutNode>,
    edges: Vec<OutEdge>,
}

fn out_node(value: &Json) -> Option<OutNode> {
    Some(OutNode {
        id: string_of(value.get("id")?)?,
        x: number_or_zero(value.get("x")),
        y: number_or_zero(value.get("y")),
        width: number_or_zero(value.get("width")),
        height: number_or_zero(value.get("height")),
        children: match value.get("children") {
            Some(Json::Arr(children)) => children.iter().filter_map(out_node).collect(),
            _ => Vec::new(),
        },
        edges: match value.get("edges") {
            Some(Json::Arr(edges)) => edges.iter().filter_map(out_edge).collect(),
            _ => Vec::new(),
        },
    })
}

fn out_edge(value: &Json) -> Option<OutEdge> {
    let id = string_of(value.get("id")?)?;
    let sections = match value.get("sections") {
        Some(Json::Arr(sections)) => sections.iter().filter_map(out_section).collect(),
        _ => Vec::new(),
    };
    Some(OutEdge { id, sections })
}

fn out_section(value: &Json) -> Option<OutSection> {
    Some(OutSection {
        start: engine_vector(value.get("startPoint")?)?,
        bends: match value.get("bendPoints") {
            Some(Json::Arr(points)) => points
                .iter()
                .map(engine_vector)
                .collect::<Option<Vec<_>>>()?,
            _ => Vec::new(),
        },
        end: engine_vector(value.get("endPoint")?)?,
    })
}

fn engine_vector(value: &Json) -> Option<Vector> {
    Some(Vector {
        x: engine_number(value.get("x")?)?,
        y: engine_number(value.get("y")?)?,
    })
}

fn number_or_zero(value: Option<&Json>) -> f64 {
    value.and_then(engine_number).unwrap_or(0.0)
}

/// A number from the engine, where the harness marks non-finite values as `{"$number":"NaN"}`.
fn engine_number(value: &Json) -> Option<f64> {
    match value {
        Json::Num(number) => Some(*number),
        Json::Obj(_) => match string_of(value.get("$number")?)?.as_str() {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        },
        _ => None,
    }
}

struct Arrangement {
    boxes: OrderedMap,
    groups: OrderedMap,
    edges: OrderedEdges,
}

#[derive(Default)]
struct OrderedMap {
    entries: Vec<(String, Rect)>,
    index: HashMap<String, usize>,
}

impl OrderedMap {
    fn insert(&mut self, id: String, rect: Rect) {
        match self.index.get(&id) {
            Some(&at) => self.entries[at].1 = rect,
            None => {
                self.index.insert(id.clone(), self.entries.len());
                self.entries.push((id, rect));
            }
        }
    }

    fn get(&self, id: &str) -> Option<Rect> {
        self.index.get(id).map(|&at| self.entries[at].1)
    }

    fn contains(&self, id: &str) -> bool {
        self.index.contains_key(id)
    }
}

struct Route {
    start_side: Side,
    end_side: Side,
    points: Vec<Vector>,
}

#[derive(Default)]
struct OrderedEdges {
    entries: Vec<(String, Route)>,
    index: HashMap<String, usize>,
}

impl OrderedEdges {
    fn insert(&mut self, id: String, route: Route) {
        match self.index.get(&id) {
            Some(&at) => self.entries[at].1 = route,
            None => {
                self.index.insert(id.clone(), self.entries.len());
                self.entries.push((id, route));
            }
        }
    }
}

fn rect_of(node: &OutNode) -> Rect {
    Rect {
        x: node.x,
        y: node.y,
        width: node.width,
        height: node.height,
    }
}

fn collect(result: &OutNode, input: &Input) -> Arrangement {
    let group_ids: HashSet<&str> = input.groups.iter().map(|group| group.id.as_str()).collect();
    let mut arrangement = Arrangement {
        boxes: OrderedMap::default(),
        groups: OrderedMap::default(),
        edges: OrderedEdges::default(),
    };
    walk_result(result, &group_ids, &mut arrangement);
    if input.layout == Layout::Tree {
        let (start_side, end_side) = input.direction().flow_sides();
        let tree = tree_edges(input);
        for edge in &input.edges {
            if tree.contains(&edge.id)
                && arrangement.boxes.contains(&edge.from)
                && arrangement.boxes.contains(&edge.to)
            {
                arrangement.edges.insert(
                    edge.id.clone(),
                    Route {
                        start_side,
                        end_side,
                        points: Vec::new(),
                    },
                );
            }
        }
        return arrangement;
    }
    if input.layout != Layout::Flow {
        return arrangement;
    }
    let mut ends: HashMap<&str, &Edge> = HashMap::new();
    for edge in &input.edges {
        ends.insert(edge.id.as_str(), edge);
    }
    let mut edges = Vec::new();
    edges_of(result, &mut edges);
    for edge in edges {
        let Some(ended) = ends.get(edge.id.as_str()) else {
            continue;
        };
        let Some(from) = arrangement
            .boxes
            .get(&ended.from)
            .or_else(|| arrangement.groups.get(&ended.from))
        else {
            continue;
        };
        let Some(to) = arrangement
            .boxes
            .get(&ended.to)
            .or_else(|| arrangement.groups.get(&ended.to))
        else {
            continue;
        };
        let points: Vec<Vector> = edge
            .sections
            .iter()
            .flat_map(|section| {
                std::iter::once(section.start)
                    .chain(section.bends.iter().copied())
                    .chain(std::iter::once(section.end))
            })
            .collect();
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            continue;
        };
        arrangement.edges.insert(
            edge.id.clone(),
            Route {
                start_side: side_of(*first, from),
                end_side: side_of(*last, to),
                points,
            },
        );
    }
    arrangement
}

fn walk_result(node: &OutNode, group_ids: &HashSet<&str>, arrangement: &mut Arrangement) {
    for child in &node.children {
        if group_ids.contains(child.id.as_str()) {
            arrangement.groups.insert(child.id.clone(), rect_of(child));
        } else {
            arrangement.boxes.insert(child.id.clone(), rect_of(child));
        }
        walk_result(child, group_ids, arrangement);
    }
}

fn edges_of<'a>(node: &'a OutNode, out: &mut Vec<&'a OutEdge>) {
    out.extend(node.edges.iter());
    for child in &node.children {
        edges_of(child, out);
    }
}

fn side_of(point: Vector, rect: Rect) -> Side {
    let distances = [
        (Side::Top, (point.y - rect.y).abs()),
        (Side::Right, (point.x - (rect.x + rect.width)).abs()),
        (Side::Bottom, (point.y - (rect.y + rect.height)).abs()),
        (Side::Left, (point.x - rect.x).abs()),
    ];
    distances
        .iter()
        .copied()
        .reduce(|best, entry| if entry.1 < best.1 { entry } else { best })
        .map(|(side, _)| side)
        .unwrap_or(Side::Top)
}

/// The input again, each box and group where `result` put it, for a second pass to start from.
fn placed_at(input: &Input, result: &OutNode) -> Input {
    let mut positions: HashMap<String, Vector> = HashMap::new();
    walk_positions(result, &mut positions);
    let at = |member: &Member| Member {
        id: member.id.clone(),
        group: member.group.clone(),
        position: positions.get(&member.id).copied().or(member.position),
    };
    Input {
        layout: input.layout,
        direction: input.direction,
        spacing: input.spacing,
        boxes: input
            .boxes
            .iter()
            .map(|box_member| BoxMember {
                member: at(&box_member.member),
                size: box_member.size,
            })
            .collect(),
        groups: input.groups.iter().map(at).collect(),
        edges: input.edges.clone(),
    }
}

fn walk_positions(node: &OutNode, positions: &mut HashMap<String, Vector>) {
    for child in &node.children {
        positions.insert(
            child.id.clone(),
            Vector {
                x: child.x,
                y: child.y,
            },
        );
        walk_positions(child, positions);
    }
}

// ---------------------------------------------------------------------------------------------
// JSON output

fn encode(arrangement: &Arrangement) -> Json {
    object(vec![
        (
            "boxes",
            Json::Arr(
                arrangement
                    .boxes
                    .entries
                    .iter()
                    .map(|(id, rect)| pair(id, rect_json(*rect)))
                    .collect(),
            ),
        ),
        (
            "groups",
            Json::Arr(
                arrangement
                    .groups
                    .entries
                    .iter()
                    .map(|(id, rect)| pair(id, rect_json(*rect)))
                    .collect(),
            ),
        ),
        (
            "edges",
            Json::Arr(
                arrangement
                    .edges
                    .entries
                    .iter()
                    .map(|(id, route)| pair(id, route_json(route)))
                    .collect(),
            ),
        ),
    ])
}

fn rect_json(rect: Rect) -> Json {
    object(vec![
        ("x", Json::Num(rect.x)),
        ("y", Json::Num(rect.y)),
        ("width", Json::Num(rect.width)),
        ("height", Json::Num(rect.height)),
    ])
}

fn route_json(route: &Route) -> Json {
    object(vec![
        ("startSide", text(side_name(route.start_side))),
        ("endSide", text(side_name(route.end_side))),
        (
            "points",
            Json::Arr(
                route
                    .points
                    .iter()
                    .map(|point| object(vec![("x", Json::Num(point.x)), ("y", Json::Num(point.y))]))
                    .collect(),
            ),
        ),
    ])
}

fn pair(id: &str, value: Json) -> Json {
    Json::Arr(vec![text(id), value])
}

fn object(entries: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        entries
            .into_iter()
            .map(|(key, value)| (utf16(key), value))
            .collect(),
    )
}

fn text(value: &str) -> Json {
    Json::Str(utf16(value))
}

fn utf16(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

fn json_to_string(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}

// ---------------------------------------------------------------------------------------------
// QuickJS

thread_local! {
    static SANDBOX: RefCell<Option<Sandbox>> = const { RefCell::new(None) };
}

fn layout_result(input: &Input) -> Result<OutNode, String> {
    let graph = elk_graph(input);
    let text = json_to_string(&encode_elk_node_json(&graph));
    let response = with_sandbox(|sandbox| sandbox.elk_layout(&text, Some(LAYOUT_TIME)))
        .map_err(|error| error.to_string())?;
    let parsed =
        js_json::parse(&utf16(&response)).ok_or_else(|| "invalid engine reply".to_owned())?;
    if let Some(error) = parsed.get("error") {
        return Err(v8_message(
            &string_of(error).unwrap_or_else(|| "layout failed".to_owned()),
        ));
    }
    out_node(
        parsed
            .get("ok")
            .ok_or_else(|| "invalid engine reply".to_owned())?,
    )
    .ok_or_else(|| "invalid engine reply".to_owned())
}

/// V8 phrases a property read on `undefined`/`null` as “Cannot read properties of …”; QuickJS
/// says “cannot read property …”. The driver returns the message, so give V8's wording.
fn v8_message(message: &str) -> String {
    let Some(rest) = message.strip_prefix("cannot read property ") else {
        return message.to_owned();
    };
    let Some((property, of)) = rest.split_once(" of ") else {
        return message.to_owned();
    };
    format!("Cannot read properties of {of} (reading {property})")
}

fn with_sandbox<T>(
    run: impl FnOnce(&Sandbox) -> Result<T, SandboxError>,
) -> Result<T, SandboxError> {
    SANDBOX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(Sandbox::new(Limits::default())?);
        }
        match slot.as_ref() {
            Some(sandbox) => run(sandbox),
            None => Err(SandboxError::Engine("sandbox did not start".to_owned())),
        }
    })
}

// ---------------------------------------------------------------------------------------------
// JSON input helpers

fn string_of(value: &Json) -> Option<String> {
    match value {
        Json::Str(units) => String::from_utf16(units).ok(),
        _ => None,
    }
}

fn number_of(value: &Json) -> Option<f64> {
    match value {
        Json::Num(number) => Some(*number),
        _ => None,
    }
}

fn array_of(value: &Json) -> Option<&Vec<Json>> {
    match value {
        Json::Arr(items) => Some(items),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_break_ties_by_top_then_right_then_bottom_then_left() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        // A point equidistant from top and left reports TOP, as the TS reduce does.
        assert_eq!(side_of(Vector { x: 0.0, y: 0.0 }, rect), Side::Top);
        assert_eq!(side_of(Vector { x: 110.0, y: 50.0 }, rect), Side::Right);
        assert_eq!(side_of(Vector { x: 50.0, y: 110.0 }, rect), Side::Bottom);
        assert_eq!(side_of(Vector { x: -10.0, y: 50.0 }, rect), Side::Left);
    }

    #[test]
    fn separate_centres_moves_repeats_apart() {
        let mut root = ElkNode {
            id: "root".to_owned(),
            children: Some(
                (0..3)
                    .map(|index| ElkNode {
                        id: format!("n{index}"),
                        x: Some(10.0),
                        y: Some(20.0),
                        width: Some(40.0),
                        height: Some(20.0),
                        ..ElkNode::default()
                    })
                    .collect(),
            ),
            ..ElkNode::default()
        };
        separate_centres(&mut root);
        let children = root.children.as_ref().expect("children");
        let first = &children[0];
        assert_eq!((first.x, first.y), (Some(10.0), Some(20.0)));
        for child in &children[1..] {
            assert_ne!((child.x, child.y), (Some(10.0), Some(20.0)));
        }
    }
}
