//! The editor's text actions as a headless editor runs them (`editor/text.ts`,
//! `editor/text/selection-style.ts`, `editor/text/hyperlink.ts`) and the node updates they go
//! through (`editor/nodes.ts` `updateNode`, `updateNodeWithUndo`).
//!
//! A headless editor has no `TextEditor` (`ctx.getTextEditor()` is null, there is no CanvasKit):
//! committing an edit records nothing, a text edit step only runs its change, no characters are
//! selected, and no renderer measures or hit tests paragraphs. Those paths are the renderer's
//! (milestone 3).

use std::rc::Rc;

use scene_graph::scene::fields::{self, PatchExt};
use scene_graph::scene::rules::{changes_more_than_stroke_lines, stroke_line_changes};
use scene_graph::scene::shared_styles::style_detachment_changes;
use scene_graph::scene::undo::Program;
use scene_graph::scene::values::deep_eq;
use scene_graph::types::{
    Field, HyperlinkTarget, HyperlinkTargetType, JsString, NodeField, NodePatch, SceneNode, Slot,
    StyleRun, TextParagraphStyle,
};

use super::State;

/// The text editor's ⌘B, ⌘I and ⌘U (`createTextFormattingActions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFormat {
    Bold,
    Italic,
    Underline,
}
use super::measure::{path_text_edit_changes, spread, text_auto_resize_changes};
use super::style::{
    RangeLink, hyperlink_in_range, layer_text_style_changes, mixed_text_style_keys,
    shown_text_style, style_runs_with_hyperlink,
};
use crate::Act;
use crate::{Editor, R, kind, truthy_parent};

/// `TextEditSnapshot` with the caret members the in-edit history keeps (text.ts:112).
#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    text: Field<JsString>,
    style_runs: Field<Vec<StyleRun>>,
    text_paragraphs: Field<Vec<TextParagraphStyle>>,
    width: Field<f64>,
    height: Field<f64>,
}

/// `SIZE_DEPENDENT_FIELDS` (nodes.ts:44).
const SIZE_DEPENDENT_FIELDS: [&str; 3] = ["primaryAxisSizing", "counterAxisSizing", "layoutMode"];

const MAX_IN_EDIT_HISTORY: usize = 200;

fn field<T: Clone>(slot: Field<T>) -> Option<Slot<T>> {
    match slot {
        Field::Absent => None,
        Field::Undefined => Some(Slot::Undefined),
        Field::Value(v) => Some(Slot::Value(v)),
    }
}

fn number_field(f: &Field<f64>) -> Field<f64> {
    f.clone()
}

/// `node.width !== width`: NaN differs from itself.
fn differs(a: &Field<f64>, b: &Field<f64>) -> bool {
    match (a, b) {
        (Field::Value(x), Field::Value(y)) => x != y,
        (Field::Value(_), _) | (_, Field::Value(_)) => true,
        _ => false,
    }
}

/// Whether a change field already holds the value `node` has, without cloning its value.
fn field_matches_node(node: &SceneNode, field: &NodeField) -> bool {
    let number = |current: &Field<f64>, value: &f64| {
        current
            .value()
            .is_some_and(|c| *c == *value || (c.is_nan() && value.is_nan()))
    };
    let boolean = |current: &Field<bool>, value: &bool| current.value() == Some(value);
    match field {
        NodeField::X(Slot::Value(v)) => number(&node.x, v),
        NodeField::Y(Slot::Value(v)) => number(&node.y, v),
        NodeField::Width(Slot::Value(v)) => number(&node.width, v),
        NodeField::Height(Slot::Value(v)) => number(&node.height, v),
        NodeField::Rotation(Slot::Value(v)) => number(&node.rotation, v),
        NodeField::Flipx(Slot::Value(v)) => boolean(&node.flip_x, v),
        NodeField::Flipy(Slot::Value(v)) => boolean(&node.flip_y, v),
        NodeField::Opacity(Slot::Value(v)) => number(&node.opacity, v),
        NodeField::Cornerradius(Slot::Value(v)) => number(&node.corner_radius, v),
        NodeField::Topleftradius(Slot::Value(v)) => number(&node.top_left_radius, v),
        NodeField::Toprightradius(Slot::Value(v)) => number(&node.top_right_radius, v),
        NodeField::Bottomleftradius(Slot::Value(v)) => number(&node.bottom_left_radius, v),
        NodeField::Bottomrightradius(Slot::Value(v)) => number(&node.bottom_right_radius, v),
        NodeField::Independentcorners(Slot::Value(v)) => boolean(&node.independent_corners, v),
        NodeField::Cornersmoothing(Slot::Value(v)) => number(&node.corner_smoothing, v),
        NodeField::Visible(Slot::Value(v)) => boolean(&node.visible, v),
        _ => deep_eq(fields::get(node, field.name()).as_ref(), Some(field)),
    }
}

