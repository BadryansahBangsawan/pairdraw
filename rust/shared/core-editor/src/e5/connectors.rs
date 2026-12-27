//! `editor/connectors/{attach,draw,style}.ts` and `layout.ts`' `routeUnroutedConnectors`: drawing
//! a connector, dragging an end of one, and the commands that restyle them.

use ferrigura_jsmath::node::hypot;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    Color, ConnectorEndpoint, ConnectorLineType, ConnectorMagnet, Field, JsString, NodeField,
    NodePatch, SceneNode, Slot, Stroke, StrokeCap, Vector, decode_node_patch,
};
use sg_script::encode::enc_num;

use super::align::{js_max, js_min};
use super::figjam::fig_color;
use crate::layout::num;
use crate::{Editor, R, kind, node_id};

const OUTLINE_OUTSIDE: f64 = 8.0;
const CENTRE_REACH: f64 = 24.0;
const OUTLINE_INSIDE: f64 = 12.0;
const MIDPOINT_SNAP: f64 = 16.0;

/// `CONNECTOR_STROKE_WEIGHT`, `CONNECTOR_THICK_STROKE_WEIGHT`.
const STROKE_WEIGHT: f64 = 4.0;
const THICK_STROKE_WEIGHT: f64 = 8.0;

/// The keys held while an end is dropped (`AttachModifiers`).
#[derive(Clone, Copy, Debug, Default)]
pub struct AttachModifiers {
    pub pin: bool,
    pub centre: bool,
}

/// A connector being drawn (`ConnectorDraft`).
#[derive(Clone, Debug)]
pub struct ConnectorDraft {
    start: ConnectorEndpoint,
    connector_id: Option<JsString>,
    previous: Vec<JsString>,
    clicked: bool,
}

/// An end of a connector being dragged (`drag` in `createConnectorEndpointActions`).
#[derive(Clone, Debug)]
pub struct EndpointDrag {
    connector_id: JsString,
    end: bool,
    joined: Option<JsString>,
}

/// es-toolkit `minBy`: the first entry whose value is NaN, else the first smallest below
/// Infinity, else the first entry.
fn min_by<'a>(items: &[(&'a str, f64)]) -> Option<&'a str> {
    let mut best = items.first()?.0;
    let mut least = f64::INFINITY;
    for &(name, value) in items {
        if value.is_nan() {
            return Some(name);
        }
        if value < least {
            least = value;
            best = name;
        }
    }
    Some(best)
}

fn outline_distance(b: &Bounds, (px, py): (f64, f64)) -> f64 {
    let dx = js_max(b.x - px, px - (b.x + b.width));
    let dy = js_max(b.y - py, py - (b.y + b.height));
    if dx <= 0.0 && dy <= 0.0 {
        return js_max(dx, dy);
    }
    hypot(js_max(dx, 0.0), js_max(dy, 0.0))
}

fn section_magnet(b: &Bounds, (px, py): (f64, f64), zoom: f64, distance: f64) -> &'static str {
    let cx = b.x + b.width / 2.0;
    let cy = b.y + b.height / 2.0;
    let points = [
        ("TOP", cx, b.y),
        ("RIGHT", b.x + b.width, cy),
        ("BOTTOM", cx, b.y + b.height),
        ("LEFT", b.x, cy),
        ("AUTO", cx, cy),
    ];
    let candidates = points.map(|(magnet, x, y)| (magnet, hypot(x - px, y - py)));
    if distance >= -OUTLINE_INSIDE / zoom {
        let near: Vec<(&str, f64)> = candidates
            .iter()
            .copied()
            .filter(|&(magnet, d)| magnet != "AUTO" && d <= MIDPOINT_SNAP / zoom)
            .collect();
        return min_by(&near).unwrap_or("AUTO_HORIZONTAL");
    }
    if candidates[4].1 > MIDPOINT_SNAP / zoom {
        return "ABSOLUTE";
    }
    let mut best = candidates[0];
    for candidate in &candidates[1..4] {
        if candidate.1 < best.1 {
            best = *candidate;
        }
    }
    best.0
}

