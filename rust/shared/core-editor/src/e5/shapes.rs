//! `shapes.ts`, `shapes/defaults.ts`, `shapes/adopt.ts`, `shapes/frame-presets.ts`: drawing a layer
//! with a tool, a frame from a preset, resizing a frame to one, and a frame adopting the layers it
//! covers.

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, get};
use scene_graph::scene::undo::Program;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot, decode_node_patch};
use sg_script::Op;
use sg_script::encode::enc_num;
use sg_script::read::{field, invalid};

use super::Act as E5Act;
use crate::e4::{Subtree, restore_subtree, snapshot_subtree};
use crate::layout::num;
use crate::text::next_numbered_name;
use crate::{Act, Editor, R, default_node_name, kind, patch};

fn run(act: E5Act) -> Program<Act> {
    Program::Run(Act::E5(act))
}

/// A frame preset (`FramePresetDimensions`).
pub struct Preset {
    name: JsString,
    width: f64,
    height: f64,
}

pub(super) fn read_preset(op: Op<'_>) -> R<Preset> {
    let bad = || invalid("\"preset\" must be {name, width, height}");
    let Some(preset @ Json::Obj(_)) = field(op, "preset") else {
        return Err(bad());
    };
    let (Some(Json::Str(name)), Some(Json::Num(width)), Some(Json::Num(height))) = (
        preset.get("name"),
        preset.get("width"),
        preset.get("height"),
    ) else {
        return Err(bad());
    };
    Ok(Preset {
        name: JsString(name.clone()),
        width: *width,
        height: *height,
    })
}

/// A solid paint's JSON: `{type, color, opacity, visible}`.
fn solid(r: f64, g: f64, b: f64, a: f64, opacity: f64) -> String {
    format!(
        r#"{{"type":"SOLID","color":{{"r":{},"g":{},"b":{},"a":{}}},"opacity":{},"visible":true}}"#,
        enc_num(r),
        enc_num(g),
        enc_num(b),
        enc_num(a),
        enc_num(opacity)
    )
}

const FRAME_FILL: fn() -> String = || solid(1.0, 1.0, 1.0, 1.0, 1.0);

pub(crate) fn shape_fill() -> String {
    solid(217.0 / 255.0, 217.0 / 255.0, 217.0 / 255.0, 1.0, 1.0)
}

/// `BLACK_STROKE`.
fn black_stroke() -> String {
    r#"{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":1,"visible":true,"weight":1,"align":"CENTER"}"#
        .to_owned()
}