/// `changedOverrideFields(node, changes)` (nodes.ts:54): the override fields whose value the
/// edit really changes. `strokes` that change only line fields are not overrides.
fn changed_override_fields(node: &SceneNode, changes: &NodePatch) -> Vec<JsString> {
    let excluded_strokes = matches!(
        changes.field("strokes"),
        Some(NodeField::Strokes(Slot::Value(_)))
    ) && !changes_more_than_stroke_lines(node, changes);
    changes
        .0
        .iter()
        .filter(|field| !(excluded_strokes && field.name() == "strokes"))
        .filter(|field| !field_matches_node(node, field))
        .map(|field| JsString::from(field.name()))
        .collect()
}

/// Fields no layout reads or writes, so an edit touching only these leaves every layout result
/// as it was. Anything not listed is treated as layout-affecting.
const LAYOUT_NEUTRAL_KEYS: [&str; 14] = [
    "fills",
    "opacity",
    "blendMode",
    "effects",
    "cornerRadius",
    "independentCorners",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "cornerSmoothing",
    "fillStyleId",
    "strokeStyleId",
    "effectStyleId",
];

/// Whether a grid frame is laid out in the scopes `runLayoutForNode(id)` reaches: `id`'s own
/// subtree and each auto layout ancestor's subtree. A grid layout pass writes and restores its
/// children's sizing, so it publishes events even when the geometry stays as it was.
fn grid_in_layout_scope(g: &scene_graph::scene::Graph, id: &JsString) -> bool {
    if !g.has_grid_frames() {
        return false;
    }
    fn subtree_has_grid(g: &scene_graph::scene::Graph, root: &JsString) -> bool {
        let mut stack = vec![root.clone()];
        while let Some(id) = stack.pop() {
            let Some(node) = g.node(&id) else {
                continue;
            };
            if node.layout_mode.value().map(|m| m.as_str()) == Some("GRID") {
                return true;
            }
            if let Some(children) = node.child_ids.value() {
                stack.extend(children.iter().cloned());
            }
        }
        false
    }
    if subtree_has_grid(g, id) {
        return true;
    }
    let mut parent = g
        .node(id)
        .and_then(|n| n.parent_id.value().cloned().flatten());
    while let Some(parent_id) = parent {
        let Some(ancestor) = g.node(&parent_id) else {
            break;
        };
        if ancestor.layout_mode.value().map(|m| m.as_str()) != Some("NONE")
            && subtree_has_grid(g, &parent_id)
        {
            return true;
        }
        parent = ancestor.parent_id.value().cloned().flatten();
    }
    false
}