/// `magnetAt(box, point, zoom, pins)` (attach.ts:86).
fn magnet_at(b: &Bounds, point: (f64, f64), zoom: f64, pins: bool) -> Option<&'static str> {
    let distance = outline_distance(b, point);
    if distance > OUTLINE_OUTSIDE / zoom {
        return None;
    }
    if !pins {
        let centre = (b.x + b.width / 2.0, b.y + b.height / 2.0);
        if distance <= 0.0 && hypot(point.0 - centre.0, point.1 - centre.1) < CENTRE_REACH {
            return Some("AUTO");
        }
        let depths = [
            ("TOP", point.1 - b.y),
            ("RIGHT", b.x + b.width - point.0),
            ("BOTTOM", b.y + b.height - point.1),
            ("LEFT", point.0 - b.x),
        ];
        return Some(min_by(&depths).unwrap_or("AUTO"));
    }
    Some(section_magnet(b, point, zoom, distance))
}

fn magnet(name: &str) -> ConnectorMagnet {
    ConnectorMagnet::from_units(&name.encode_utf16().collect::<Vec<_>>())
        .unwrap_or(ConnectorMagnet::Auto)
}

fn pass_through(kind: &str) -> bool {
    matches!(
        kind,
        "SECTION" | "GROUP" | "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
    )
}

fn attachable(node: &SceneNode) -> bool {
    node.visible.value().copied().unwrap_or(false)
        && !node.locked.value().copied().unwrap_or(false)
        && kind(node) != "CONNECTOR"
}

struct TargetSearch<'a> {
    page: &'a JsString,
    point: (f64, f64),
    zoom: f64,
    exclude: Option<&'a JsString>,
    around: &'a [JsString],
}

/// `targetIn(graph, parentId, search)`: the topmost layer an end may attach to, looking into
/// containers.
fn target_in(
    g: &Graph,
    parent: &JsString,
    search: &TargetSearch<'_>,
) -> Option<(JsString, &'static str)> {
    let children = g.get_children(parent);
    for id in children.iter().rev() {
        let Some(node) = g.node(id) else { continue };
        if !attachable(node) || search.exclude == Some(id) {
            continue;
        }
        let b = g.axis_aligned_bounds_in_parent(&[node], search.page);
        let m = magnet_at(&b, search.point, search.zoom, kind(node) == "SECTION");
        let clips = node.clips_content.value().copied().unwrap_or(false);
        if pass_through(kind(node)) && (m.is_some() || !clips) {
            if let Some(inner) = target_in(g, id, search) {
                return Some(inner);
            }
            if kind(node) == "GROUP" || search.around.contains(id) {
                continue;
            }
        }
        let Some(m) = m else { continue };
        return Some((id.clone(), m));
    }
    None
}

/// `containersOf(graph, nodeId)`: the layers it sits in, below its page.
fn containers_of(g: &Graph, id: Option<&JsString>) -> Vec<JsString> {
    let mut containers = Vec::new();
    let parent = id
        .and_then(|id| g.node(id))
        .and_then(crate::truthy_parent)
        .cloned();
    let Some(parent) = parent else {
        return containers;
    };
    let _ = g.closest(&parent, &mut |_, n| {
        if kind(n) == "CANVAS" {
            return Ok(true);
        }
        containers.push(node_id(n));
        Ok(false)
    });
    containers
}

/// A free end (`freeEndpoint`).
fn free_endpoint(x: f64, y: f64) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet: ConnectorMagnet::None,
        node_id: None,
        position: Vector { x, y },
    }
}

/// A bound end (`boundEndpoint`).
fn bound_endpoint(id: &JsString, m: ConnectorMagnet) -> ConnectorEndpoint {
    ConnectorEndpoint {
        magnet: m,
        node_id: Some(id.clone()),
        position: Vector { x: 0.0, y: 0.0 },
    }
}

/// `clamp(x, 0, max)` of es-toolkit: `Math.min(Math.max(x, 0), max)`.
fn clamp(x: f64, max: f64) -> f64 {
    js_min(js_max(x, 0.0), max)
}

