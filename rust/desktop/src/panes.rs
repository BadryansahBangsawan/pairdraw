//! Split canvas views (`src/app/editor/panes/**`): the split tree, the panes of one document, and
//! where each pane sits in the canvas area.
//!
//! The pane in front is the editor's own view: its page, viewport and selection live in [`App`]
//! as they do with one pane, so everything that edits "the canvas" needs no pane. The other panes
//! are records that take their turn there, for good (`activate_pane`) or for one draw.

use std::collections::HashMap;

use core_editor::e5::pen::PenState;
use core_editor::view::CanvasView;
use scene_graph::types::JsString;
use skia_safe::{Canvas, Rect};

use crate::App;
use crate::shell::prototype::play::Play;
use crate::viewport::Viewport;

/// `MAX_VISIBLE_CANVAS_PANES`.
pub const MAX_VISIBLE_CANVAS_PANES: usize = 4;
/// The pane header's height (`h-8`), shown only beside other panes.
pub const PANE_HEADER_HEIGHT: f64 = 32.0;
/// Between two panes of the app's own frame, and their corners.
const PANE_GAP: f64 = 8.0;
const PANE_RADIUS: f64 = 24.0;
/// The splitter panels' `min-size`, in percent of their group.
pub const MIN_PANE_SIZE: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitDirection {
    /// Side by side (`Split right`).
    Horizontal,
    /// One above the other (`Split down`).
    Vertical,
}

// -- split-tree.ts ------------------------------------------------------------------------------

/// `CanvasSplitNode`.
#[derive(Clone, Debug, PartialEq)]
pub enum SplitNode {
    Pane(String),
    Split {
        id: String,
        direction: SplitDirection,
        children: Vec<SplitNode>,
        /// Percent of the group each child takes.
        sizes: Vec<f64>,
    },
}

/// `normalizeSplitSizes`: percentages that add up to 100, even ones when `sizes` do not fit.
fn normalize_split_sizes(length: usize, sizes: &[f64]) -> Vec<f64> {
    if sizes.len() != length || !sizes.iter().all(|size| size.is_finite() && *size > 0.0) {
        return vec![100.0 / length as f64; length];
    }
    let total: f64 = sizes.iter().sum();
    sizes.iter().map(|size| (size / total) * 100.0).collect()
}

/// `calculateDeltaPercentage` of the splitter (reka-ui) for a key on a seam: how far it moves the
/// seam, in percent of the split. `None` for a key the seam leaves alone, `Some(0.0)` for an
/// arrow across the split, which it takes and ignores.
pub fn seam_key_step(key: &str, shift: bool, direction: SplitDirection) -> Option<f64> {
    let arrow = if shift { 100.0 } else { 10.0 };
    let along = |own: SplitDirection, step: f64| if own == direction { step } else { 0.0 };
    Some(match key {
        "ArrowLeft" => along(SplitDirection::Horizontal, -arrow),
        "ArrowRight" => along(SplitDirection::Horizontal, arrow),
        "ArrowUp" => along(SplitDirection::Vertical, -arrow),
        "ArrowDown" => along(SplitDirection::Vertical, arrow),
        "Home" => -100.0,
        "End" => 100.0,
        _ => return None,
    })
}

impl SplitNode {
    /// `leafPaneIds`: the panes, left to right and top to bottom.
    pub fn leaf_pane_ids(&self) -> Vec<&str> {
        match self {
            SplitNode::Pane(id) => vec![id],
            SplitNode::Split { children, .. } => {
                children.iter().flat_map(SplitNode::leaf_pane_ids).collect()
            }
        }
    }

    /// `paneCount`.
    pub fn pane_count(&self) -> usize {
        match self {
            SplitNode::Pane(_) => 1,
            SplitNode::Split { children, .. } => children.iter().map(SplitNode::pane_count).sum(),
        }
    }

    /// `splitPaneNode`: `new_pane` beside `pane`, each with half its room.
    fn split_pane(
        self,
        pane: &str,
        new_pane: &str,
        split: &str,
        direction: SplitDirection,
    ) -> SplitNode {
        match self {
            SplitNode::Pane(id) if id == pane => SplitNode::Split {
                id: split.to_owned(),
                direction,
                children: vec![SplitNode::Pane(id), SplitNode::Pane(new_pane.to_owned())],
                sizes: vec![50.0, 50.0],
            },
            SplitNode::Pane(_) => self,
            SplitNode::Split {
                id,
                direction: own,
                children,
                sizes,
            } => SplitNode::Split {
                id,
                direction: own,
                sizes: normalize_split_sizes(children.len(), &sizes),
                children: children
                    .into_iter()
                    .map(|child| child.split_pane(pane, new_pane, split, direction))
                    .collect(),
            },
        }
    }

