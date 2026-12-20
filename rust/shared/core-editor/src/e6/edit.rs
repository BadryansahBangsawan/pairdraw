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
use scene_graph::scene::instances::instance_override_fields;
use scene_graph::scene::rules::stroke_line_changes;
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

/// `changedOverrideFields(node, changes)` (nodes.ts:54): the override fields whose value the
/// edit really changes.
fn changed_override_fields(node: &SceneNode, changes: &NodePatch) -> Vec<JsString> {
    instance_override_fields(node, changes)
        .into_iter()
        .filter(|f| {
            let name = String::from_utf16_lossy(&f.0);
            !deep_eq(fields::get(node, &name).as_ref(), changes.field(&name))
        })
        .collect()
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
        self.run_layout_for_node(g, id)
    }

    /// The editor's `updateNode(id, changes)` (nodes.ts:86).
    pub fn update_node(
        &mut self,
        g: &mut scene_graph::scene::Graph,
        id: &JsString,
        changes: &NodePatch,
    ) -> R<()> {
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        let next = self.update_changes(&node, changes)?;
        let overridden = changed_override_fields(&node, &next);
        g.update_node(id, next.clone())?;
        if !overridden.is_empty() {
            g.record_instance_override(id, &overridden)?;
        }
        // A connector that moved takes its free ends along (slice E5).
        self.carry_moved_connector(g, id, &next)?;
        self.run_changed_layout(g, id, &next)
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
        g.update_node(id, next.clone())?;
        if !overridden.is_empty() {
            g.record_instance_override(id, &overridden)?;
        }
        self.run_changed_layout(g, id, &next)?;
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
                self.run_changed_layout(g, id, changed)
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
                self.run_changed_layout(g, id, changed)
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