/// What an end lands on (`connectorAttachment`).
#[derive(Clone, Debug)]
pub(crate) struct Attachment {
    pub endpoint: ConnectorEndpoint,
    /// The layer and magnet the canvas outlines (`ConnectorTarget`).
    pub target: Option<(JsString, String)>,
}

/// `connectorAttachment(graph, pageId, point, options)` (attach.ts:213).
fn connector_attachment(
    g: &Graph,
    page: &JsString,
    point: (f64, f64),
    zoom: f64,
    straight: bool,
    connector: Option<&JsString>,
    mods: AttachModifiers,
) -> Attachment {
    let around = containers_of(g, connector);
    let hit = target_in(
        g,
        page,
        &TargetSearch {
            page,
            point,
            zoom,
            exclude: connector,
            around: &around,
        },
    );
    let Some((id, hit_magnet)) = hit else {
        return Attachment {
            endpoint: free_endpoint(point.0, point.1),
            target: None,
        };
    };
    let dropped = if straight || mods.centre {
        "CENTER"
    } else if mods.pin {
        "NONE"
    } else {
        hit_magnet
    };
    if dropped != "ABSOLUTE" && dropped != "NONE" {
        return Attachment {
            endpoint: bound_endpoint(&id, magnet(dropped)),
            target: Some((id, dropped.to_owned())),
        };
    }
    let position = match g.node(&id) {
        Some(node) => {
            let to_layer = scene_graph::matrix::invert(&g.world_matrix_of(node))
                .unwrap_or(scene_graph::matrix::IDENTITY);
            let (x, y) = scene_graph::matrix::map_point(&to_layer, point.0, point.1);
            Vector {
                x: clamp(x, num(&node.width)),
                y: clamp(y, num(&node.height)),
            }
        }
        None => Vector {
            x: point.0,
            y: point.1,
        },
    };
    Attachment {
        endpoint: ConnectorEndpoint {
            magnet: magnet(dropped),
            node_id: Some(id.clone()),
            position,
        },
        target: Some((id, dropped.to_owned())),
    }
}

fn endpoint_patch(end: bool, endpoint: &ConnectorEndpoint) -> NodePatch {
    NodePatch(vec![if end {
        NodeField::Connectorend(Slot::Value(Some(endpoint.clone())))
    } else {
        NodeField::Connectorstart(Slot::Value(Some(endpoint.clone())))
    }])
}

/// A connector's sublayer ids, when it has its three.
fn sublayers(
    g: &Graph,
    id: &JsString,
) -> Option<scene_graph::scene::connectors::ConnectorSublayers> {
    g.connector_sublayers(g.node(id)?)
}

/// `routeUnroutedConnectors(graph, rootId)` (layout.ts:126): routes each connector in the tree
/// that has no route yet.
pub fn route_unrouted_connectors(g: &mut Graph, root: &JsString) -> R<()> {
    // Most documents have none, and a list of all their layers is long.
    if root == g.root_id() && !g.nodes().any(|node| kind(node) == "CONNECTOR") {
        return Ok(());
    }
    let ids: Vec<JsString> = g
        .flatten_tree(Some(root), 0.0)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        let Some(node) = g.node(&id) else { continue };
        if kind(node) != "CONNECTOR" {
            continue;
        }
        let Some(parts) = g.connector_sublayers(node) else {
            continue;
        };
        let routed = g.node(&parts.line).is_some_and(
            |line| matches!(&line.vector_network, Field::Value(Some(n)) if !n.vertices.is_empty()),
        );
        if g.node(&parts.line).is_none() || routed {
            continue;
        }
        crate::e9::size_auto_resizing_text(g, &id, false)?;
        g.layout_connector(&id, false, false)?;
    }
    Ok(())
}

/// `layoutAuthoredNodes`' last step: each connector under `root` laid out.
pub fn layout_authored_connectors(g: &mut Graph, root: &JsString) -> R<()> {
    let ids: Vec<JsString> = g
        .flatten_tree(Some(root), 0.0)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if g.node(&id).map(kind) == Some("CONNECTOR") {
            g.layout_connector(&id, false, false)?;
        }
    }
    Ok(())
}

