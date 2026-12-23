//! `editor/gradient-edit.ts`: which gradient paint the canvas edits and where its handles sit.
//! Only the interface sets `state.gradientEdit`, so the parity driver sets it directly.

use ferrigura_jsmath::node::{cos, hypot, sin};
use scene_graph::matrix::{IDENTITY, Mat3, map_point, multiply, scaled};
use scene_graph::scene::Graph;
use scene_graph::types::{Field, GradientStop, JsString, Matrix, SceneNode};
use sg_gradient::{GradientTransform, apply_gradient_transform, invert_gradient_transform};
use sg_script::encode::{UNDEFINED, enc_js, enc_num, enc_str};

use crate::layout::num;
use crate::{Editor, node_id};

/// The paint list a gradient edit reads: `GradientEdit.paint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintList {
    Fills,
    Strokes,
}

impl PaintList {
    fn name(self) -> &'static str {
        match self {
            Self::Fills => "fills",
            Self::Strokes => "strokes",
        }
    }
}

/// `GradientEdit`: the gradient paint being edited and its selected stop.
#[derive(Clone, Debug)]
pub struct GradientEdit {
    pub node: JsString,
    pub paint: PaintList,
    pub index: f64,
    pub stop: f64,
}

impl GradientEdit {
    /// The edit as `encode` writes it.
    pub fn encode(&self) -> String {
        format!(
            r#"{{"nodeId":{},"paint":{},"index":{},"stop":{}}}"#,
            enc_js(&self.node),
            enc_str(self.paint.name()),
            enc_num(self.index),
            enc_num(self.stop)
        )
    }
}

/// The edited gradient: its layer, paint type, transform and stops.
pub struct Edited<'a> {
    pub node: &'a SceneNode,
    pub kind: &'static str,
    pub transform: GradientTransform,
    pub stops: &'a [GradientStop],
}

/// `isGradientFill(type)`.
fn gradient_kind(name: &str) -> Option<&'static str> {
    [
        "GRADIENT_LINEAR",
        "GRADIENT_RADIAL",
        "GRADIENT_ANGULAR",
        "GRADIENT_DIAMOND",
    ]
    .into_iter()
    .find(|k| *k == name)
}

fn matrix_fields(m: &Matrix) -> GradientTransform {
    [m.m00, m.m01, m.m02, m.m10, m.m11, m.m12]
}

/// `editedGradient(graph, edit)`: the layer and paint, if the paint is still a gradient.
pub fn edited_gradient<'a>(g: &'a Graph, edit: Option<&GradientEdit>) -> Option<Edited<'a>> {
    let edit = edit?;
    let node = g.node(&edit.node)?;
    // `node[paint][index]` is an array element only for a whole index in range (`-0` reads 0).
    let at = |len: usize| -> Option<usize> {
        (edit.index.fract() == 0.0 && edit.index >= 0.0 && edit.index < len as f64)
            .then_some(edit.index as usize)
    };
    let (type_name, transform, stops) = match edit.paint {
        PaintList::Fills => {
            let fills = node.fills.value()?;
            let paint = fills.get(at(fills.len())?)?;
            (
                paint.type_.as_str(),
                paint.gradient_transform.value(),
                paint.gradient_stops.value(),
            )
        }
        PaintList::Strokes => {
            let strokes = node.strokes.value()?;
            let paint = strokes.get(at(strokes.len())?)?;
            (
                paint.type_.as_str(),
                paint.gradient_transform.value(),
                paint.gradient_stops.value(),
            )
        }
    };
    let kind = gradient_kind(type_name)?;
    let transform = matrix_fields(transform?);
    Some(Edited {
        node,
        kind,
        transform,
        stops: stops.map_or(&[], Vec::as_slice),
    })
}