    /// `closePaneNode`: without `pane`; a split left with one child becomes that child.
    fn close_pane(self, pane: &str) -> Option<SplitNode> {
        match self {
            SplitNode::Pane(ref id) => (id != pane).then_some(self),
            SplitNode::Split {
                id,
                direction,
                children,
                ..
            } => {
                let mut children: Vec<SplitNode> = children
                    .into_iter()
                    .filter_map(|child| child.close_pane(pane))
                    .collect();
                if children.len() <= 1 {
                    return children.pop();
                }
                Some(SplitNode::Split {
                    id,
                    direction,
                    sizes: normalize_split_sizes(children.len(), &[]),
                    children,
                })
            }
        }
    }

    /// `updateSplitSizes`: sizes that do not fit the split are ignored.
    fn update_split_sizes(&mut self, split: &str, next: &[f64]) {
        let SplitNode::Split {
            id,
            children,
            sizes,
            ..
        } = self
        else {
            return;
        };
        if id == split {
            if next.len() == children.len()
                && next.iter().all(|size| size.is_finite() && *size > 0.0)
            {
                *sizes = normalize_split_sizes(children.len(), next);
            }
            return;
        }
        for child in children {
            child.update_split_sizes(split, next);
        }
    }
}

// -- origin.ts ----------------------------------------------------------------------------------

/// Where each canvas sat when it last drew, by pane id: one map per window, as TS keeps one per
/// page, so the documents of a window share it.
pub type PaneOrigins = HashMap<String, (f64, f64)>;

/// `trackCanvasOrigin`: how far the pane must pan so the drawing stays where it was now that its
/// canvas sits at `origin`, or `None` when there is nothing to carry.
fn track_canvas_origin(
    origins: &mut PaneOrigins,
    pane: &str,
    origin: (f64, f64),
) -> Option<(f64, f64)> {
    let previous = origins.insert(pane.to_owned(), origin)?;
    let shift = (previous.0 - origin.0, previous.1 - origin.1);
    (shift != (0.0, 0.0)).then_some(shift)
}

// -- layout -------------------------------------------------------------------------------------

/// A rectangle in the canvas area, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaneRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PaneRect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// Its edges on whole pixels, as `sizeCanvas` places a canvas.
    fn snapped(self) -> Self {
        let (x, y) = (self.x.round(), self.y.round());
        PaneRect {
            x,
            y,
            width: (self.x + self.width).round() - x,
            height: (self.y + self.height).round() - y,
        }
    }
}

/// A pane on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneFrame {
    pub id: String,
    pub active: bool,
    /// The whole pane, its header included.
    pub frame: PaneRect,
    /// What its canvas covers.
    pub canvas: PaneRect,
}

/// The seam between two panes that resizes them.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitHandle {
    pub split: String,
    pub direction: SplitDirection,
    /// The split's own room, which the sizes are percentages of.
    pub group: PaneRect,
    /// The percentage before the seam.
    pub before: f64,
}

/// Cuts `area` as `node` says. Only the panes themselves go to whole pixels, so nested splits do
/// not add up their rounding.
fn lay_out(
    node: &SplitNode,
    area: PaneRect,
    panes: &mut Vec<(String, PaneRect)>,
    handles: &mut Vec<SplitHandle>,
) {
    let (id, direction, children, sizes) = match node {
        SplitNode::Pane(id) => {
            panes.push((id.clone(), area.snapped()));
            return;
        }
        SplitNode::Split {
            id,
            direction,
            children,
            sizes,
        } => (id, *direction, children, sizes),
    };
    let mut before = 0.0;
    for (index, (child, size)) in children.iter().zip(sizes).enumerate() {
        let after = before + size;
        let cut = |length: f64, percent: f64| length * percent / 100.0;
        let last = index + 1 == children.len();
        let rect = match direction {
            SplitDirection::Horizontal => {
                let start = cut(area.width, before);
                let end = if last {
                    area.width
                } else {
                    cut(area.width, after)
                };
                PaneRect {
                    x: area.x + start,
                    width: end - start,
                    ..area
                }
            }
            SplitDirection::Vertical => {
                let start = cut(area.height, before);
                let end = if last {
                    area.height
                } else {
                    cut(area.height, after)
                };
                PaneRect {
                    y: area.y + start,
                    height: end - start,
                    ..area
                }
            }
        };
        lay_out(child, rect, panes, handles);
        if !last {
            handles.push(SplitHandle {
                split: id.clone(),
                direction,
                group: area,
                before: after,
            });
        }
        before = after;
    }
}

// -- registry.ts --------------------------------------------------------------------------------

/// The view a pane beside the active one keeps (`CanvasPaneState`).
struct PaneView {
    page_id: JsString,
    viewport: Viewport,
    selected_ids: Vec<JsString>,
    entered_container_id: Option<JsString>,
    /// The path being drawn with the pen (`penState`).
    pen: Option<PenState>,
    canvas_view: CanvasView,
    /// The prototype this pane plays.
    play: Option<Box<Play>>,
}