/// `connectorStroke()`: the stroke a connector's line starts with.
fn default_stroke() -> R<Stroke> {
    let grey = enc_num(117.0 / 255.0);
    let patch = decode_node_patch(&format!(
        r#"{{"strokes":[{{"type":"SOLID","color":{{"r":{grey},"g":{grey},"b":{grey},"a":1}},"opacity":1,"visible":true,"weight":4,"align":"CENTER","cap":"ROUND","join":"ROUND"}}]}}"#
    ))?;
    match patch.0.into_iter().next() {
        Some(NodeField::Strokes(Slot::Value(mut strokes))) if strokes.len() == 1 => {
            Ok(strokes.remove(0))
        }
        _ => Err("Error: connector stroke".to_owned()),
    }
}

/// `connectorDash(weight)`.
fn connector_dash(weight: f64) -> Vec<f64> {
    if weight >= THICK_STROKE_WEIGHT {
        vec![40.0, 24.0]
    } else {
        vec![16.0, 10.0]
    }
}

/// What `restyleLine` changes of a line's style (`Partial<ConnectorLineStyle>`).
#[derive(Clone, Copy, Debug, Default)]
struct LineStyle {
    color: Option<[f64; 4]>,
    weight: Option<f64>,
    dashed: Option<bool>,
}

/// `connectorLineStyleFields(line, style)` (sublayers.ts:48).
fn line_style_fields(line: &SceneNode, style: LineStyle) -> R<NodePatch> {
    let first = line
        .strokes
        .value()
        .and_then(|s| s.first().cloned())
        .map_or_else(default_stroke, Ok)?;
    let current_dashes = first.dash_pattern.value().map_or(0, Vec::len);
    let current_color = [first.color.r, first.color.g, first.color.b, first.color.a];
    let color = style.color.unwrap_or(current_color);
    let weight = style.weight.unwrap_or(first.weight);
    let dashed = style.dashed.unwrap_or(current_dashes > 0);
    let restyled = style.weight.is_some() || style.dashed.is_some();
    let kept = match first.dash_pattern.value() {
        Some(d) if !d.is_empty() => d.clone(),
        _ => connector_dash(weight),
    };
    let dash_pattern = if dashed {
        if restyled {
            connector_dash(weight)
        } else {
            kept
        }
    } else {
        Vec::new()
    };
    let mut stroke = first;
    stroke.color = Color {
        r: color[0],
        g: color[1],
        b: color[2],
        a: color[3],
    };
    stroke.weight = weight;
    stroke.dash_pattern = Field::Value(dash_pattern.clone());
    Ok(NodePatch(vec![
        NodeField::Strokes(Slot::Value(vec![stroke])),
        NodeField::Strokeweight(Slot::Value(weight)),
        NodeField::Dashpattern(Slot::Value(dash_pattern)),
    ]))
}

impl Editor {
    fn zoom(&self) -> f64 {
        self.view.place.zoom
    }

    fn attach_at(
        &self,
        g: &Graph,
        x: f64,
        y: f64,
        straight: bool,
        connector: Option<&JsString>,
        mods: AttachModifiers,
    ) -> Attachment {
        connector_attachment(
            g,
            &self.state.current_page_id,
            (x, y),
            self.zoom(),
            straight,
            connector,
            mods,
        )
    }

    /// `state.connectorTarget`: the layer and magnet a connector end would attach to.
    pub fn connector_target(&self) -> Option<(JsString, String)> {
        self.e5.connector_target.clone()
    }

    fn set_connector_target(&mut self, target: Option<(JsString, String)>) {
        self.e5.connector_target = target;
        self.request_repaint();
    }

    // --- draw.ts ----------------------------------------------------------------------------

    /// `connectorHover(x, y, modifiers)`.
    pub fn connector_hover(
        &mut self,
        g: &mut Graph,
        x: f64,
        y: f64,
        mods: AttachModifiers,
    ) -> R<()> {
        if self.e5.draft.as_ref().is_some_and(|d| d.clicked) {
            return self.connector_drag(g, x, y, mods);
        }
        let target = self.attach_at(g, x, y, false, None, mods).target;
        self.set_connector_target(target);
        Ok(())
    }