/// `{ x, y }` as `encode` writes a vector.
fn pt((x, y): (f64, f64)) -> String {
    format!(r#"{{"x":{},"y":{}}}"#, enc_num(x), enc_num(y))
}

/// A point of gradient space in a `width` x `height` layer (`point` in gradient.ts).
fn layer_point(to_layer: GradientTransform, w: f64, h: f64, x: f64, y: f64) -> (f64, f64) {
    let (ux, uy) = apply_gradient_transform(to_layer, (x, y));
    (ux * w, uy * h)
}

type Handles = ((f64, f64), (f64, f64), (f64, f64), Option<(f64, f64)>);

/// `gradientHandles(type, t, width, height)`: start, end, center and the second axis.
pub fn handles(kind: &str, t: GradientTransform, w: f64, h: f64) -> Handles {
    let to_layer = invert_gradient_transform(t);
    if kind == "GRADIENT_LINEAR" {
        let start = layer_point(to_layer, w, h, 0.0, 0.5);
        let end = layer_point(to_layer, w, h, 1.0, 0.5);
        let center = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
        return (start, end, center, None);
    }
    let center = layer_point(to_layer, w, h, 0.5, 0.5);
    let end = layer_point(to_layer, w, h, 1.0, 0.5);
    (
        center,
        end,
        center,
        Some(layer_point(to_layer, w, h, 0.5, 1.0)),
    )
}

/// `gradientStopPoint(type, t, width, height, position)`.
pub fn stop_point(kind: &str, t: GradientTransform, w: f64, h: f64, position: f64) -> (f64, f64) {
    if kind == "GRADIENT_ANGULAR" {
        let angle = position * 2.0 * std::f64::consts::PI;
        let to_layer = invert_gradient_transform(t);
        let (x, y) = (0.5 + 0.5 * cos(angle), 0.5 + 0.5 * sin(angle));
        return layer_point(to_layer, w, h, x, y);
    }
    let (start, end, _, _) = handles(kind, t, w, h);
    (
        start.0 + (end.0 - start.0) * position,
        start.1 + (end.1 - start.1) * position,
    )
}

/// `GRADIENT_HANDLE.stopGap` and `stopSize` (gradient.ts:186).
pub const STOP_GAP: f64 = 5.5;
pub const STOP_SIZE: f64 = 24.0;

/// `Math.hypot(x, y) || 1`.
fn length_or_one(x: f64, y: f64) -> f64 {
    let length = hypot(x, y);
    if length == 0.0 || length.is_nan() {
        1.0
    } else {
        length
    }
}

/// `createSceneGeometry(graph, preview).screenMatrix(node, viewport)`: the viewport's pan and
/// zoom over the node's world matrix, with the previewed layer turned to the preview's angle.
pub fn screen_matrix(
    g: &Graph,
    node: &SceneNode,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> Mat3 {
    let projected = |n: &SceneNode| -> SceneNode {
        let mut copy = n.clone();
        if let Some((id, angle)) = preview
            && node_id(n) == *id
        {
            copy.rotation = Field::Value(angle);
        }
        copy
    };
    let mut chain = Vec::new();
    let mut current = Some(projected(node));
    while let Some(n) = current {
        if chain
            .iter()
            .any(|seen: &SceneNode| node_id(seen) == node_id(&n))
        {
            break;
        }
        let parent = match &n.parent_id {
            Field::Value(Some(id)) if !id.0.is_empty() => g.node(id).map(projected),
            _ => None,
        };
        chain.push(n);
        current = parent;
    }
    let world = chain.iter().rev().fold(IDENTITY, |m, n| {
        multiply(&m, &scene_graph::scene::coordinate::node_local_matrix(n))
    });
    let (pan_x, pan_y, zoom) = viewport;
    let view = multiply(
        &[1.0, 0.0, pan_x, 0.0, 1.0, pan_y, 0.0, 0.0, 1.0],
        &scaled(zoom, zoom, 0.0, 0.0),
    );
    multiply(&view, &world)
}

/// `editedGradientLayout(graph, edit, viewport, preview)` as `encode` writes it: where the
/// handles of the edited gradient sit on screen, or `null`.
pub fn edited_gradient_layout(
    g: &Graph,
    edit: Option<&GradientEdit>,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> String {
    let Some(edited) = edited_gradient(g, edit) else {
        return "null".to_owned();
    };
    let (kind, t) = (edited.kind, edited.transform);
    let (width, height) = (num(&edited.node.width), num(&edited.node.height));
    let matrix = screen_matrix(g, edited.node, viewport, preview);
    let to_screen = |(x, y): (f64, f64)| map_point(&matrix, x, y);
    let local = handles(kind, t, width, height);
    let start = to_screen(local.0);
    let end = to_screen(local.1);
    let center = to_screen(local.2);
    let radius_y = local.3.map(to_screen);
    let offset = STOP_GAP + STOP_SIZE / 2.0;
    let along = (end.0 - start.0, end.1 - start.1);
    let length = length_or_one(along.0, along.1);
    // Above a left-to-right line: the left-hand normal of its direction.
    let above = (along.1 / length, -along.0 / length);
    let stops = edited
        .stops
        .iter()
        .enumerate()
        .map(|(index, stop)| {
            let anchor = to_screen(stop_point(kind, t, width, height, stop.position));
            let mut outward = above;
            if kind == "GRADIENT_ANGULAR" {
                let (dx, dy) = (anchor.0 - center.0, anchor.1 - center.1);
                let distance = length_or_one(dx, dy);
                outward = (dx / distance, dy / distance);
            }
            format!(
                r#"{{"index":{index},"anchor":{},"center":{},"pointing":{}}}"#,
                pt(anchor),
                pt((anchor.0 + outward.0 * offset, anchor.1 + outward.1 * offset)),
                pt((-outward.0, -outward.1))
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let dot = |handle: &str, point: (f64, f64)| {
        format!(r#"{{"handle":{},"point":{}}}"#, enc_str(handle), pt(point))
    };
    if kind == "GRADIENT_LINEAR" {
        return format!(
            r#"{{"type":{},"dots":[{},{}],"line":{{"from":{},"to":{}}},"stops":[{stops}]}}"#,
            enc_str(kind),
            dot("start", start),
            dot("end", end),
            pt(start),
            pt(end)
        );
    }
    let mut dots = vec![dot("center", center), dot("radius-x", end)];
    if let Some(r) = radius_y {
        dots.push(dot("radius-y", r));
    }
    let ellipse = match radius_y {
        Some(r) if kind == "GRADIENT_ANGULAR" => format!(
            r#"{{"center":{},"radiusX":{},"radiusY":{}}}"#,
            pt(center),
            pt(end),
            pt(r)
        ),
        _ => UNDEFINED.to_owned(),
    };
    format!(
        r#"{{"type":{},"dots":[{}],"line":{{"from":{},"to":{}}},"ellipse":{ellipse},"stops":[{stops}]}}"#,
        enc_str(kind),
        dots.join(","),
        pt(center),
        pt(end)
    )
}

impl Editor {
    /// The open gradient edit (`state.gradientEdit`).
    pub fn gradient_edit_state(&self) -> Option<&GradientEdit> {
        self.e5.gradient_edit.as_ref()
    }

    /// Sets the open gradient edit (`state.gradientEdit`).
    pub fn set_gradient_edit_state(&mut self, edit: Option<GradientEdit>) {
        self.e5.gradient_edit = edit;
    }

    /// Advances the selected stop of the open gradient edit.
    pub fn set_gradient_edit_stop(&mut self, stop: f64) {
        if let Some(edit) = self.e5.gradient_edit.as_mut() {
            edit.stop = stop;
        }
    }

    /// `editedGradient` on the editor's `gradientEdit`, as the driver reads it.
    pub fn edited_gradient_json(&self, g: &Graph) -> String {
        let Some(e) = edited_gradient(g, self.e5.gradient_edit.as_ref()) else {
            return "null".to_owned();
        };
        let [m00, m01, m02, m10, m11, m12] = e.transform;
        let stops = e
            .stops
            .iter()
            .map(|s| enc_num(s.position))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            r#"{{"id":{},"type":{},"transform":{{"m00":{},"m01":{},"m02":{},"m10":{},"m11":{},"m12":{}}},"stops":[{stops}]}}"#,
            enc_js(&node_id(e.node)),
            enc_str(e.kind),
            enc_num(m00),
            enc_num(m01),
            enc_num(m02),
            enc_num(m10),
            enc_num(m11),
            enc_num(m12)
        )
    }
}