/// The panes of one document.
pub struct Panes {
    tree: SplitNode,
    active: String,
    /// Every pane but the active one, whose view is the editor's.
    others: HashMap<String, PaneView>,
    next_pane: u32,
    next_split: u32,
    /// The canvas area the panes share.
    area: (f64, f64),
    /// Where several panes stand in it, apart and with round corners. Without one they share all of it, seam to seam
    /// under a header each, as in the web app.
    framed: Option<PaneRect>,
    /// The view the document was opened with, fitted between the panels; none until the window has done that.
    opened_at: Option<(f64, f64, f64)>,
}

impl Panes {
    pub(crate) fn new(width: f64, height: f64) -> Self {
        Panes {
            tree: SplitNode::Pane("pane-1".to_owned()),
            active: "pane-1".to_owned(),
            others: HashMap::new(),
            next_pane: 2,
            next_split: 1,
            area: (width, height),
            framed: None,
            opened_at: None,
        }
    }

    fn layout(&self) -> (Vec<PaneFrame>, Vec<SplitHandle>) {
        let area = PaneRect {
            x: 0.0,
            y: 0.0,
            width: self.area.0,
            height: self.area.1,
        };
        let (mut rects, mut handles) = (Vec::new(), Vec::new());
        let framed = self.framed.filter(|_| self.tree.pane_count() > 1);
        // Half of the gap between two panes lies in each of them.
        let half = PANE_GAP / 2.0;
        let shared = framed.map_or(area, |frame| PaneRect {
            x: frame.x - half,
            y: frame.y - half,
            width: frame.width + PANE_GAP,
            height: frame.height + PANE_GAP,
        });
        lay_out(&self.tree, shared, &mut rects, &mut handles);
        if framed.is_some() {
            for (_, rect) in &mut rects {
                rect.x += half;
                rect.y += half;
                rect.width = (rect.width - PANE_GAP).max(1.0);
                rect.height = (rect.height - PANE_GAP).max(1.0);
            }
        }
        // One pane is the canvas area as it is.
        if let [(_, only)] = rects.as_mut_slice() {
            *only = area;
        }
        let header = if rects.len() > 1 && framed.is_none() {
            PANE_HEADER_HEIGHT
        } else {
            0.0
        };
        let frames = rects
            .into_iter()
            .map(|(id, frame)| PaneFrame {
                active: id == self.active,
                id,
                canvas: PaneRect {
                    y: frame.y + header,
                    // A canvas has a size however small its pane gets.
                    width: frame.width.max(1.0),
                    height: (frame.height - header).max(1.0),
                    ..frame
                },
                frame,
            })
            .collect();
        (frames, handles)
    }
}

impl App {
    /// `visiblePaneCount`.
    pub fn visible_pane_count(&self) -> usize {
        self.panes.tree.pane_count()
    }

    /// `activePaneId`.
    pub fn active_pane_id(&self) -> &str {
        &self.panes.active
    }

    /// Every pane, left to right and top to bottom.
    pub fn pane_frames(&self) -> Vec<PaneFrame> {
        self.panes.layout().0
    }

    pub fn split_handles(&self) -> Vec<SplitHandle> {
        self.panes.layout().1
    }

    /// The active pane's canvas in the canvas area.
    pub fn active_canvas(&self) -> PaneRect {
        self.pane_frames()
            .into_iter()
            .find(|pane| pane.active)
            .map(|pane| pane.canvas)
            .unwrap_or_default()
    }

    /// The canvas area all panes share.
    pub fn canvas_area(&self) -> (f64, f64) {
        self.panes.area
    }

    /// The pane whose canvas is at a point of the canvas area.
    pub fn pane_at(&self, x: f64, y: f64) -> Option<PaneFrame> {
        self.pane_frames()
            .into_iter()
            .find(|pane| pane.canvas.contains(x, y))
    }

    /// The page and zoom a pane shows.
    pub fn pane_view(&self, pane: &str) -> Option<(&JsString, &Viewport)> {
        if pane == self.panes.active {
            return Some((&self.page_id, &self.viewport));
        }
        self.panes
            .others
            .get(pane)
            .map(|view| (&view.page_id, &view.viewport))
    }

    /// Exchanges the editor's view with a pane's.
    fn swap_view(&mut self, view: &mut PaneView) {
        std::mem::swap(&mut self.page_id, &mut view.page_id);
        std::mem::swap(&mut self.viewport, &mut view.viewport);
        let state = &mut self.editor.state;
        std::mem::swap(&mut state.selected_ids, &mut view.selected_ids);
        std::mem::swap(
            &mut state.entered_container_id,
            &mut view.entered_container_id,
        );
        self.editor.swap_pen(&mut view.pen);
        std::mem::swap(&mut self.editor.view.canvas_view, &mut view.canvas_view);
        std::mem::swap(&mut self.play, &mut view.play);
    }