/// Whether an edit on `id` writing `changes` can change any layout result: only then does the
/// `runLayoutForNode` pass need to run. Placement or size changes on a layer no auto layout
/// ancestor places (and, for a size, that lays nothing out itself) leave layout as it was.
fn change_affects_layout(
    g: &scene_graph::scene::Graph,
    id: &JsString,
    changes: &NodePatch,
) -> bool {
    let mut placement_only = true;
    let mut size_only = true;
    let mut any = false;
    for field in &changes.0 {
        let name = field.name();
        if LAYOUT_NEUTRAL_KEYS.contains(&name) {
            continue;
        }
        any = true;
        if !matches!(name, "x" | "y") {
            placement_only = false;
        }
        if !matches!(name, "width" | "height") {
            size_only = false;
        }
    }
    if !any {
        return grid_in_layout_scope(g, id);
    }
    let Some(node) = g.node(id) else {
        return false;
    };
    let own_layout = node.layout_mode.value().map(|m| m.as_str()) != Some("NONE");
    let parent_layouts = node
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .and_then(|pid| g.node(pid))
        .is_some_and(|parent| parent.layout_mode.value().map(|m| m.as_str()) != Some("NONE"));
    // Nothing reads the fields of a layer that lays nothing out inside a parent that lays nothing
    // out: its own layout frames below it lay themselves out independently.
    if !own_layout && !parent_layouts {
        return grid_in_layout_scope(g, id);
    }
    if !placement_only && !size_only {
        return true;
    }
    if size_only && own_layout {
        return true;
    }
    if placement_only && !parent_layouts {
        return grid_in_layout_scope(g, id);
    }
    if (placement_only || size_only) && parent_layouts {
        // Auto layout does not place an absolute layer, and a layer that lays nothing out has no
        // child layout of its own that its size moves.
        let absolute = crate::layout::e(&node.layout_positioning, |p| p.as_str()) == "ABSOLUTE";
        let parent_grid = node
            .parent_id
            .value()
            .and_then(|p| p.as_ref())
            .and_then(|pid| g.node(pid))
            .is_some_and(|parent| parent.layout_mode.value().map(|m| m.as_str()) == Some("GRID"));
        if !own_layout && absolute && !parent_grid {
            return grid_in_layout_scope(g, id);
        }
        return true;
    }
    grid_in_layout_scope(g, id)
}

/// Whether a component property shows or hides the layer (visibility-edit.ts:19).
fn binds_visibility(node: &SceneNode) -> bool {
    node.component_property_references
        .value()
        .is_some_and(|refs| refs.iter().any(|r| r.field.as_str() == "VISIBLE"))
}

impl Editor {
    /// The fields an update writes (nodes.ts:94): `styleDetachmentChanges(node, {...changes,
    /// ...strokeLineChanges, ...textAutoResizeChanges, ...pathTextEditChanges})`.
    fn update_changes(&self, node: &SceneNode, changes: &NodePatch) -> R<NodePatch> {
        let merged = spread(
            &spread(
                &spread(changes, &stroke_line_changes(node, changes)),
                &text_auto_resize_changes(node, changes),
            ),
            &path_text_edit_changes(node, changes)?,
        );
        Ok(style_detachment_changes(node, &merged))
    }

    /// `runChangedLayout(id, changes)` (nodes.ts:68), without the group fit after a move.
    pub(crate) fn run_changed_layout(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
        layout_was_clean: bool,
    ) -> R<()> {
        // A layer's modes reach the layers inside it.
        if matches!(
            changes.field("variableModes"),
            Some(NodeField::Variablemodes(Slot::Value(_)))
        ) {
            let changed =
                self.reconcile_variable_layouts(g, &crate::e7::Scope::Subtrees(vec![id.clone()]))?;
            super::fonts::load_bound_fonts(g, &changed)?;
        }
        if matches!(
            changes.field("visible"),
            Some(NodeField::Visible(Slot::Value(_)))
        ) {
            let parents: Vec<JsString> = g
                .node(id)
                .and_then(truthy_parent)
                .into_iter()
                .cloned()
                .collect();
            let mut fits = 0.0;
            g.fit_enclosing_groups(&parents, &mut fits)?;
        }
        if !layout_was_clean || !g.layout_is_settled() || change_affects_layout(g, id, changes) {
            self.run_layout_for_node(g, id)?;
        } else {
            // The write marked the layer; nothing layout reads changed, so it stays laid out.
            g.layout_clear_dirty_node(id);
        }
        Ok(())
    }