    /// `connectorBegin(x, y, modifiers)`.
    pub fn connector_begin(&mut self, g: &Graph, x: f64, y: f64, mods: AttachModifiers) {
        if self.e5.draft.is_some() {
            return;
        }
        let start = self.attach_at(g, x, y, false, None, mods).endpoint;
        self.e5.draft = Some(ConnectorDraft {
            start,
            connector_id: None,
            previous: self.state.selected_ids.clone(),
            clicked: false,
        });
    }

    /// `connectorDrag(x, y, modifiers)`.
    pub fn connector_drag(
        &mut self,
        g: &mut Graph,
        x: f64,
        y: f64,
        mods: AttachModifiers,
    ) -> R<()> {
        let Some(draft) = self.e5.draft.clone() else {
            return Ok(());
        };
        let attached = self.attach_at(g, x, y, false, draft.connector_id.as_ref(), mods);
        self.set_connector_target(attached.target);
        let endpoint = attached.endpoint;
        match &draft.connector_id {
            None => {
                let page = self.state.current_page_id.clone();
                let id = g.create_connector(
                    &page,
                    draft.start.clone(),
                    endpoint,
                    None,
                    Some(StrokeCap::None),
                    Some(StrokeCap::ArrowLines),
                    None,
                    NodePatch::default(),
                )?;
                if let Some(d) = self.e5.draft.as_mut() {
                    d.connector_id = Some(id.clone());
                }
                self.run_layout_for_node(g, &id)?;
                self.set_selected_ids(Vec::new());
            }
            Some(id) => {
                g.update_node(id, endpoint_patch(true, &endpoint))?;
                if g.node(id).is_some() {
                    g.layout_connector(id, false, false)?;
                }
            }
        }
        self.request_render();
        Ok(())
    }

    /// `connectorRelease(x, y, moved, modifiers)`.
    pub fn connector_release(
        &mut self,
        g: &mut Graph,
        x: f64,
        y: f64,
        moved: bool,
        mods: AttachModifiers,
    ) -> R<()> {
        let Some(draft) = self.e5.draft.clone() else {
            return Ok(());
        };
        if draft.connector_id.is_none() && !moved && !draft.clicked {
            if let Some(d) = self.e5.draft.as_mut() {
                d.clicked = true;
            }
            return Ok(());
        }
        self.connector_drag(g, x, y, mods)?;
        let Some(done) = self.e5.draft.take() else {
            return Ok(());
        };
        self.set_connector_target(None);
        let Some(id) = done.connector_id else {
            return Ok(());
        };
        if g.node(&id).is_none() {
            return Ok(());
        }
        self.push_created_subtrees_undo(
            g,
            "Create connector",
            std::slice::from_ref(&id),
            done.previous,
        );
        self.set_selected_ids(Vec::new());
        self.request_render();
        Ok(())
    }

    /// The connector being drawn, once the drag made one.
    pub fn drawn_connector(&self) -> Option<&JsString> {
        self.e5.draft.as_ref()?.connector_id.as_ref()
    }

    /// `connectorCancel()`.
    pub fn connector_cancel(&mut self, g: &mut Graph) -> R<()> {
        let current = self.e5.draft.take();
        self.set_connector_target(None);
        if let Some(draft) = current
            && let Some(id) = draft.connector_id
        {
            g.delete_node(&id)?;
            self.set_selected_ids(draft.previous);
        }
        self.request_render();
        Ok(())
    }

    // --- endpoint drags ---------------------------------------------------------------------

    /// `connectorEndpointBegin(connectorId, end)`.
    pub fn connector_endpoint_begin(&mut self, g: &mut Graph, id: &JsString, end: bool) -> R<()> {
        self.connector_endpoint_cancel(g)?;
        let joined = g.node(id).and_then(|n| {
            let endpoint = if end {
                n.connector_end.value()
            } else {
                n.connector_start.value()
            };
            endpoint
                .and_then(Option::as_ref)
                .and_then(|e| e.node_id.clone())
        });
        self.e5.endpoint = Some(EndpointDrag {
            connector_id: id.clone(),
            end,
            joined,
        });
        self.begin_node_preview(g, JsString::from("Move connector end"))
    }