    /// `cleanupInteractions`: what the hand was doing in the active pane ends before another one
    /// takes over. Typing is kept, a drag is dropped.
    fn leave_active_pane(&mut self) -> Result<(), String> {
        self.commit_text()?;
        if self.input.dragging() {
            self.input
                .cancel(&mut self.editor, self.document.graph_mut())?;
        }
        if self.editor.is_viewport_tweening() {
            self.editor.stop_viewport_tween(true);
            self.pull_editor_view();
        }
        self.gesture_ended();
        self.input.leave(&mut self.editor);
        Ok(())
    }

    /// Another document comes to the front: as `leave_active_pane`, and the nudges still waiting
    /// to become a step become one.
    pub(crate) fn leave_document(&mut self) -> Result<(), String> {
        self.leave_active_pane()?;
        self.editor.flush_nudge(self.document.graph_mut())
    }

    /// The editor takes over the view now in its fields.
    fn show_active_view(&mut self) {
        self.editor.state.current_page_id = self.page_id.clone();
        self.sync_view();
        let _ = self.render.prepare(self.document.graph(), &self.page_id);
        self.dirty = true;
    }

    /// `setActivePane`. Returns whether `pane` is in front now.
    pub fn activate_pane(&mut self, pane: &str) -> Result<bool, String> {
        if pane == self.panes.active {
            return Ok(true);
        }
        if !self.panes.others.contains_key(pane) {
            return Ok(false);
        }
        self.leave_active_pane()?;
        if let Some(mut view) = self.panes.others.remove(pane) {
            self.swap_view(&mut view);
            let left = std::mem::replace(&mut self.panes.active, pane.to_owned());
            self.panes.others.insert(left, view);
            self.show_active_view();
        }
        Ok(true)
    }

    /// `splitPane`: a copy of `pane`'s view beside it, in front, with nothing selected. `false`
    /// at the most panes a window shows.
    pub fn split_pane(&mut self, pane: &str, direction: SplitDirection) -> Result<bool, String> {
        if self.visible_pane_count() >= MAX_VISIBLE_CANVAS_PANES {
            return Ok(false);
        }
        let Some((page_id, viewport)) = self
            .pane_view(pane)
            .map(|(page_id, viewport)| (page_id.clone(), *viewport))
        else {
            return Ok(false);
        };
        let id = format!("pane-{}", self.panes.next_pane);
        let split = format!("split-{}", self.panes.next_split);
        self.panes.next_pane += 1;
        self.panes.next_split += 1;
        self.panes.others.insert(
            id.clone(),
            PaneView {
                page_id,
                viewport,
                selected_ids: Vec::new(),
                entered_container_id: None,
                pen: None,
                // A new canvas edits; a preview belongs to the canvas that started it.
                canvas_view: CanvasView::Edit,
                play: None,
            },
        );
        let tree = std::mem::replace(&mut self.panes.tree, SplitNode::Pane(String::new()));
        self.panes.tree = tree.split_pane(pane, &id, &split, direction);
        let activated = self.activate_pane(&id);
        self.size_panes();
        activated
    }

    /// `closePane`: the last pane stays; when the active one goes, the first takes over.
    pub fn close_pane(&mut self, pane: &str) -> Result<bool, String> {
        if self.visible_pane_count() <= 1 || self.pane_view(pane).is_none() {
            return Ok(false);
        }
        let Some(tree) = self.panes.tree.clone().close_pane(pane) else {
            return Ok(false);
        };
        if pane == self.panes.active
            && let Some(next) = tree.leaf_pane_ids().first()
        {
            self.activate_pane(next)?;
        }
        self.panes.tree = tree;
        self.panes.others.remove(pane);
        self.size_panes();
        Ok(true)
    }

    /// `setSplitSizes`.
    pub fn set_split_sizes(&mut self, split: &str, sizes: &[f64]) {
        self.panes.tree.update_split_sizes(split, sizes);
        self.size_panes();
    }

    /// `shiftPane`: moves what a pane shows by as many screen pixels.
    pub fn shift_pane(&mut self, pane: &str, dx: f64, dy: f64) {
        if pane == self.panes.active {
            self.viewport.pan(dx, dy);
            self.sync_view();
        } else if let Some(view) = self.panes.others.get_mut(pane) {
            view.viewport.pan(dx, dy);
        } else {
            return;
        }
        self.dirty = true;
    }

    /// The canvas area moved on screen by `(-dx, -dy)`: every pane's drawing stays where it was.
    pub fn shift_panes(&mut self, dx: f64, dy: f64) {
        for pane in self.pane_frames() {
            self.shift_pane(&pane.id, dx, dy);
        }
    }