    /// The editor's `updateNode(id, changes)` (nodes.ts:86).
    pub fn update_node(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<()> {
        self.update_node_with(g, id, changes, false)
    }

    /// `updateNode` as a node preview calls it: a write that repeats the values already there
    /// publishes nothing in a preview, so it is left out when layout is up to date.
    pub(crate) fn update_node_in_preview(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<()> {
        self.update_node_with(g, id, changes, true)
    }

    /// Whether a preview write of `changes` repeats the plain geometry `id` already holds on a
    /// laid-out document, with no layout derived change and no grid layout to publish again.
    pub(crate) fn preview_geometry_noop(
        &self,
        g: &scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> bool {
        self.preview_geometry_noop_with_clean(g, id, changes, g.layout_dirty_is_empty())
    }

    /// The same check with the layout-clean state supplied: a batched preview treats layout as
    /// clean at each update, as sequential previews leave it after their layout pass.
    pub(crate) fn preview_geometry_noop_with_clean(
        &self,
        g: &scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
        layout_clean: bool,
    ) -> bool {
        if !layout_clean || !g.layout_is_settled() {
            return false;
        }
        let Some(node) = g.node(id) else {
            return false;
        };
        if matches!(
            kind(node),
            "TEXT" | "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR"
        ) {
            return false;
        }
        changes.0.iter().all(|field| {
            matches!(
                field.name(),
                "x" | "y" | "width" | "height" | "rotation" | "flipX" | "flipY"
            ) && field_matches_node(node, field)
        }) && !grid_in_layout_scope(g, id)
    }

    /// `updateNode` as a batched preview applies it: the write and its non-layout consequences,
    /// leaving the layout pass the batch runs once after every update. Returns whether this
    /// update asks for layout. Precondition: layout was clean and settled when the batch began,
    /// so each update sees what a sequential `preview_update` would have left it.
    pub(crate) fn preview_update_deferred(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<bool> {
        let Some(node) = g.node(id) else {
            return Ok(false);
        };
        let next = self.update_changes(node, changes)?;
        let overridden = changed_override_fields(node, &next);
        if overridden.is_empty()
            && next.0.iter().all(|field| field_matches_node(node, field))
            && !grid_in_layout_scope(g, id)
        {
            return Ok(false);
        }
        g.update_node(id, next.clone())?;
        if !overridden.is_empty() {
            g.record_instance_override(id, &overridden)?;
        }
        self.carry_moved_connector(g, id, &next)?;
        if matches!(
            next.field("variableModes"),
            Some(NodeField::Variablemodes(Slot::Value(_)))
        ) {
            let changed =
                self.reconcile_variable_layouts(g, &crate::e7::Scope::Subtrees(vec![id.clone()]))?;
            super::fonts::load_bound_fonts(g, &changed)?;
        }
        if matches!(
            next.field("visible"),
            Some(NodeField::Visible(Slot::Value(_)))
        ) {
            let parents: Vec<JsString> = g
                .node(id)
                .and_then(truthy_parent)
                .into_iter()
                .cloned()
                .collect();
            let mut fits = 0.0;
            g.fit_enclosing_groups(&parents, &mut fits)?;
        }
        Ok(change_affects_layout(g, id, &next))
    }

    fn update_node_with(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
        in_preview: bool,
    ) -> R<()> {
        let layout_was_clean = g.layout_dirty_is_empty();
        // A preview write that repeats the plain geometry a layer already holds makes the
        // graph's preview write skip the layer and leaves nothing for update to derive.
        if in_preview && self.preview_geometry_noop(g, id, changes) {
            return Ok(());
        }
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let next = self.update_changes(node, changes)?;
        let overridden = changed_override_fields(node, &next);
        // A preview write whose resulting fields all hold what the layer already has makes the
        // graph skip the write and publishes nothing, so no layout work is asked of it either.
        if in_preview
            && layout_was_clean
            && g.layout_is_settled()
            && overridden.is_empty()
            && next.0.iter().all(|field| field_matches_node(node, field))
            && !grid_in_layout_scope(g, id)
        {
            return Ok(());
        }
        g.update_node(id, next.clone())?;
        if !overridden.is_empty() {
            g.record_instance_override(id, &overridden)?;
        }
        // A connector that moved takes its free ends along (slice E5).
        self.carry_moved_connector(g, id, &next)?;
        self.run_changed_layout(g, id, &next, layout_was_clean)
    }

    /// The editor's `updateNodeWithUndo(id, changes, label)` (nodes.ts:106).
    pub fn update_node_with_undo(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
        label: JsString,
    ) -> R<()> {
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        // A layer a boolean property shows or hides sets the property too, in the same step.
        if let Some(NodeField::Visible(Slot::Value(shown))) = changes.field("visible")
            && binds_visibility(&node)
        {
            let shown = *shown;
            return self.run_batch(g, &label.clone(), |e, g| {
                e.record_node_update(g, &node, changes, label)?;
                e.apply_bound_visibility_edit(g, id, shown)?;
                Ok(())
            });
        }
        self.record_node_update(g, &node, changes, label)
    }

    /// `recordNodeUpdate(node, changes, label)` (nodes.ts:121).
    fn record_node_update(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        node: &SceneNode,
        changes: &NodePatch,
        label: JsString,
    ) -> R<()> {
        let id = &crate::node_id(node);
        let next = self.update_changes(node, changes)?;
        let owner = match g.find_instance_ancestor(id) {
            Some(owner) => {
                let state = g
                    .node(&owner)
                    .and_then(|n| n.instance_overrides.value().cloned())
                    .ok_or_else(|| crate::undefined_read("self"))?;
                Some((owner, state))
            }
            None => None,
        };
        let restore_size = SIZE_DEPENDENT_FIELDS.iter().any(|f| next.has(f));
        let mut keys: Vec<&str> = next.keys();
        if restore_size {
            keys.extend(["width", "height"]);
        }
        let mut previous = NodePatch::default();
        for key in keys {
            if !previous.has(key)
                && let Some(value) = fields::get(node, key)
            {
                previous.0.push(value);
            }
        }
        // Claiming the slot is part of this step, so undo has to release it again.
        let slot = match truthy_parent(node).and_then(|p| g.enclosing_slot_scope(p)) {
            Some((frame, instance, property)) => g
                .snapshot_slot_claim(&frame, &instance, &property)?
                .map(Rc::new),
            None => None,
        };
        let overridden = changed_override_fields(node, &next);
        let layout_was_clean = g.layout_dirty_is_empty();
        g.update_node(id, next.clone())?;
        if !overridden.is_empty() {
            g.record_instance_override(id, &overridden)?;
        }
        self.run_changed_layout(g, id, &next, layout_was_clean)?;
        let laid_out = g
            .node(id)
            .and_then(|n| match &n.parent_id {
                Field::Value(Some(p)) => Some(p.clone()),
                _ => None,
            })
            .and_then(|p| g.node(&p))
            .is_some_and(|p| p.layout_mode.value().map(|m| m.as_str()) != Some("NONE"));
        let fit = if laid_out {
            None
        } else {
            let at = node_parent(node).unwrap_or_else(|| id.clone());
            let mut fits = 0.0;
            g.fit_enclosing_groups(&[at], &mut fits)?.map(Rc::new)
        };
        let fit_step = |redo: bool| {
            fit.clone()
                .map(|f| Program::Run(Act::E6(super::Act::Fit(f, redo))))
        };
        let forward = Program::Seq(
            std::iter::once(Program::Run(Act::E6(super::Act::Write {
                id: id.clone(),
                patch: next.clone(),
                changed: next.clone(),
                overridden,
            })))
            .chain(fit_step(true))
            .collect(),
        );
        let inverse = Program::Seq(
            fit_step(false)
                .into_iter()
                .chain(std::iter::once(Program::Run(Act::E6(
                    super::Act::Restore {
                        id: id.clone(),
                        previous,
                        owner,
                        slot,
                        changed: next,
                    },
                ))))
                .collect(),
        );
        self.push(g, &label, forward, inverse);
        self.request_render();
        Ok(())
    }

    pub(crate) fn run_e6_act(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        act: &super::Act,
    ) -> R<()> {
        match act {
            super::Act::Write {
                id,
                patch,
                changed,
                overridden,
            } => {
                g.update_node(id, patch.clone())?;
                if !overridden.is_empty() {
                    g.record_instance_override(id, overridden)?;
                }
                self.run_changed_layout(g, id, changed, false)
            }
            super::Act::Restore {
                id,
                previous,
                owner,
                slot,
                changed,
            } => {
                g.update_node(id, previous.clone())?;
                if let Some((owner, state)) = owner {
                    g.update_node(
                        owner,
                        NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(
                            state.clone(),
                        ))]),
                    )?;
                }
                if let Some(slot) = slot {
                    g.restore_slot_claim(slot)?;
                }
                self.run_changed_layout(g, id, changed, false)
            }
            super::Act::Fit(fit, redo) => {
                if *redo {
                    g.redo_group_fit(fit)?;
                } else {
                    g.undo_group_fit(fit)?;
                }
                Ok(())
            }
        }
    }

    // --- formatting (canvas/text-edit/formatting.ts) ----------------------------------------------

    /// `createTextFormattingActions(store).toggleBold/Italic/Underline(node)` (formatting.ts:35)
    /// on the text layer `id`, with `range` the editor's selected range or `None` for the whole
    /// layer. `offers_face(family, weight, italic)` is `fontManager.offersFace`: a family the
    /// fonts were not looked up for offers every face. A change the family has no face for is
    /// left out, as in Figma. The change is one undo step (`runTextEditStep` with no text editor:
    /// the caller records the typed text first).
    pub fn toggle_text_format(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        format: TextFormat,
        range: Option<(f64, f64)>,
        offers_face: &dyn Fn(&JsString, f64, bool) -> bool,
    ) -> R<()> {
        use super::runs::{
            range_faces, toggle_bold_in_range, toggle_decoration_in_range, toggle_italic_in_range,
        };
        use scene_graph::types::TextDecoration;
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        let family = node.font_family.value().cloned().unwrap_or_default();
        let weight = node.font_weight.value().copied().unwrap_or(f64::NAN);
        let italic = node.italic.value().copied().unwrap_or(false);
        let decoration = node.text_decoration.value().copied();
        let runs: &[StyleRun] = node.style_runs.value().map_or(&[], Vec::as_slice);
        let length = node.text.value().map_or(0, |t| t.0.len());
        let offers_range = |runs: &[StyleRun], (start, end): (f64, f64)| {
            range_faces(runs, start, end, weight, italic)
                .into_iter()
                .all(|(w, i)| offers_face(&family, w, i))
        };
        let (changes, label) = match (format, range) {
            (TextFormat::Bold, Some((start, end))) => {
                let runs = toggle_bold_in_range(runs, start, end, weight, length);
                if !offers_range(&runs, (start, end)) {
                    return Ok(());
                }
                (NodeField::Styleruns(Slot::Value(runs)), "Toggle bold")
            }
            (TextFormat::Bold, None) => {
                let next = if weight >= 700.0 { 400.0 } else { 700.0 };
                if !offers_face(&family, next, italic) {
                    return Ok(());
                }
                (NodeField::Fontweight(Slot::Value(next)), "Toggle bold")
            }
            (TextFormat::Italic, Some((start, end))) => {
                let runs = toggle_italic_in_range(runs, start, end, italic, length);
                if !offers_range(&runs, (start, end)) {
                    return Ok(());
                }
                (NodeField::Styleruns(Slot::Value(runs)), "Toggle italic")
            }
            (TextFormat::Italic, None) => {
                if !offers_face(&family, weight, !italic) {
                    return Ok(());
                }
                (NodeField::Italic(Slot::Value(!italic)), "Toggle italic")
            }
            (TextFormat::Underline, Some((start, end))) => {
                let runs = toggle_decoration_in_range(
                    runs,
                    start,
                    end,
                    TextDecoration::Underline,
                    decoration,
                    length,
                );
                (NodeField::Styleruns(Slot::Value(runs)), "Toggle underline")
            }
            (TextFormat::Underline, None) => {
                let next = if decoration == Some(TextDecoration::Underline) {
                    TextDecoration::None
                } else {
                    TextDecoration::Underline
                };
                (
                    NodeField::Textdecoration(Slot::Value(next)),
                    "Toggle underline",
                )
            }
        };
        self.update_node_with_undo(g, id, &NodePatch(vec![changes]), JsString::from(label))?;
        self.request_render();
        Ok(())
    }

    // --- text edits (text.ts) -------------------------------------------------------------------

    /// `updateTextEditNode(nodeId, changes)` (text.ts:174).
    pub fn update_text_edit_node(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<()> {
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        let patch = spread(
            &spread(&text_auto_resize_changes(&node, changes), changes),
            &path_text_edit_changes(&node, changes)?,
        );
        g.update_node(id, patch)?;
        let moved = g
            .node(id)
            .is_some_and(|n| differs(&n.width, &node.width) || differs(&n.height, &node.height));
        if moved {
            self.run_layout_for_node(g, id)?;
        }
        Ok(())
    }

    /// `commitTextEdit()` (text.ts:242) with no text editor.
    pub fn commit_text_edit(&mut self) {
        self.e6.editing_text_id = None;
        self.e6.session = None;
    }

    /// `startTextEditing(nodeId)` (text.ts:185) with no text editor.
    pub fn start_text_editing(&mut self, g: &scene_graph::scene::Graph, id: &JsString) {
        if self.e6.editing_text_id.is_some() {
            self.commit_text_edit();
        }
        let Some(node) = g.node(id) else { return };
        // Path text needs its font's glyph outlines to edit, which a headless editor has none of.
        if matches!(node.text_path_data, Field::Value(Some(_))) {
            return;
        }
        self.e6.session = Some(id.clone());
        self.e6.editing_text_id = Some(id.clone());
        self.clear_in_edit_history();
        self.request_render();
    }

    /// `clearInEditHistory()` (text.ts:167).
    pub fn clear_in_edit_history(&mut self) {
        self.e6.history.clear();
        self.e6.index = -1;
    }

    /// `captureInEditSnapshot(textState)` (text.ts:119); the caret members are never read back
    /// without a text editor, so only the node's values are kept.
    pub fn capture_in_edit_snapshot(&mut self, g: &scene_graph::scene::Graph) {
        let Some(session) = &self.e6.session else {
            return;
        };
        let Some(node) = g.node(session) else { return };
        let snap = Snapshot {
            text: node.text.clone(),
            style_runs: copy_style_runs(&node.style_runs),
            text_paragraphs: node.text_paragraphs.clone(),
            width: number_field(&node.width),
            height: number_field(&node.height),
        };
        let state: &mut State = &mut self.e6;
        let keep = usize::try_from(state.index + 1).unwrap_or(0);
        if keep < state.history.len() {
            state.history.truncate(keep);
        }
        state.history.push(snap);
        state.index = state.history.len() as i64 - 1;
        if state.history.len() > MAX_IN_EDIT_HISTORY {
            state.history.remove(0);
            state.index -= 1;
        }
    }

    /// `restoreInEditSnapshot()` (text.ts:139).
    fn restore_in_edit_snapshot(&mut self, g: &mut scene_graph::scene::Graph) -> R<bool> {
        let Some(snap) = usize::try_from(self.e6.index)
            .ok()
            .and_then(|i| self.e6.history.get(i))
            .cloned()
        else {
            return Ok(false);
        };
        let Some(id) = self.e6.session.clone() else {
            return Ok(false);
        };
        let text = field(snap.text).unwrap_or(Slot::Undefined);
        let mut patch = NodePatch(vec![
            NodeField::Text(text),
            NodeField::Styleruns(field(snap.style_runs).unwrap_or(Slot::Undefined)),
            NodeField::Textparagraphs(field(snap.text_paragraphs).unwrap_or(Slot::Undefined)),
        ]);
        if let Some(width) = field(snap.width) {
            patch.0.push(NodeField::Width(width));
        }
        if let Some(height) = field(snap.height) {
            patch.0.push(NodeField::Height(height));
        }
        self.update_text_edit_node(g, &id, &patch)?;
        Ok(true)
    }

    /// `undoInEdit()` (text.ts:155).
    pub fn undo_in_edit(&mut self, g: &mut scene_graph::scene::Graph) -> R<bool> {
        if self.e6.index <= 0 {
            return Ok(false);
        }
        self.e6.index -= 1;
        self.restore_in_edit_snapshot(g)
    }

    /// `redoInEdit()` (text.ts:161).
    pub fn redo_in_edit(&mut self, g: &mut scene_graph::scene::Graph) -> R<bool> {
        if self.e6.index >= self.e6.history.len() as i64 - 1 {
            return Ok(false);
        }
        self.e6.index += 1;
        self.restore_in_edit_snapshot(g)
    }

    // --- selection styles (selection-style.ts) -------------------------------------------------

    /// `getTextSelectionStyle(node)` (selection-style.ts:124) with no characters selected.
    pub fn text_selection_style(&self, node: Option<&SceneNode>) -> R<Option<NodePatch>> {
        let Some(node) = node else {
            return Err(crate::undefined_read("id"));
        };
        Ok(shown_text_style(node))
    }

    /// `isTextStyleMixed(id, key)` (selection-style.ts:146).
    pub fn is_text_style_mixed(
        &self,
        g: &scene_graph::scene::Graph,
        id: &JsString,
        key: &[u16],
    ) -> bool {
        let Some(node) = g.node(id) else { return false };
        let length = node.text.value().map_or(0.0, |t| t.0.len() as f64);
        mixed_text_style_keys(node, 0.0, length)
            .iter()
            .any(|k| k.encode_utf16().eq(key.iter().copied()))
    }

    /// `layerChanges(id, changes)` (selection-style.ts:137).
    pub fn layer_changes(
        &self,
        g: &scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> NodePatch {
        match g.node(id) {
            Some(node) if self.e6.editing_text_id.as_ref() != Some(id) => {
                layer_text_style_changes(node, changes)
            }
            _ => changes.clone(),
        }
    }

    // --- links (editor/text/hyperlink.ts) -------------------------------------------------------

    /// `getTextHyperlink(nodeId)` (hyperlink.ts:73): the range and its link.
    pub(crate) fn text_hyperlink(
        &self,
        g: &scene_graph::scene::Graph,
        id: &JsString,
    ) -> Option<(f64, f64, RangeLink)> {
        let node = g.node(id).filter(|n| kind(n) == "TEXT")?;
        let end = node.text.value().map_or(0.0, |t| t.0.len() as f64);
        Some((0.0, end, hyperlink_in_range(node, 0.0, end)))
    }

    /// `setTextHyperlink(nodeId, url, range)` (hyperlink.ts:87).
    pub fn set_text_hyperlink(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        url: Option<&JsString>,
        range: Option<(f64, f64)>,
    ) -> R<bool> {
        let Some(node) = g.node(id).filter(|n| kind(n) == "TEXT").cloned() else {
            return Ok(false);
        };
        let link = match url {
            None => None,
            Some(url) => match core_text::normalize_link_url(&url.0) {
                Some(value) => Some(HyperlinkTarget {
                    type_: HyperlinkTargetType::Url,
                    value: JsString(value),
                }),
                None => return Ok(false),
            },
        };
        let (start, end) =
            range.unwrap_or_else(|| (0.0, node.text.value().map_or(0.0, |t| t.0.len() as f64)));
        if end <= start {
            return Ok(false);
        }
        if let Some(current) = g.node(id).filter(|n| kind(n) == "TEXT").cloned() {
            let label = if link.is_some() {
                "Set link"
            } else {
                "Remove link"
            };
            let runs = style_runs_with_hyperlink(&current, start, end, link, true);
            let changes = NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]);
            self.update_node_with_undo(g, id, &changes, JsString::from(label))?;
        }
        self.request_render();
        Ok(true)
    }
}

/// `copyStyleRuns(runs)` (scene-graph copy.ts:144): a run without fills, decoration fills, font
/// variations or features holds them as `undefined`.
fn copy_style_runs(runs: &Field<Vec<StyleRun>>) -> Field<Vec<StyleRun>> {
    fn own<T>(field: &mut Field<T>) {
        if !matches!(field, Field::Value(_)) {
            *field = Field::Undefined;
        }
    }
    match runs {
        Field::Value(list) => Field::Value(
            list.iter()
                .map(|run| {
                    let mut run = run.clone();
                    own(&mut run.style.fills);
                    own(&mut run.style.text_decoration_fills);
                    own(&mut run.style.font_variations);
                    own(&mut run.style.font_features);
                    run
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `node.parentId` when it is not null or undefined (`??`).
fn node_parent(node: &SceneNode) -> Option<JsString> {
    match &node.parent_id {
        Field::Value(Some(p)) => Some(p.clone()),
        _ => None,
    }
}