    /// `connectorEndpointDrag(x, y, modifiers)`.
    pub fn connector_endpoint_drag(
        &mut self,
        g: &mut Graph,
        x: f64,
        y: f64,
        mods: AttachModifiers,
    ) -> R<()> {
        let Some(drag) = self.e5.endpoint.clone() else {
            return Ok(());
        };
        let Some(connector) = g.node(&drag.connector_id).cloned() else {
            return Ok(());
        };
        let straight = connector
            .connector_line_type
            .value()
            .is_some_and(|t| *t == ConnectorLineType::Straight);
        let attached = self.attach_at(g, x, y, straight, Some(&drag.connector_id), mods);
        self.e5.connector_target = attached.target;
        self.preview_update(
            g,
            &drag.connector_id,
            endpoint_patch(drag.end, &attached.endpoint),
        )
    }

    /// `connectorEndpointCommit()`.
    pub fn connector_endpoint_commit(&mut self, g: &mut Graph) -> R<()> {
        let current = self.e5.endpoint.take();
        self.e5.connector_target = None;
        let connector = current
            .as_ref()
            .and_then(|c| g.node(&c.connector_id))
            .cloned();
        let node_of = |n: &SceneNode, end: bool| {
            let endpoint = if end {
                n.connector_end.value()
            } else {
                n.connector_start.value()
            };
            endpoint
                .and_then(Option::as_ref)
                .and_then(|e| e.node_id.clone())
        };
        if let (Some(current), Some(connector)) = (&current, &connector) {
            let dropped = node_of(connector, current.end);
            if let Some(dropped) = dropped
                && Some(&dropped) != current.joined.as_ref()
                && Some(&dropped) == node_of(connector, !current.end).as_ref()
            {
                // FigJam deletes a connector whose end is dropped on the layer its other end
                // joins; the delete is its own undo step.
                self.cancel_preview(g)?;
                let id = connector.id.value().cloned().unwrap_or_default();
                self.delete_nodes(g, &[id], None)?;
                self.request_render();
                return Ok(());
            }
        }
        if current.is_some() {
            self.commit_preview(g)?;
        }
        self.request_render();
        Ok(())
    }

    /// `connectorEndpointCancel()`.
    pub fn connector_endpoint_cancel(&mut self, g: &mut Graph) -> R<()> {
        self.e5.connector_target = None;
        if self.e5.endpoint.take().is_some() {
            self.cancel_preview(g)?;
        }
        self.request_render();
        Ok(())
    }

    // --- style.ts ---------------------------------------------------------------------------

    /// `edit(label, ids, change)` of the style actions: one subtree step with each connector
    /// routed again inside it.
    fn edit_connectors(
        &mut self,
        g: &mut Graph,
        label: &str,
        ids: &[JsString],
        mut change: impl FnMut(&mut Self, &mut Graph, &JsString) -> R<()>,
    ) -> R<()> {
        let connectors: Vec<JsString> = ids
            .iter()
            .filter(|id| g.node(id).map(kind) == Some("CONNECTOR"))
            .cloned()
            .collect();
        if connectors.is_empty() {
            return Ok(());
        }
        let roots = connectors.clone();
        self.record_subtree_edit(g, label, &roots, |e, g| {
            for id in &connectors {
                change(e, g, id)?;
                g.layout_connector(id, false, false)?;
            }
            Ok(())
        })?;
        self.request_render();
        Ok(())
    }