    /// Pans every pane whose canvas moved in the canvas area, so its drawing stays where it was.
    pub fn carry_pane_origins(&mut self, origins: &mut PaneOrigins) {
        for pane in self.pane_frames() {
            if let Some((dx, dy)) =
                track_canvas_origin(origins, &pane.id, (pane.canvas.x, pane.canvas.y))
            {
                self.shift_pane(&pane.id, dx, dy);
            }
        }
    }

    /// The canvas area's size changed.
    pub(crate) fn set_canvas_area(&mut self, width: f64, height: f64) {
        self.panes.area = (width, height);
        self.size_panes();
    }

    /// What floats over a playing prototype at the top of its pane and at the bottom: the islands and the dock of its
    /// screens, or the pill of a pane beside others. Nothing in the web app's frame.
    pub(crate) fn stage_margins(&self) -> (f64, f64) {
        if self.panes.framed.is_none() {
            (0.0, 0.0)
        } else if self.visible_pane_count() == 1 {
            (78.0, 104.0)
        } else {
            (60.0, 16.0)
        }
    }

    /// Whether the view is still to be fitted: right after opening, and at a new window size as long as nobody moved it.
    pub(crate) fn wants_fit(&self, resized: bool) -> bool {
        match self.panes.opened_at {
            None => true,
            Some(place) => resized && self.panes.framed.is_some() && place == self.place(),
        }
    }

    pub(crate) fn fitted(&mut self) {
        self.panes.opened_at = Some(self.place());
    }

    fn place(&self) -> (f64, f64, f64) {
        (self.viewport.pan_x, self.viewport.pan_y, self.viewport.zoom)
    }

    /// The web app's panes again, seam to seam over the whole canvas.
    pub(crate) fn unframe_panes(&mut self) {
        self.panes.framed = None;
        self.size_panes();
    }

    /// Where several panes stand in the canvas area.
    pub(crate) fn frame_panes(&mut self, frame: PaneRect) {
        if self.panes.framed != Some(frame) {
            self.panes.framed = Some(frame);
            if self.visible_pane_count() > 1 {
                self.size_panes();
            }
        }
    }

    /// Gives every pane's viewport the size of its canvas (`resizePane`).
    fn size_panes(&mut self) {
        for pane in self.pane_frames() {
            let viewport = if pane.active {
                &mut self.viewport
            } else if let Some(view) = self.panes.others.get_mut(&pane.id) {
                &mut view.viewport
            } else {
                continue;
            };
            viewport.set_size(pane.canvas.width, pane.canvas.height);
        }
        self.dirty = true;
        // Every stage fits its frame to the new size.
        let _ = self.each_play(App::resize_play);
    }

    /// Runs `run` with each pane that plays a prototype in front for a moment.
    pub(crate) fn each_play(
        &mut self,
        run: impl Fn(&mut App) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut result = if self.play.is_some() {
            run(self)
        } else {
            Ok(())
        };
        let playing: Vec<String> = (self.panes.others.iter())
            .filter(|(_, view)| view.play.is_some())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &playing {
            let Some(mut view) = self.panes.others.remove(id) else {
                continue;
            };
            self.swap_view(&mut view);
            result = result.and(run(self));
            self.swap_view(&mut view);
            self.panes.others.insert(id.clone(), view);
        }
        if !playing.is_empty() {
            self.sync_editor_view();
        }
        result
    }

    /// The prototypes that play, the active pane's and the others'.
    pub(crate) fn plays(&self) -> impl Iterator<Item = &Play> {
        let others = self.panes.others.values();
        (self.play.as_deref().into_iter()).chain(others.filter_map(|view| view.play.as_deref()))
    }

    /// Takes over the panes of the document this one replaces (a reload from disk): each shows
    /// its page again, or the first page when that is gone, and nothing is selected.
    pub(crate) fn adopt_panes(&mut self, mut panes: Panes) {
        for view in panes.others.values_mut() {
            if let Err(error) = self.prepare_page(&view.page_id) {
                eprintln!("Could not read the page: {error}");
            }
            view.selected_ids.clear();
            view.entered_container_id = None;
            view.pen = None;
            view.canvas_view = CanvasView::Edit;
            view.play = None;
            if self.document.graph().node(&view.page_id).is_none() {
                view.page_id = self.page_id.clone();
                view.viewport = self.viewport;
            }
        }
        self.panes = panes;
        self.size_panes();
    }