/// `newLayerDefaults(type, 'light')` (defaults.ts:36): the fields a new layer of `kind` starts
/// with, as patch JSON; `None` for a kind that starts with nothing.
pub fn new_layer_defaults(kind: &str) -> R<Option<String>> {
    Ok(match kind {
        "FRAME" => Some(format!(r#"{{"fills":[{}],"clipsContent":true}}"#, FRAME_FILL())),
        "COMPONENT" => Some(format!(r#"{{"fills":[{}]}}"#, FRAME_FILL())),
        "SECTION" => Some(
            r#"{"fills":[{"type":"SOLID","color":{"r":1,"g":1,"b":1,"a":1},"opacity":1,"visible":true}],"strokes":[{"type":"SOLID","color":{"r":1,"g":1,"b":1,"a":1},"opacity":0.1,"visible":true,"weight":1,"align":"INSIDE"}],"cornerRadius":2}"#
                .to_owned(),
        ),
        "RECTANGLE" | "ELLIPSE" | "STAR" => Some(format!(r#"{{"fills":[{}]}}"#, shape_fill())),
        "POLYGON" => Some(format!(r#"{{"fills":[{}],"pointCount":3}}"#, shape_fill())),
        "LINE" | "VECTOR" => Some(format!(r#"{{"fills":[],"strokes":[{}]}}"#, black_stroke())),
        "TEXT" => Some(format!(
            r#"{{"fills":[{}]}}"#,
            solid(0.0, 0.0, 0.0, 1.0, 1.0)
        )),
        "SCRIPT" => Some(r#"{"fills":[],"clipsContent":false}"#.to_owned()),
        "SHAPE_WITH_TEXT" => Some(super::shape_text::new_shape_fields()),
        _ => None,
    })
}

const NUMBERED_WHEN_DRAWN: [&str; 7] = [
    "FRAME",
    "SECTION",
    "RECTANGLE",
    "ELLIPSE",
    "LINE",
    "POLYGON",
    "STAR",
];

/// A frame's six size fields (`FrameResizePatch`).
const RESIZE_FIELDS: [&str; 6] = [
    "width",
    "height",
    "primaryAxisSizing",
    "counterAxisSizing",
    "layoutGrow",
    "layoutAlignSelf",
];

/// What an adopt moved (`adoptCoveredLayers`): each layer's place before and after.
#[derive(Debug)]
pub struct Adopted {
    container: JsString,
    parent: JsString,
    before: Vec<(JsString, f64, f64)>,
    after: Vec<(JsString, f64, f64)>,
}

/// A frame preset resize step (`resizeFrameToPreset`).
#[derive(Debug)]
pub struct ResizeStep {
    id: JsString,
    previous: NodePatch,
    next: NodePatch,
    originals: Vec<(JsString, SceneNode)>,
    resized: Vec<(JsString, SceneNode)>,
}

#[derive(Clone, Copy, Debug)]
pub enum ResizeSide {
    Forward,
    Back,
}

fn size_of(patch: &NodePatch) -> (f64, f64) {
    let at = |name: &str| match patch.field(name) {
        Some(NodeField::Width(Slot::Value(v))) | Some(NodeField::Height(Slot::Value(v))) => *v,
        _ => f64::NAN,
    };
    (at("width"), at("height"))
}

fn snapshot_patch(snapshot: &SceneNode) -> NodePatch {
    scene_graph::scene::resize::snapshot_fields(snapshot)
}

impl Editor {
    /// `createShape(type, x, y, w, h, parentId, name)` (shapes.ts:34).
    #[expect(clippy::too_many_arguments, reason = "the TS signature")]
    pub fn create_shape(
        &mut self,
        g: &mut Graph,
        node_type: &str,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        parent: Option<&JsString>,
        name: Option<JsString>,
    ) -> R<JsString> {
        let pid = parent
            .cloned()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        // Inside an instance only a slot takes new layers, and the instance claims it first.
        if !self.prepare_slot_edits(g, std::slice::from_ref(&pid))? {
            return Err("Error: Cannot add a layer to the locked part of an instance".to_owned());
        }
        let mut overrides = match new_layer_defaults(node_type)? {
            Some(json) => decode_node_patch(&json)?,
            None => NodePatch::default(),
        };
        overrides.put(NodeField::X(Slot::Value(x)));
        overrides.put(NodeField::Y(Slot::Value(y)));
        overrides.put(NodeField::Width(Slot::Value(w)));
        overrides.put(NodeField::Height(Slot::Value(h)));
        let layer_name = match name {
            Some(n) => n,
            None => {
                let base = default_node_name(node_type);
                if NUMBERED_WHEN_DRAWN.contains(&node_type) {
                    next_numbered_name(g, &pid, &base.spelled())
                } else {
                    base
                }
            }
        };
        overrides.put(NodeField::Name(Slot::Value(layer_name)));
        let id = if node_type == "SHAPE_WITH_TEXT" {
            overrides.put(NodeField::Shapewithtexttype(Slot::Value(
                self.e5
                    .shape_kind
                    .unwrap_or(scene_graph::types::ShapeWithTextType::Square),
            )));
            Self::create_shape_with_text(g, &pid, &overrides)?
        } else {
            g.create_node(node_type, &pid, &overrides)?
        };
        // Callers finish the layer after this returns, so redo restores the layer as it was when
        // undone, not as first created.
        let snapshots = Rc::new(RefCell::new(snapshot_subtree(g, &id)));
        let label = format!("Create {}", node_type.to_lowercase());
        let step = |redo| E5Act::Shape {
            id: id.clone(),
            parent: pid.clone(),
            snapshots: snapshots.clone(),
            redo,
        };
        self.push(
            g,
            &JsString::from(label.as_str()),
            run(step(true)),
            run(step(false)),
        );
        Ok(id)
    }

    /// A create-shape step run: the redo restores the layer, the undo deletes it.
    pub(super) fn run_shape_step(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        parent: &JsString,
        snapshots: &Rc<RefCell<Subtree>>,
        redo: bool,
    ) -> R<()> {
        if redo {
            let held = snapshots.borrow();
            if let Some(snapshot) = held.0.get(id) {
                restore_subtree(g, snapshot, parent, &held)?;
            }
            return Ok(());
        }
        if g.node(id).is_some() {
            *snapshots.borrow_mut() = snapshot_subtree(g, id);
        }
        g.delete_node(id)?;
        let mut next = self.state.selected_ids.clone();
        next.retain(|other| other != id);
        self.set_selected_ids(next);
        Ok(())
    }

    /// `createFrameFromPreset(preset)` (frame-presets.ts:53).
    pub fn create_frame_from_preset(&mut self, g: &mut Graph, preset: &Preset) -> R<JsString> {
        // The headless viewport is 800 by 600.
        let place = self.view.place;
        let center_x = (800.0 / 2.0 - place.pan_x) / place.zoom;
        let center_y = (600.0 / 2.0 - place.pan_y) / place.zoom;
        let previous = self.state.selected_ids.clone();
        let label = JsString::from("Create frame");
        let id = self.run_batch(g, &label, |e, g| {
            let created = e.create_shape(
                g,
                "FRAME",
                center_x - preset.width / 2.0,
                center_y - preset.height / 2.0,
                preset.width,
                preset.height,
                None,
                Some(preset.name.clone()),
            )?;
            e.set_selected_ids(vec![created.clone()]);
            e.push(
                g,
                &JsString::from("Select created frame"),
                Program::Run(Act::Select(vec![created.clone()])),
                Program::Run(Act::Select(previous)),
            );
            Ok(created)
        })?;
        self.set_active_tool("SELECT");
        self.request_render();
        Ok(id)
    }

    /// `applyResize(id, root, descendants)` (frame-presets.ts:81).
    fn apply_resize(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        root: &NodePatch,
        descendants: Vec<(JsString, NodePatch)>,
    ) -> R<()> {
        g.update_node(id, root.clone())?;
        for (child, changes) in descendants {
            g.update_node(&child, changes)?;
        }
        self.run_layout_for_node(g, id)
    }

    /// `applyLayoutAwareResize(id, previous, next, originals)` (frame-presets.ts:93).
    fn apply_layout_aware_resize(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        previous: &NodePatch,
        next: &NodePatch,
        originals: &[(JsString, SceneNode)],
    ) -> R<()> {
        g.update_node(id, next.clone())?;
        let provisional =
            g.compute_constrained_resize_changes(id, size_of(previous), size_of(next), originals)?;
        for (child, changes) in provisional {
            g.update_node(&child, changes)?;
        }
        self.run_layout_for_node(g, id)?;
        let last =
            g.compute_constrained_resize_changes(id, size_of(previous), size_of(next), originals)?;
        self.apply_resize(g, id, next, last)
    }

    /// `resizeFrameToPreset(id, preset)` (frame-presets.ts:107).
    pub fn resize_frame_to_preset(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        preset: &Preset,
    ) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        if kind(node) != "FRAME" {
            return Ok(());
        }
        let previous = NodePatch(
            RESIZE_FIELDS
                .iter()
                .filter_map(|name| get(node, name))
                .collect(),
        );
        // `fixedSizePatch` (frame-presets.ts:27).
        let parent = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .filter(|p| !p.0.is_empty())
            .and_then(|p| g.node(&p));
        let positioning = node.layout_positioning.value().map(|p| p.as_str());
        let inherits_stretch = positioning != Some("ABSOLUTE")
            && parent.is_some_and(|p| {
                matches!(
                    p.layout_mode.value().map(|m| m.as_str()),
                    Some("HORIZONTAL" | "VERTICAL")
                ) && p.counter_axis_align.value().map(|a| a.as_str()) == Some("STRETCH")
            });
        let align = node.layout_align_self.value().map(|a| a.as_str());
        let align_field = if align == Some("STRETCH") || (align == Some("AUTO") && inherits_stretch)
        {
            decode_node_patch(r#"{"layoutAlignSelf":"MIN"}"#)?
                .0
                .into_iter()
                .next()
        } else {
            get(node, "layoutAlignSelf")
        };
        let next_json = format!(
            r#"{{"width":{},"height":{},"primaryAxisSizing":"FIXED","counterAxisSizing":"FIXED","layoutGrow":0}}"#,
            enc_num(preset.width),
            enc_num(preset.height)
        );
        let mut next = decode_node_patch(&next_json)?;
        if let Some(f) = align_field {
            next.put(f);
        }
        if previous == next {
            return Ok(());
        }
        let originals = g.collect_resize_descendants(id)?.unwrap_or_default();
        self.apply_layout_aware_resize(g, id, &previous, &next, &originals)?;
        let resized = g.collect_resize_descendants(id)?.unwrap_or_default();
        let step = Rc::new(ResizeStep {
            id: id.clone(),
            previous,
            next,
            originals,
            resized,
        });
        self.push(
            g,
            &JsString::from("Resize frame to preset"),
            run(E5Act::Resize(step.clone(), ResizeSide::Forward)),
            run(E5Act::Resize(step, ResizeSide::Back)),
        );
        self.request_render();
        Ok(())
    }

    /// The resize step's forward and inverse runs.
    pub(super) fn run_resize(
        &mut self,
        g: &mut Graph,
        step: &ResizeStep,
        side: ResizeSide,
    ) -> R<()> {
        match side {
            ResizeSide::Forward => self.apply_layout_aware_resize(
                g,
                &step.id,
                &step.previous,
                &step.next,
                &step.originals,
            ),
            ResizeSide::Back => {
                self.apply_layout_aware_resize(
                    g,
                    &step.id,
                    &step.next,
                    &step.previous,
                    &step.resized,
                )?;
                // Constraint math rounds and clamps, so only the captured snapshot restores exactly.
                let originals = step
                    .originals
                    .iter()
                    .map(|(id, s)| (id.clone(), snapshot_patch(s)))
                    .collect();
                self.apply_resize(g, &step.id, &step.previous, originals)
            }
        }
    }

    /// `adoptCoveredLayers(containerId)` (adopt.ts:25).
    pub fn adopt_covered_layers(&mut self, g: &mut Graph, container: &JsString) -> R<()> {
        let Some(node) = g.node(container) else {
            return Ok(());
        };
        if !matches!(kind(node), "SECTION" | "FRAME") {
            return Ok(());
        }
        let container_kind = kind(node);
        let parent = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        let area = g.axis_aligned_bounds_in_parent(&[node], &parent);
        let adopted: Vec<JsString> = g
            .get_children(&parent)
            .into_iter()
            .filter(|id| {
                let Some(sibling) = g.node(id) else {
                    return false;
                };
                let locked = sibling.locked.value().copied().unwrap_or(false);
                if *id == *container || locked {
                    return false;
                }
                if kind(sibling) == "SECTION" && container_kind != "SECTION" {
                    return false;
                }
                let inner = g.axis_aligned_bounds_in_parent(&[sibling], &parent);
                inner.x >= area.x
                    && inner.y >= area.y
                    && inner.x + inner.width <= area.x + area.width
                    && inner.y + inner.height <= area.y + area.height
            })
            .collect();
        if adopted.is_empty() {
            return Ok(());
        }
        let before: Vec<(JsString, f64, f64)> = adopted
            .iter()
            .filter_map(|id| g.node(id).map(|n| (id.clone(), num(&n.x), num(&n.y))))
            .collect();
        for id in &adopted {
            g.reparent_node(id, container)?;
        }
        let after: Vec<(JsString, f64, f64)> = before
            .iter()
            .map(|(id, x, y)| match g.node(id) {
                Some(n) => (
                    id.clone(),
                    if n.x.value().is_some() { num(&n.x) } else { *x },
                    if n.y.value().is_some() { num(&n.y) } else { *y },
                ),
                None => (id.clone(), *x, *y),
            })
            .collect();
        let step = Rc::new(Adopted {
            container: container.clone(),
            parent,
            before,
            after,
        });
        self.push(
            g,
            &JsString::from("Adopt covered layers"),
            run(E5Act::Adopt(step.clone(), true)),
            run(E5Act::Adopt(step, false)),
        );
        Ok(())
    }

    /// An adopt step's redo (`true`) or undo (`false`).
    pub(super) fn run_adopt(g: &mut Graph, step: &Adopted, redo: bool) -> R<()> {
        let (to, places) = if redo {
            (&step.container, &step.after)
        } else {
            (&step.parent, &step.before)
        };
        for (id, x, y) in places {
            g.reparent_node(id, to)?;
            g.update_node(
                id,
                patch(vec![
                    NodeField::X(Slot::Value(*x)),
                    NodeField::Y(Slot::Value(*y)),
                ]),
            )?;
        }
        Ok(())
    }
}