    /// `setConnectorLineType(ids, lineType)`.
    pub fn set_connector_line_type(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        line_type: ConnectorLineType,
    ) -> R<()> {
        self.edit_connectors(g, "Change connector line", ids, |e, g, id| {
            let Some(connector) = g.node(id).cloned() else {
                return Ok(());
            };
            let mut fields = vec![NodeField::Connectorlinetype(Slot::Value(line_type))];
            if line_type == ConnectorLineType::Straight {
                let straight = |end: &Field<Option<ConnectorEndpoint>>| {
                    let value = end.value().cloned().flatten();
                    match value {
                        Some(mut endpoint)
                            if endpoint.node_id.is_some()
                                && endpoint.magnet != ConnectorMagnet::None =>
                        {
                            endpoint.magnet = ConnectorMagnet::Center;
                            Some(endpoint)
                        }
                        other => other,
                    }
                };
                fields.push(NodeField::Connectorstart(Slot::Value(straight(
                    &connector.connector_start,
                ))));
                fields.push(NodeField::Connectorend(Slot::Value(straight(
                    &connector.connector_end,
                ))));
            }
            e.update_node(g, id, &NodePatch(fields))
        })
    }

    /// `setConnectorCap(ids, end, cap)`.
    pub fn set_connector_cap(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        end: bool,
        cap: StrokeCap,
    ) -> R<()> {
        let label = if end {
            "Change end point"
        } else {
            "Change start point"
        };
        self.edit_connectors(g, label, ids, |e, g, id| {
            let field = if end {
                NodeField::Connectorendcap(Slot::Value(cap))
            } else {
                NodeField::Connectorstartcap(Slot::Value(cap))
            };
            e.update_node(g, id, &NodePatch(vec![field]))
        })
    }

    fn restyle_line(
        &mut self,
        g: &mut Graph,
        label: &str,
        ids: &[JsString],
        style: LineStyle,
    ) -> R<()> {
        self.edit_connectors(g, label, ids, |e, g, id| {
            let Some(parts) = sublayers(g, id) else {
                return Ok(());
            };
            let Some(line) = g.node(&parts.line).cloned() else {
                return Ok(());
            };
            let fields = line_style_fields(&line, style)?;
            e.update_node(g, &parts.line, &fields)
        })
    }

    /// `setConnectorColor(ids, name)`.
    pub fn set_connector_color(&mut self, g: &mut Graph, ids: &[JsString], name: &str) -> R<()> {
        let color = fig_color(name)?;
        self.restyle_line(
            g,
            "Change connector color",
            ids,
            LineStyle {
                color: Some(color),
                ..LineStyle::default()
            },
        )
    }

    /// `setConnectorThick(ids, thick)`.
    pub fn set_connector_thick(&mut self, g: &mut Graph, ids: &[JsString], thick: bool) -> R<()> {
        self.restyle_line(
            g,
            "Change connector weight",
            ids,
            LineStyle {
                weight: Some(if thick {
                    THICK_STROKE_WEIGHT
                } else {
                    STROKE_WEIGHT
                }),
                ..LineStyle::default()
            },
        )
    }

    /// `setConnectorDashed(ids, dashed)`.
    pub fn set_connector_dashed(&mut self, g: &mut Graph, ids: &[JsString], dashed: bool) -> R<()> {
        let label = if dashed {
            "Dash connector"
        } else {
            "Draw connector solid"
        };
        self.restyle_line(
            g,
            label,
            ids,
            LineStyle {
                dashed: Some(dashed),
                ..LineStyle::default()
            },
        )
    }
}

/// A connector's two ends.
pub type EndPair = (Option<ConnectorEndpoint>, Option<ConnectorEndpoint>);

/// What a move carried a connector's ends from and to.
#[derive(Clone, Debug)]
pub struct CarriedEnds {
    id: JsString,
    before: EndPair,
    after: EndPair,
}

fn ends_of(node: &SceneNode) -> EndPair {
    (
        node.connector_start.value().cloned().flatten(),
        node.connector_end.value().cloned().flatten(),
    )
}

fn ends_patch(ends: &EndPair) -> NodePatch {
    NodePatch(vec![
        NodeField::Connectorstart(Slot::Value(ends.0.clone())),
        NodeField::Connectorend(Slot::Value(ends.1.clone())),
    ])
}

/// `connectorRouteEnds(graph, connector)` (sublayers.ts:166): where the line draws its ends, in
/// the connector's parent's axes.
fn route_ends(g: &Graph, connector: &SceneNode) -> Option<(Vector, Vector)> {
    let (start, end) = g.connector_route_ends(connector)?;
    let at = |p: scene_graph::scene::connectors::Pt| Vector { x: p.x, y: p.y };
    Some((at(start), at(end)))
}