    /// The other panes whose page is gone show the page in front.
    pub(crate) fn replace_gone_panes(&mut self) {
        let App {
            panes,
            document,
            page_id,
            viewport,
            ..
        } = self;
        let gone = |page: &JsString| document.graph().node(page).is_none();
        if gone(page_id) {
            return;
        }
        for view in panes.others.values_mut().filter(|view| gone(&view.page_id)) {
            view.page_id = page_id.clone();
            view.viewport = *viewport;
            view.selected_ids.clear();
            view.entered_container_id = None;
            view.pen = None;
            view.canvas_view = CanvasView::Edit;
            view.play = None;
        }
    }

    /// Draws every pane into the canvas area's surface at `dpr`, each in its own rectangle.
    pub fn draw_panes(&mut self, canvas: &Canvas, dpr: f64, overlays: bool) {
        self.catch_up();
        let frames = self.pane_frames();
        let shown: Vec<&str> = frames.iter().map(|pane| pane.id.as_str()).collect();
        self.render.keep_only(&shown);
        let round = self.panes.framed.is_some() && frames.len() > 1;
        if round {
            let behind = crate::render::shown_page_color(self.document.graph(), &self.page_id);
            canvas.clear(skia_safe::Color4f::new(
                behind.r as f32,
                behind.g as f32,
                behind.b as f32,
                1.0,
            ));
        }
        for pane in frames {
            let mut view = if pane.active {
                None
            } else {
                self.panes.others.remove(&pane.id)
            };
            // The pointer, the marquee and the text being typed belong to the active pane.
            let input = view.as_ref().map(|_| std::mem::take(&mut self.input));
            let marquee = view.as_ref().and_then(|_| self.editor.view.marquee.take());
            if let Some(view) = view.as_mut() {
                self.swap_view(view);
            }
            self.draw_pane(canvas, &pane, dpr, overlays, round);
            if let Some(mut view) = view {
                self.swap_view(&mut view);
                self.panes.others.insert(pane.id, view);
            }
            if let Some(input) = input {
                self.input = input;
                self.editor.view.marquee = marquee;
            }
        }
    }

    /// The CPU raster of the whole canvas area at `scale` pixels per logical pixel.
    pub fn render_panes_rgba(
        &mut self,
        scale: f64,
        overlays: bool,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        let (width, height) = self.canvas_area();
        let pixels = |length: f64| (length * scale).round().max(1.0) as u32;
        crate::render::raster(pixels(width), pixels(height), |canvas| {
            self.draw_panes(canvas, scale, overlays);
        })
    }