impl Editor {
    /// `changed(id, changes, committed)` of `createConnectorRouting`, for a connector the edit moved:
    /// its free ends travel with it (`carryFreeEnds`, routing.ts:106). The route itself is laid
    /// out again in a microtask that never runs inside a script.
    pub(crate) fn carry_moved_connector(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<()> {
        const ROUTE_FIELDS: [&str; 8] = [
            "connectorStart",
            "connectorEnd",
            "connectorLineType",
            "connectorStartCap",
            "connectorEndCap",
            "connectorControlPoints",
            "connectorCurveHandles",
            "connectorLabelPosition",
        ];
        let Some(connector) = g.node(id).cloned() else {
            return Ok(());
        };
        let finite = |name: &str| {
            changes.has(name)
                && match changes.field(name) {
                    Some(NodeField::X(Slot::Value(v))) | Some(NodeField::Y(Slot::Value(v))) => {
                        v.is_finite()
                    }
                    _ => true,
                }
        };
        let moved = finite("x") || finite("y");
        let flags = g.flags();
        if kind(&connector) != "CONNECTOR"
            || !moved
            || ROUTE_FIELDS.iter().any(|f| changes.has(f))
            || flags.imported_state
            || flags.layout
        {
            return Ok(());
        }
        self.carry_free_ends(g, id, true)
    }

    /// `carryFreeEnds(connector, committed)` (routing.ts:145). A layer of another kind has none.
    pub fn carry_free_ends(&mut self, g: &mut Graph, id: &JsString, committed: bool) -> R<()> {
        // Undo and redo put the ends back with the step that recorded them.
        if self.undo.is_replaying() {
            return Ok(());
        }
        let Some(connector) = g.node(id).filter(|n| kind(n) == "CONNECTOR").cloned() else {
            return Ok(());
        };
        let Some((start, end)) = route_ends(g, &connector) else {
            return Ok(());
        };
        let carried = |endpoint: &Option<ConnectorEndpoint>, at: Vector| match endpoint {
            Some(e) if e.node_id.is_none() => Some(free_endpoint(at.x, at.y)),
            other => other.clone(),
        };
        let before = ends_of(&connector);
        let after = (carried(&before.0, start), carried(&before.1, end));
        if after == before {
            return Ok(());
        }
        if !self.e5.unrecorded.iter().any(|(i, _)| i == id) {
            self.e5.unrecorded.push((id.clone(), before));
        }
        if committed {
            g.with_layout_mutations(|g| g.update_node(id, ends_patch(&after)))?;
        } else {
            g.update_node_preview(id, ends_patch(&after))?;
        }
        Ok(())
    }

    /// `recordCarriedEnds()` (routing.ts:131): the ends carried since the last step join the step
    /// just recorded.
    pub(crate) fn record_carried_ends(&mut self, g: &Graph, fresh: bool) {
        let pending = std::mem::take(&mut self.e5.unrecorded);
        if !fresh {
            return;
        }
        let moves: Vec<CarriedEnds> = pending
            .into_iter()
            .filter_map(|(id, before)| {
                let after = ends_of(g.node(&id)?);
                (before != after).then_some(CarriedEnds { id, before, after })
            })
            .collect();
        if moves.is_empty() {
            return;
        }
        let moves = std::rc::Rc::new(moves);
        let label = JsString::from("Move connector");
        let entry = self.undo.entry(
            label,
            Program::Run(crate::Act::E5(super::Act::Ends(moves.clone(), true))),
            Program::Run(crate::Act::E5(super::Act::Ends(moves, false))),
            None,
        );
        self.undo.extend_last_step(entry);
    }

    /// A step's carried ends written again.
    pub(super) fn run_carried_ends(g: &mut Graph, moves: &[CarriedEnds], redo: bool) -> R<()> {
        for m in moves {
            g.update_node(&m.id, ends_patch(if redo { &m.after } else { &m.before }))?;
        }
        Ok(())
    }
}