    fn draw_pane(
        &mut self,
        canvas: &Canvas,
        pane: &PaneFrame,
        dpr: f64,
        overlays: bool,
        round: bool,
    ) {
        let rect = pane.canvas;
        let device = |value: f64| (value * dpr).round();
        let (left, top) = (device(rect.x), device(rect.y));
        let width = (device(rect.x + rect.width) - left).max(1.0);
        let height = (device(rect.y + rect.height) - top).max(1.0);
        let screen = overlays.then(|| self.screen_state(dpr, width as u32, height as u32));
        canvas.save();
        let bounds = Rect::from_xywh(left as f32, top as f32, width as f32, height as f32);
        if round {
            let radius = (PANE_RADIUS * dpr) as f32;
            canvas.clip_rrect(
                skia_safe::RRect::new_rect_xy(bounds, radius, radius),
                None,
                true,
            );
        } else {
            canvas.clip_rect(bounds, None, false);
        }
        canvas.translate((left as f32, top as f32));
        let App {
            document,
            render,
            page_id,
            viewport,
            play,
            replay,
            ..
        } = self;
        let play = play.as_deref();
        let (graph, render, screen) = match replay {
            Some(replay) => {
                let (graph, render) = replay.picture();
                (graph, render, None)
            }
            None => (document.graph(), render, screen),
        };
        let size = (width as i32, height as i32);
        let staged = render.draw_pane(canvas, graph, page_id, viewport, dpr, play, &pane.id, size);
        if let Some(screen) = screen.filter(|_| !staged) {
            render.draw_overlays_in(canvas, graph, &screen, (left as i32, top as i32), size);
        }
        canvas.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(id: &str) -> SplitNode {
        SplitNode::Pane(id.to_owned())
    }

    fn blank() -> App {
        let mut app = App::blank(800.0, 600.0, None).expect("a blank document");
        (app.viewport.pan_x, app.viewport.pan_y) = (0.0, 0.0);
        app
    }

    // `canvas split tree`

    #[test]
    fn a_seam_takes_the_arrows_along_its_split_and_home_and_end() {
        use SplitDirection::{Horizontal, Vertical};
        let step = |key, shift, direction| seam_key_step(key, shift, direction);
        assert_eq!(step("ArrowRight", false, Horizontal), Some(10.0));
        assert_eq!(step("ArrowLeft", false, Horizontal), Some(-10.0));
        assert_eq!(step("ArrowDown", false, Vertical), Some(10.0));
        assert_eq!(step("ArrowUp", true, Vertical), Some(-100.0));
        assert_eq!(step("ArrowUp", false, Horizontal), Some(0.0));
        assert_eq!(step("Home", false, Vertical), Some(-100.0));
        assert_eq!(step("End", false, Horizontal), Some(100.0));
        assert_eq!(step("a", false, Horizontal), None);
    }

    #[test]
    fn splits_panes_and_collapses_one_child_parents() {
        let split = pane("a").split_pane("a", "b", "split-1", SplitDirection::Horizontal);
        assert_eq!(split.pane_count(), 2);
        assert_eq!(split.leaf_pane_ids(), ["a", "b"]);
        assert_eq!(split.close_pane("a"), Some(pane("b")));
    }

    #[test]
    fn normalizes_valid_sizes_and_rejects_invalid_updates() {
        let split = pane("a").split_pane("a", "b", "split-1", SplitDirection::Vertical);
        assert_eq!(normalize_split_sizes(2, &[1.0, 3.0]), [25.0, 75.0]);
        let mut resized = split.clone();
        resized.update_split_sizes("split-1", &[30.0, 70.0]);
        assert!(
            matches!(&resized, SplitNode::Split { sizes, .. } if *sizes == [30.0, 70.0]),
            "{resized:?}"
        );
        let mut refused = split.clone();
        refused.update_split_sizes("split-1", &[100.0]);
        refused.update_split_sizes("split-1", &[0.0, 100.0]);
        refused.update_split_sizes("split-1", &[f64::NAN, 100.0]);
        assert_eq!(refused, split);
    }

    #[test]
    fn a_nested_split_shares_its_pane_s_room() {
        let tree = pane("a")
            .split_pane("a", "b", "split-1", SplitDirection::Horizontal)
            .split_pane("b", "c", "split-2", SplitDirection::Vertical);
        let area = PaneRect {
            x: 0.0,
            y: 0.0,
            width: 1001.0,
            height: 600.0,
        };
        let (mut panes, mut handles) = (Vec::new(), Vec::new());
        lay_out(&tree, area, &mut panes, &mut handles);
        let rect = |x, y, width, height| PaneRect {
            x,
            y,
            width,
            height,
        };
        assert_eq!(
            panes,
            [
                ("a".to_owned(), rect(0.0, 0.0, 501.0, 600.0)),
                ("b".to_owned(), rect(501.0, 0.0, 500.0, 300.0)),
                ("c".to_owned(), rect(501.0, 300.0, 500.0, 300.0)),
            ]
        );
        let seams: Vec<&str> = handles.iter().map(|handle| handle.split.as_str()).collect();
        assert_eq!(seams, ["split-1", "split-2"]);
        assert_eq!(handles[1].group, rect(500.5, 0.0, 500.5, 600.0));
    }

    #[test]
    fn four_panes_in_a_row_start_where_the_browser_puts_them() {
        let split = |tree: SplitNode, of, id, split| {
            tree.split_pane(of, id, split, SplitDirection::Horizontal)
        };
        let tree = split(pane("a"), "a", "b", "split-1");
        let tree = split(tree, "b", "c", "split-2");
        let tree = split(tree, "c", "d", "split-3");
        let area = PaneRect {
            x: 0.0,
            y: 0.0,
            width: 1014.0,
            height: 756.0,
        };
        let (mut panes, mut handles) = (Vec::new(), Vec::new());
        lay_out(&tree, area, &mut panes, &mut handles);
        // 266 + these: 773, 1027 and 1153 in `ts-light-pane-menu-max.png`.
        let starts: Vec<f64> = panes.iter().map(|(_, rect)| rect.x).collect();
        assert_eq!(starts, [0.0, 507.0, 761.0, 887.0]);
        let end = panes.last().map(|(_, rect)| rect.x + rect.width);
        assert_eq!(end, Some(1014.0));
    }

    // `canvas pane registry`

    #[test]
    fn a_split_clones_the_view_without_the_selection() {
        let mut app = blank();
        app.add_rectangle(10.0, 10.0, 50.0, 50.0)
            .expect("a rectangle");
        let page = app.page_id.clone();
        let selected = app
            .document
            .graph()
            .node(&page)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        assert_eq!(selected.len(), 1);
        app.editor.state.selected_ids = selected.clone();
        app.editor
            .set_overlay_id("setHoveredNode", Some(selected[0].clone()));

        assert_eq!(
            app.split_pane("pane-1", SplitDirection::Horizontal),
            Ok(true)
        );
        assert_eq!(app.active_pane_id(), "pane-2");
        assert_eq!(app.page_id, page);
        assert!(app.editor.state.selected_ids.is_empty());
        assert_eq!(app.editor.view.hovered_node_id, None);
        assert_eq!(app.visible_pane_count(), 2);

        app.pan(120.0, 0.0);
        assert_eq!(app.activate_pane("pane-1"), Ok(true));
        assert_eq!(
            app.pane_view("pane-2").map(|(_, view)| view.pan_x),
            Some(120.0)
        );
        assert_eq!(app.editor.state.selected_ids, selected);
        assert_eq!(app.viewport.pan_x, 0.0);
        assert_eq!(app.activate_pane("pane-9"), Ok(false));
    }

    #[test]
    fn refuses_the_last_close_and_enforces_the_pane_cap() {
        let mut app = blank();
        assert_eq!(app.close_pane("pane-1"), Ok(false));
        while app.visible_pane_count() < MAX_VISIBLE_CANVAS_PANES {
            let active = app.active_pane_id().to_owned();
            assert_eq!(
                app.split_pane(&active, SplitDirection::Horizontal),
                Ok(true)
            );
        }
        let active = app.active_pane_id().to_owned();
        assert_eq!(app.split_pane(&active, SplitDirection::Vertical), Ok(false));
    }

    #[test]
    fn closing_the_active_pane_brings_the_first_one_forward() {
        let mut app = blank();
        assert_eq!(app.split_pane("pane-1", SplitDirection::Vertical), Ok(true));
        assert_eq!(app.viewport.height, 268.0);
        assert_eq!(app.close_pane("pane-2"), Ok(true));
        assert_eq!(app.active_pane_id(), "pane-1");
        assert_eq!((app.viewport.width, app.viewport.height), (800.0, 600.0));
        assert_eq!(app.active_canvas().y, 0.0);
    }

    // `canvas pane shifts`

    #[test]
    fn shifts_the_active_view_and_the_others_through_their_records() {
        let mut app = blank();
        assert_eq!(
            app.split_pane("pane-1", SplitDirection::Horizontal),
            Ok(true)
        );
        assert_eq!(app.activate_pane("pane-1"), Ok(true));
        app.pan(40.0, 30.0);

        app.shift_pane("pane-1", 230.0, 0.0);
        assert_eq!((app.viewport.pan_x, app.viewport.pan_y), (270.0, 30.0));
        app.dirty = false;
        app.shift_pane("pane-2", -12.0, 8.0);
        let second = app
            .pane_view("pane-2")
            .map(|(_, view)| (view.pan_x, view.pan_y));
        assert_eq!(second, Some((-12.0, 8.0)));
        assert_eq!((app.viewport.pan_x, app.viewport.pan_y), (270.0, 30.0));
        assert!(app.dirty);
    }

    #[test]
    fn shifts_nothing_for_a_pane_that_closed() {
        let mut app = blank();
        assert_eq!(
            app.split_pane("pane-1", SplitDirection::Horizontal),
            Ok(true)
        );
        assert_eq!(app.close_pane("pane-2"), Ok(true));
        let before = app.viewport;
        app.shift_pane("pane-2", 230.0, 0.0);
        assert_eq!(app.viewport, before);
    }

    // `canvas origin carry`; the presentation case has no presentation to stage here.

    #[test]
    fn records_the_first_mount_without_panning() {
        let mut origins = PaneOrigins::new();
        assert_eq!(
            track_canvas_origin(&mut origins, "first", (266.0, 44.0)),
            None
        );
        assert_eq!(
            track_canvas_origin(&mut origins, "first", (266.0, 44.0)),
            None
        );
    }

    #[test]
    fn pans_by_how_far_a_remount_moved_the_canvas() {
        let mut origins = PaneOrigins::new();
        track_canvas_origin(&mut origins, "remount", (266.0, 44.0));
        assert_eq!(
            track_canvas_origin(&mut origins, "remount", (0.0, 0.0)),
            Some((266.0, 44.0))
        );
        assert_eq!(
            track_canvas_origin(&mut origins, "remount", (266.0, 44.0)),
            Some((-266.0, -44.0))
        );
    }

    #[test]
    fn a_split_keeps_the_first_pane_s_drawing_under_its_new_header() {
        let mut app = blank();
        let mut origins = PaneOrigins::new();
        app.carry_pane_origins(&mut origins);
        assert_eq!(
            app.split_pane("pane-1", SplitDirection::Horizontal),
            Ok(true)
        );
        app.carry_pane_origins(&mut origins);
        let pan = |app: &App, id: &str| app.pane_view(id).map(|(_, v)| (v.pan_x, v.pan_y));
        assert_eq!(pan(&app, "pane-1"), Some((0.0, -PANE_HEADER_HEIGHT)));
        assert_eq!(pan(&app, "pane-2"), Some((0.0, 0.0)));
        // The seam moves right by 80: the second canvas starts there, its drawing stays.
        app.set_split_sizes("split-1", &[60.0, 40.0]);
        app.carry_pane_origins(&mut origins);
        assert_eq!(pan(&app, "pane-2"), Some((-80.0, 0.0)));
    }
}
