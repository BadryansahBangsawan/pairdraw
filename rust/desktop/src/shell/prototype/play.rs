//! Prototype play on the canvas (`src/app/editor/prototype/{stage,scenes,pointer,scroll}.ts`): the
//! session, the timers and the pointer over `core-prototype`, which holds every rule of play itself.
//!
//! Nothing here reads a clock. Each call names its moment, and [`Play::wake`] says when play next has
//! something to do, so a prototype that waits for a click costs nothing.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use app_collab_extras::prototype::scroll::split_wheel;
use app_collab_extras::prototype::viewport::{
    Overflow, Rect, Stage, View, play_fit_area, reveal_pan,
};
use core_editor::e3::viewport::Viewport;
use core_prototype::play::{
    EasingPlayback, PlayAnimation, PlayClick, PlayPointerReaction, PlaySession, ScrollChange,
    Vector, animation_for, ease_playback, effective_reactions, has_pointer_triggers, kind, node_id,
    pointer_path, pointer_reactions, reaction_at, restart_session, scroll_range, shown_frame,
    start_frame, start_session, step, timeout_reactions, transition_ms,
};
use core_prototype::port::proto;
use core_prototype::scenes::{
    BranchOutcome, PlayMemory, PlayRevert, PlayScenes, PlayStep, PlayTimeout, revert_for,
};
use core_prototype::smart_animate::{PlayFrame, SmartAnimation, create_smart_animation};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::node_events::{NodeEventHandlers, NodeEventSubscription};
use scene_graph::types::{
    JsString, PrototypeAction, PrototypeCubicBezier, PrototypeEasingType, PrototypeNavigationType,
    PrototypeTransitionType, PrototypeTriggerType,
};

use super::islands::Islands;
use crate::App;
use crate::render::CanvasRender;

type Outcome<T> = Result<T, String>;

/// How long an animated Scroll to eases (`SCROLL_ANIMATION_MS`, `scenes.ts:25`).
const SCROLL_ANIMATION_MS: f64 = 300.0;
/// How far a press moves before it scrolls instead of clicking (`DRAG_SCROLL_THRESHOLD`,
/// `scroll.ts:12`).
const DRAG_SCROLL_THRESHOLD: f64 = 4.0;
/// The time between two frames of a running animation.
const FRAME_MS: f64 = 16.0;
/// The longest side of the picture a dissolve fades out (`stage.ts:185`).
const SNAPSHOT_SIDE: f64 = 640.0;

/// What one call of play works on: the document as it is now, and the canvas around it.
struct Around<'a> {
    graph: &'a mut Graph,
    page_id: &'a JsString,
    selected: &'a [JsString],
    viewport: &'a mut Viewport,
    render: &'a mut CanvasRender,
    /// The Reset count of the play view (`live.revision`).
    live: f64,
    /// What floats over the stage at its top and under it.
    margins: (f64, f64),
}

/// A Smart animation over the frame it animates into (`usePlaySmartAnimate`).
struct Running {
    animation: SmartAnimation,
    started: f64,
    duration: f64,
}

/// An animated Scroll to (`animate`, `scenes.ts:196`).
struct Tween {
    moves: Vec<ScrollChange>,
    started: f64,
}

/// The frame before a dissolve, fading out over the canvas (`dissolvingFrom`, `stage.ts:62`).
pub struct Dissolve {
    pub image: skia_safe::Image,
    /// Left, top, width and height on the stage when it was taken.
    pub rect: [f64; 4],
    started: f64,
    duration: f64,
    easing: PrototypeEasingType,
    playback: EasingPlayback,
}

/// What a timer runs when it is due.
enum Due {
    /// An After delay reaction of the shown frame (`armTimers`, `stage.ts:271`).
    Frame {
        frame_id: JsString,
        action: PrototypeAction,
    },
    /// An After delay reaction of a layer on screen (`armInstanceTimers`, `scenes.ts:275`).
    Layer {
        key: String,
        root_id: JsString,
        timeout: PlayTimeout,
    },
    /// A Mouse enter or Mouse leave that waits (`runAfterDelay`, `pointer.ts:81`).
    Pointer {
        key: (Crossing, JsString),
        reaction: PlayPointerReaction,
    },
}

struct Timer {
    id: u64,
    at: f64,
    due: Due,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Crossing {
    Enter,
    Leave,
}

/// Which reactions the pointer undoes: those it hovers over, or those it presses.
#[derive(Clone, Copy)]
enum Held {
    Hovering,
    Pressing,
}

/// A press over content that scrolls (`drag`, `scroll.ts:112`).
struct ScrollDrag {
    path: Vec<JsString>,
    x: f64,
    y: f64,
    scrolled: bool,
}

/// What the stage last reacted to: the keys of its Vue watchers.
#[derive(Default)]
struct Seen {
    live: Option<f64>,
    layers: Option<String>,
    tracking: Option<String>,
    pointer: Option<String>,
    frame: Option<String>,
    fit: Option<(Option<JsString>, f64, f64)>,
}

/// One document's playing prototype.
pub struct Play {
    /// Where play is; `None` on a page without frames, which the canvas then shows as it is.
    pub session: Option<PlaySession>,
    /// Why the last variable action could not run, shown until the next action that runs.
    pub refusal: Option<String>,
    /// The editor's pan and zoom, which come back when play ends.
    place: (f64, f64, f64),
    /// `animationsEnabled`: off, a transition cuts.
    motion: bool,
    memory: PlayMemory,
    /// Grows whenever what play shows of a frame changes (`revision`, `scenes.ts:64`).
    revision: u64,
    smart: Option<Running>,
    smart_runs: u64,
    tween: Option<Tween>,
    dissolve: Option<Dissolve>,
    /// How long the transition into the shown frame runs; its After delays wait for its end.
    entering_ms: f64,
    timers: Vec<Timer>,
    next_timer: u64,
    seen: Seen,
    // The pointer (`createPlayPointer`).
    tracking: bool,
    path: Vec<JsString>,
    path_root: Option<JsString>,
    hovering: Vec<PlayRevert>,
    pressing: Vec<PlayRevert>,
    queued_move: Option<(f64, f64)>,
    drag: Option<ScrollDrag>,
    /// The left button went down on the stage, so lifting it is a click.
    pressed: bool,
    /// The layers edits touched since play last looked, and how often that happened.
    edited: Rc<RefCell<Vec<JsString>>>,
    document_edits: u64,
    following: Option<NodeEventSubscription>,
    now: f64,
    repaint: bool,
    /// Opened, and not yet run by a later event.
    fresh: bool,
    /// The controls that run live.
    islands: Islands,
}

/// The copy a canvas draws the shown frame from.
pub struct Shown<'a> {
    pub root_id: JsString,
    pub graph: &'a Graph,
    /// Where the drawing came from and its change count: drawings kept for another are stale.
    pub version: (u8, u64, u64),
    /// The layers that differ from the document; `None` when any may.
    pub touched: Option<&'a indexmap::IndexSet<JsString>>,
}

/// The graph play shows `root_id` from, made if a variable needs it, and the scroll offsets.
fn graph_of<'a>(
    memory: &'a mut PlayMemory,
    document: &'a mut Graph,
    root_id: &JsString,
) -> Outcome<(&'a mut Graph, &'a HashMap<JsString, Vector>)> {
    with_scenes(memory, document, |scenes| {
        scenes.graph_for(root_id).map(|_| ())
    })?;
    let (copy, scroll) = memory.scene_and_scroll(root_id);
    Ok((copy.unwrap_or(document), scroll))
}

fn with_scenes<T>(
    memory: &mut PlayMemory,
    document: &Graph,
    run: impl FnOnce(&mut PlayScenes<'_>) -> T,
) -> T {
    let mut scenes = PlayScenes::resume(document, std::mem::take(memory));
    let done = run(&mut scenes);
    *memory = scenes.suspend();
    done
}

/// A reaction of `source_id` with the transition its action asks for.
fn click_of(source_id: &JsString, action: &PrototypeAction) -> PlayClick {
    PlayClick {
        source_id: source_id.clone(),
        action: action.clone(),
        transition: match action {
            PrototypeAction::PrototypeNodeAction(action) => Some(action.transition.clone()),
            _ => None,
        },
    }
}

fn watch_id(undo: &PlayRevert) -> &JsString {
    match undo {
        PlayRevert::Change { watch_id, .. }
        | PlayRevert::Overlay { watch_id, .. }
        | PlayRevert::Back { watch_id, .. } => watch_id,
    }
}

fn js_ids(ids: &[JsString]) -> JsValue {
    JsValue::Array(ids.iter().map(|id| JsValue::String(id.0.clone())).collect())
}

/// `easingCSS(easing, curve)` as a browser evaluates it: the one place a dissolve's curve is
/// decided, a spring's `ease-out` included.
fn dissolve_curve(
    easing: Option<PrototypeEasingType>,
    curve: Option<&PrototypeCubicBezier>,
) -> Outcome<(PrototypeEasingType, EasingPlayback)> {
    let easing = easing.map_or(JsValue::Undefined, |easing| {
        JsValue::String(easing.as_str().encode_utf16().collect())
    });
    let curve = curve.map_or(JsValue::Undefined, |curve| {
        core_prototype::rt::obj(vec![
            ("x1", JsValue::Number(curve.x1)),
            ("y1", JsValue::Number(curve.y1)),
            ("x2", JsValue::Number(curve.x2)),
            ("y2", JsValue::Number(curve.y2)),
        ])
    });
    let css = match proto::easing_css(&[easing, curve])? {
        JsValue::String(units) => String::from_utf16_lossy(&units),
        _ => String::new(),
    };
    let points: Vec<f64> = css
        .strip_prefix("cubic-bezier(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(|rest| {
            rest.split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let curve = match points.as_slice() {
        [x1, y1, x2, y2] => [*x1, *y1, *x2, *y2],
        _ if css == "linear" => {
            return Ok((PrototypeEasingType::Linear, EasingPlayback::default()));
        }
        // CSS `ease-out`.
        _ => [0.0, 0.0, 0.58, 1.0],
    };
    let [x1, y1, x2, y2] = curve;
    Ok((
        PrototypeEasingType::CustomCubicBezier,
        EasingPlayback {
            curve: Some(PrototypeCubicBezier { x1, x2, y1, y2 }),
            ..EasingPlayback::default()
        },
    ))
}

impl Dissolve {
    /// How much of the earlier frame still shows.
    pub fn opacity(&self, now: f64) -> f64 {
        let progress = if self.duration > 0.0 {
            ((now - self.started) / self.duration).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let eased = ease_playback(Some(self.easing), progress, &self.playback).unwrap_or(progress);
        (1.0 - eased).clamp(0.0, 1.0)
    }
}

impl Play {
    fn new(document: &mut Graph, place: (f64, f64, f64), motion: bool, now: f64) -> Self {
        let edited = Rc::new(RefCell::new(Vec::new()));
        let (created, updated, deleted) =
            (Rc::clone(&edited), Rc::clone(&edited), Rc::clone(&edited));
        let following = document.on_node_events(NodeEventHandlers {
            created: Some(Box::new(move |node| {
                created.borrow_mut().push(node_id(node));
            })),
            updated: Some(Box::new(move |id, _| updated.borrow_mut().push(id.clone()))),
            deleted: Some(Box::new(move |id, parent| {
                let mut ids = deleted.borrow_mut();
                ids.push(id.clone());
                ids.extend(parent.cloned());
            })),
            ..NodeEventHandlers::default()
        });
        Play {
            session: None,
            refusal: None,
            place,
            motion,
            memory: PlayMemory::default(),
            revision: 0,
            smart: None,
            smart_runs: 0,
            tween: None,
            dissolve: None,
            entering_ms: 0.0,
            timers: Vec::new(),
            next_timer: 0,
            seen: Seen::default(),
            tracking: false,
            path: Vec::new(),
            path_root: None,
            hovering: Vec::new(),
            pressing: Vec::new(),
            queued_move: None,
            drag: None,
            pressed: false,
            edited,
            document_edits: 0,
            following: Some(following),
            now,
            repaint: true,
            fresh: true,
            islands: Islands::default(),
        }
    }

    // -- What the canvas draws ------------------------------------------------------------------

    /// The frame the canvas shows alone, and the graph it shows it from: a running Smart animation,
    /// play's copy of a frame it changed, or the document.
    pub fn shown<'a>(&'a self, document: &'a Graph) -> Option<Shown<'a>> {
        let root_id = shown_frame(self.session.as_ref()?);
        if let Some((_, graph)) = self.islands.shown().find(|(id, _)| **id == root_id) {
            return Some(Shown {
                root_id,
                graph,
                version: (3, self.islands.revision(), 0),
                touched: None,
            });
        }
        if let Some(running) = &self.smart
            && running.animation.root_id == root_id
        {
            return Some(Shown {
                root_id,
                graph: &running.animation.graph,
                version: (2, self.smart_runs, running.animation.revision),
                touched: Some(&running.animation.touched),
            });
        }
        if let Some(scene) = self.memory.views().get(&root_id) {
            return Some(Shown {
                root_id,
                graph: &scene.graph,
                version: (1, self.revision, scene.revision),
                touched: Some(&scene.touched),
            });
        }
        Some(Shown {
            root_id,
            graph: document,
            version: (0, 0, self.document_edits),
            touched: None,
        })
    }

    pub fn islands(&self) -> &Islands {
        &self.islands
    }

    /// One pointer event for the live controls, in canvas pixels; `None` once it left them.
    /// Returns whether a control took it.
    fn control(&mut self, around: &mut Around<'_>, input: PlayInput) -> Outcome<bool> {
        if self.islands.is_empty() {
            return Ok(false);
        }
        let shown = self.session.as_ref().map(shown_frame);
        let only = shown.as_ref();
        let islands = &mut self.islands;
        let before = islands.revision();
        let at = |x, y| around.viewport.screen_to_canvas(x, y);
        let taken = match input {
            PlayInput::Down { x, y, button: 0 } => {
                let at = at(x, y);
                islands.down(around.graph, at, only)?
            }
            PlayInput::Move { x, y } => {
                let at = at(x, y);
                islands.moved(around.graph, at, only)?
            }
            PlayInput::Up { x, y, button: 0 } => {
                let at = at(x, y);
                islands.up(around.graph, at, only)?
            }
            PlayInput::Cancel | PlayInput::Leave => {
                islands.left(around.graph, matches!(input, PlayInput::Cancel))?;
                false
            }
            _ => false,
        };
        self.repaint |= self.islands.revision() != before;
        Ok(taken)
    }

    pub fn scroll(&self) -> &HashMap<JsString, Vector> {
        self.memory.scroll()
    }

    /// Whether an overlay is open, which dims the stage.
    pub fn dims(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| !session.overlays.is_empty())
    }

    /// The fading picture of the frame before, with how much of it shows. `motion-reduce:hidden`.
    pub fn dissolving(&self) -> Option<(&Dissolve, f64)> {
        self.dissolve
            .as_ref()
            .filter(|_| self.motion)
            .map(|dissolve| (dissolve, dissolve.opacity(self.now)))
    }

    /// How long until play has something to do on its own; `None` while it waits for the pointer.
    pub fn wake(&self) -> Option<f64> {
        if self.smart.is_some()
            || self.tween.is_some()
            || self.dissolve.is_some()
            || self.queued_move.is_some()
        {
            return Some(FRAME_MS);
        }
        self.timers
            .iter()
            .map(|timer| (timer.at - self.now).max(0.0))
            .min_by(f64::total_cmp)
    }

    // -- Running reactions (`stage.ts`, `scenes.ts`) ---------------------------------------------

    fn changed(&mut self) {
        self.revision += 1;
        self.repaint = true;
    }

    fn start_smart(&mut self, mut animation: SmartAnimation, duration: f64) -> Outcome<()> {
        self.stop_smart(None);
        self.repaint = true;
        if duration <= 0.0 || !self.motion {
            return Ok(());
        }
        animation.seek(0.0)?;
        self.smart_runs += 1;
        self.smart = Some(Running {
            animation,
            started: self.now,
            duration,
        });
        Ok(())
    }

    fn stop_smart(&mut self, root_id: Option<&JsString>) {
        let over = |running: &Running| root_id.is_none_or(|id| running.animation.root_id == *id);
        if self.smart.as_ref().is_some_and(over) {
            self.smart = None;
            self.repaint = true;
        }
    }

    /// `snapshotBefore`: the frame as play shows it now, to fade out over the next one. A frame that
    /// cannot be drawn leaves none, so the transition cuts.
    fn snapshot_before(
        &mut self,
        around: &mut Around<'_>,
        duration: f64,
        root_id: &JsString,
        easing: Option<PrototypeEasingType>,
        curve: Option<&PrototypeCubicBezier>,
    ) -> Outcome<()> {
        let (easing, playback) = dissolve_curve(easing, curve)?;
        graph_of(&mut self.memory, around.graph, root_id)?;
        let copy = self.memory.views().get(root_id);
        let graph = copy.map_or(&*around.graph, |scene| &scene.graph);
        let Some(node) = graph.node(root_id) else {
            return Ok(());
        };
        let bounds = graph.axis_aligned_world_bounds(node);
        let scale = (SNAPSHOT_SIDE / bounds.width.max(bounds.height).max(1.0)).min(1.0);
        let Some(image) =
            around
                .render
                .play_snapshot(graph, root_id, bounds, scale, self.memory.scroll())
        else {
            return Ok(());
        };
        let Viewport {
            pan_x, pan_y, zoom, ..
        } = *around.viewport;
        self.dissolve = Some(Dissolve {
            image,
            rect: [
                bounds.x * zoom + pan_x,
                bounds.y * zoom + pan_y,
                bounds.width * zoom,
                bounds.height * zoom,
            ],
            started: self.now,
            duration,
            easing,
            playback,
        });
        self.repaint = true;
        Ok(())
    }

    /// `dissolveBefore`: not for a Scroll to or a cut.
    fn dissolve_before(
        &mut self,
        around: &mut Around<'_>,
        current: &PlaySession,
        click: &PlayClick,
        root_id: Option<&JsString>,
    ) -> Outcome<()> {
        let Some(transition) = &click.transition else {
            return Ok(());
        };
        if animation_for(current, &click.action) != PlayAnimation::Dissolve {
            return Ok(());
        }
        if let PrototypeAction::PrototypeNodeAction(action) = &click.action
            && action.navigation == PrototypeNavigationType::ScrollTo
        {
            return Ok(());
        }
        let root = root_id.cloned().unwrap_or_else(|| shown_frame(current));
        let easing = transition.easing.value().copied();
        self.snapshot_before(around, transition_ms(&click.action), &root, easing, None)
    }

    /// `run` of `usePlayScenes`: a reaction of a layer in `root_id`, the shown frame unless a timer
    /// names another.
    fn run(
        &mut self,
        around: &mut Around<'_>,
        click: &PlayClick,
        root_id: Option<&JsString>,
    ) -> Outcome<Option<PlayStep>> {
        let Some(current) = self.session.clone() else {
            return Ok(None);
        };
        if matches!(click.action, PrototypeAction::PrototypeConditionalAction(_)) {
            return self
                .run_conditional(around, &current, click, root_id)
                .map(Some);
        }
        let click = click_of(&click.source_id, &click.action);
        self.dissolve_before(around, &current, &click, root_id)?;
        let mut result = with_scenes(&mut self.memory, around.graph, |scenes| {
            scenes.run(&current, &click, root_id)
        })?;
        let duration = transition_ms(&click.action);
        if result.session != current {
            self.session = Some(result.session.clone());
            self.repaint = true;
            if result.changed.is_none() {
                self.entering_ms = duration;
            }
        }
        if result.changed.is_some() || result.repaint == Some(true) {
            self.changed();
        }
        if let Some(animation) = result.animation.take() {
            self.start_smart(animation, duration)?;
        } else if result.changed.is_some() {
            let over = root_id
                .cloned()
                .unwrap_or_else(|| shown_frame(&result.session));
            self.stop_smart(Some(&over));
        }
        if let Some(moves) = result.scrolled.as_ref().filter(|moves| !moves.is_empty()) {
            self.repaint = true;
            let eases = click
                .transition
                .as_ref()
                .is_some_and(|transition| transition.type_ != PrototypeTransitionType::Instant);
            if eases {
                self.tween = Some(Tween {
                    moves: moves.clone(),
                    started: self.now,
                });
                self.step_tween(around);
            }
        }
        if let Some(Some(point)) = result.reveal {
            self.reveal(around, point);
        }
        Ok(Some(result))
    }

    fn run_conditional(
        &mut self,
        around: &mut Around<'_>,
        current: &PlaySession,
        click: &PlayClick,
        root_id: Option<&JsString>,
    ) -> Outcome<PlayStep> {
        let root = root_id.cloned().unwrap_or_else(|| shown_frame(current));
        let step_of = |refused: Option<String>| PlayStep {
            session: current.clone(),
            changed: None,
            scrolled: None,
            reveal: None,
            animation: None,
            action: refused.is_none().then(|| click.action.clone()),
            variables_refused: refused,
            repaint: None,
        };
        let actions = match self.branch(around, &click.action, &root)? {
            BranchOutcome::Refused(reason) => return Ok(step_of(Some(reason))),
            BranchOutcome::Actions(actions) => actions,
        };
        let mut active_root = root_id.cloned();
        let mut last = step_of(None);
        let mut changed = None;
        let mut repaint = false;
        for action in &actions {
            let before = self.session.clone();
            let item = click_of(&click.source_id, action);
            let Some(mut next) = self.run(around, &item, active_root.as_ref())? else {
                continue;
            };
            if next.changed.is_some() {
                changed.clone_from(&next.changed);
            }
            repaint |= next.repaint == Some(true);
            if next.variables_refused.is_some() {
                next.changed = changed;
                if repaint {
                    next.repaint = Some(true);
                }
                return Ok(next);
            }
            if before.is_some_and(|before| next.session != before) {
                active_root = Some(shown_frame(&next.session));
            }
            last = next;
        }
        last.changed = changed;
        if repaint {
            last.repaint = Some(true);
        }
        Ok(last)
    }

    fn branch(
        &mut self,
        around: &mut Around<'_>,
        action: &PrototypeAction,
        root_id: &JsString,
    ) -> Outcome<BranchOutcome> {
        with_scenes(&mut self.memory, around.graph, |scenes| {
            scenes.resolve_branch(action, Some(root_id))
        })
    }

    fn refuse(&mut self, reason: Option<String>) {
        if self.refusal != reason {
            self.refusal = reason;
            self.repaint = true;
        }
    }

    /// `runAction`: a reaction from a click or the shown frame's timer, with its transition. Returns
    /// whether it could run.
    fn run_action(
        &mut self,
        around: &mut Around<'_>,
        current: &PlaySession,
        click: &PlayClick,
    ) -> Outcome<bool> {
        let action = match &click.action {
            PrototypeAction::PrototypeConditionalAction(_) => {
                let shown = shown_frame(current);
                let actions = match self.branch(around, &click.action, &shown)? {
                    BranchOutcome::Refused(reason) => {
                        self.refuse(Some(reason));
                        return Ok(false);
                    }
                    BranchOutcome::Actions(actions) => actions,
                };
                self.refuse(None);
                for action in &actions {
                    let Some(active) = self.session.clone() else {
                        break;
                    };
                    let item = click_of(&click.source_id, action);
                    if !self.run_action(around, &active, &item)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            PrototypeAction::PrototypeNodeAction(action) => action,
            _ => {
                let refused = self
                    .run(around, click, None)?
                    .and_then(|done| done.variables_refused);
                self.refuse(refused);
                return Ok(self.refusal.is_none());
            }
        };
        self.refuse(None);
        if !matches!(
            action.navigation,
            PrototypeNavigationType::Navigate | PrototypeNavigationType::Overlay
        ) {
            self.run(around, click, None)?;
            return Ok(true);
        }
        let next = step(around.graph, current, &click.action);
        if next == *current {
            return Ok(true);
        }
        let duration = transition_ms(&click.action);
        let transition = &action.transition;
        let easing = transition.easing.value().copied();
        let curve = transition.easing_curve.value();
        let animation = animation_for(current, &click.action);
        if animation == PlayAnimation::Smart {
            graph_of(&mut self.memory, around.graph, &current.frame_id)?;
            graph_of(&mut self.memory, around.graph, &next.frame_id)?;
            let frame = |id: &JsString| PlayFrame {
                graph: self
                    .memory
                    .views()
                    .get(id)
                    .map_or(&*around.graph, |scene| &scene.graph),
                root_id: id.clone(),
            };
            let animation = create_smart_animation(
                &frame(&current.frame_id),
                &frame(&next.frame_id),
                easing,
                EasingPlayback {
                    curve: curve.cloned(),
                    spring: transition.easing_spring.value().cloned(),
                    duration: Some(transition.duration),
                },
            )?;
            self.start_smart(animation, duration)?;
        } else {
            self.stop_smart(None);
            if animation == PlayAnimation::Dissolve {
                self.snapshot_before(around, duration, &shown_frame(current), easing, curve)?;
            }
        }
        self.entering_ms = duration;
        self.session = Some(next);
        self.repaint = true;
        Ok(true)
    }

    /// `revert`: undoes a While hovering or While pressing reaction.
    fn revert(&mut self, around: &mut Around<'_>, undo: &PlayRevert) -> Outcome<()> {
        let Some(current) = self.session.clone() else {
            return Ok(());
        };
        let mut result = with_scenes(&mut self.memory, around.graph, |scenes| {
            scenes.revert(&current, undo)
        })?;
        if result.session != current {
            self.session = Some(result.session.clone());
            self.repaint = true;
        }
        if result.changed.is_some() {
            self.changed();
        }
        let PlayRevert::Change { transition, .. } = undo else {
            return Ok(());
        };
        match (result.animation.take(), transition) {
            (Some(animation), Some(transition)) => {
                self.start_smart(animation, transition.duration * 1000.0)?;
            }
            _ if result.changed.is_some() => self.stop_smart(None),
            _ => {}
        }
        Ok(())
    }

    /// `closeOverlay`: one overlay, even under a later one.
    fn close_overlay(&mut self, frame_id: &JsString) {
        if let Some(session) = &mut self.session
            && session.overlays.contains(frame_id)
        {
            session.overlays.retain(|id| id != frame_id);
            self.changed();
        }
    }

    // -- The stage's view (`viewport.ts`) ---------------------------------------------------------

    /// The base frame's overflow while no overlay is open: an overlay fits whole.
    fn overflow(&self, graph: &Graph) -> Overflow {
        self.session
            .as_ref()
            .filter(|session| session.overlays.is_empty())
            .and_then(|session| graph.node(&session.frame_id))
            .and_then(|node| node.overflow_direction.value())
            .and_then(|direction| Overflow::parse(direction.as_str()))
            .unwrap_or(Overflow::None)
    }

    fn fit(&mut self, around: &mut Around<'_>) {
        let Some(frame) = self
            .session
            .as_ref()
            .and_then(|session| around.graph.node(&shown_frame(session)))
        else {
            return;
        };
        let bounds = around.graph.axis_aligned_world_bounds(frame);
        let (top, bottom) = around.margins;
        let free = (around.viewport.height - top - bottom).max(1.0);
        let area = play_fit_area(
            Rect {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
            },
            self.overflow(around.graph),
            Stage {
                width: around.viewport.width,
                height: free,
            },
        );
        // Between the islands over the stage and the dock under it.
        let whole = std::mem::replace(&mut around.viewport.height, free);
        around
            .viewport
            .zoom_to_area(area.x, area.y, area.x + area.width, area.y + area.height);
        around.viewport.height = whole;
        around.viewport.pan_y += top;
        self.repaint = true;
    }

    /// Pans a screen that scrolls by panning so the layer a Scroll to reached meets its top.
    fn reveal(&mut self, around: &mut Around<'_>, point: Vector) {
        let Some(frame) = self
            .session
            .as_ref()
            .filter(|session| session.overlays.is_empty())
            .and_then(|session| around.graph.node(&session.frame_id))
        else {
            return;
        };
        let bounds = around.graph.axis_aligned_world_bounds(frame);
        let (top, bottom) = around.margins;
        let view = &mut *around.viewport;
        let (dx, dy) = reveal_pan(
            Rect {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
            },
            (point.x, point.y),
            self.overflow(around.graph),
            View {
                pan_x: view.pan_x,
                pan_y: view.pan_y - top,
                zoom: view.zoom,
            },
            Stage {
                width: view.width,
                height: (view.height - top - bottom).max(1.0),
            },
        );
        if dx != 0.0 || dy != 0.0 {
            view.pan(dx, dy);
            self.repaint = true;
        }
    }

    // -- Timers -----------------------------------------------------------------------------------

    fn schedule(&mut self, delay: f64, due: Due) {
        self.next_timer += 1;
        self.timers.push(Timer {
            id: self.next_timer,
            at: self.now + delay.max(0.0),
            due,
        });
    }

    /// `armTimers`: the shown frame's After delays, from the end of the transition into it.
    fn arm_frame(&mut self, around: &Around<'_>) {
        self.timers
            .retain(|timer| !matches!(timer.due, Due::Frame { .. }));
        let ready = std::mem::take(&mut self.entering_ms);
        let Some(session) = &self.session else { return };
        let frame_id = shown_frame(session);
        for timeout in timeout_reactions(around.graph, session) {
            self.schedule(
                ready + timeout.delay_ms,
                Due::Frame {
                    frame_id: frame_id.clone(),
                    action: timeout.action,
                },
            );
        }
    }

    /// `armInstanceTimers`: a timer already counting for the same reaction keeps counting.
    fn arm_layers(&mut self, around: &mut Around<'_>) -> Outcome<()> {
        let mut wanted: Vec<(String, JsString, PlayTimeout)> = Vec::new();
        if let Some(session) = &self.session {
            let live = around.live;
            for root_id in std::iter::once(&session.frame_id).chain(&session.overlays) {
                let timeouts = with_scenes(&mut self.memory, around.graph, |scenes| {
                    scenes.instance_timeouts(root_id)
                })?;
                for timeout in timeouts {
                    let key = format!(
                        "{live}:{}:{}:{}:{}",
                        root_id.spelled(),
                        timeout.source_id.spelled(),
                        timeout.variant_id.spelled(),
                        timeout.reaction_id.spelled()
                    );
                    match wanted.iter_mut().find(|(other, ..)| *other == key) {
                        Some(entry) => entry.2 = timeout,
                        None => wanted.push((key, root_id.clone(), timeout)),
                    }
                }
            }
        }
        self.timers.retain(|timer| match &timer.due {
            Due::Layer { key, .. } => wanted.iter().any(|(other, ..)| other == key),
            _ => true,
        });
        for (key, root_id, timeout) in wanted {
            let counting = self
                .timers
                .iter()
                .any(|timer| matches!(&timer.due, Due::Layer { key: other, .. } if *other == key));
            if !counting {
                self.schedule(
                    timeout.delay_ms,
                    Due::Layer {
                        key,
                        root_id,
                        timeout,
                    },
                );
            }
        }
        Ok(())
    }

    fn fire(&mut self, around: &mut Around<'_>, due: Due) -> Outcome<()> {
        match due {
            Due::Frame { frame_id, action } => {
                let Some(current) = self
                    .session
                    .clone()
                    .filter(|session| shown_frame(session) == frame_id)
                else {
                    return Ok(());
                };
                let click = PlayClick {
                    source_id: frame_id,
                    action,
                    transition: None,
                };
                self.run_action(around, &current, &click)?;
            }
            Due::Layer {
                root_id, timeout, ..
            } => {
                let (graph, _) = graph_of(&mut self.memory, around.graph, &root_id)?;
                // A timer that outlived its instance's variant, its copy's main layer, or its frame
                // runs nothing.
                let Some(layer) = graph.node(&timeout.source_id) else {
                    return Ok(());
                };
                let counts = if kind(layer) == "INSTANCE" {
                    graph.instance_main_component(&timeout.source_id)
                        == Some(timeout.variant_id.clone())
                } else {
                    effective_reactions(graph, layer).iter().any(|reaction| {
                        reaction.id == timeout.reaction_id
                            && reaction.trigger.type_ == PrototypeTriggerType::AfterTimeout
                    })
                };
                if counts {
                    let click = click_of(&timeout.source_id, &timeout.action);
                    self.run(around, &click, Some(&root_id))?;
                }
            }
            Due::Pointer { reaction, .. } => self.run_now(around, &reaction, None)?,
        }
        Ok(())
    }

    // -- The pointer (`pointer.ts`) ---------------------------------------------------------------

    fn held(&mut self, held: Held) -> &mut Vec<PlayRevert> {
        match held {
            Held::Hovering => &mut self.hovering,
            Held::Pressing => &mut self.pressing,
        }
    }

    fn run_now(
        &mut self,
        around: &mut Around<'_>,
        reaction: &PlayPointerReaction,
        held: Option<Held>,
    ) -> Outcome<()> {
        let before = self.session.clone();
        let click = PlayClick {
            source_id: reaction.source_id.clone(),
            action: reaction.action.clone(),
            transition: reaction.transition.clone(),
        };
        let done = self.run(around, &click, None)?;
        let (Some(before), Some(done), Some(held)) = (before, done, held) else {
            return Ok(());
        };
        let (graph, _) = graph_of(&mut self.memory, around.graph, &shown_frame(&before))?;
        if let Some(undo) = revert_for(&before, &done, &click, graph) {
            self.held(held).push(undo);
        }
        Ok(())
    }

    /// Undoes the newest first, every one or those `watched` keeps.
    fn undo(
        &mut self,
        around: &mut Around<'_>,
        held: Held,
        watched: Option<&JsString>,
    ) -> Outcome<()> {
        let (due, kept): (Vec<_>, Vec<_>) = std::mem::take(self.held(held))
            .into_iter()
            .partition(|undo| watched.is_none_or(|id| watch_id(undo) == id));
        *self.held(held) = kept;
        for undo in due.iter().rev() {
            self.revert(around, undo)?;
        }
        Ok(())
    }

    /// Closes each While hovering overlay once the pointer is no longer over its trigger.
    fn close_left_overlays(&mut self, base_path: &[JsString]) -> Outcome<()> {
        let path = js_ids(base_path);
        for index in (0..self.hovering.len()).rev() {
            let Some(PlayRevert::Overlay { watch_id, frame_id }) = self.hovering.get(index) else {
                continue;
            };
            let left =
                proto::pointer_left_trigger(&[path.clone(), JsValue::String(watch_id.0.clone())])?;
            if left == JsValue::Bool(true) {
                let frame_id = frame_id.clone();
                self.hovering.remove(index);
                self.close_overlay(&frame_id);
            }
        }
        Ok(())
    }

    fn cancel_delayed(&mut self, crossing: Crossing, id: &JsString) {
        self.timers.retain(|timer| {
            !matches!(&timer.due, Due::Pointer { key, .. } if key.0 == crossing && key.1 == *id)
        });
    }

    /// The reactions of a layer to one trigger, read from the graph play held when the pointer
    /// crossed it: the document, or the copy, which a change made meanwhile shows through.
    fn reactions_of(
        &mut self,
        around: &mut Around<'_>,
        root_id: &JsString,
        copied: bool,
        id: &JsString,
        trigger: PrototypeTriggerType,
    ) -> Outcome<Vec<PlayPointerReaction>> {
        if !copied {
            return Ok(pointer_reactions(around.graph, id, trigger));
        }
        let (graph, _) = graph_of(&mut self.memory, around.graph, root_id)?;
        Ok(pointer_reactions(graph, id, trigger))
    }

    fn cross(
        &mut self,
        around: &mut Around<'_>,
        crossing: Crossing,
        reactions: Vec<PlayPointerReaction>,
        id: &JsString,
    ) -> Outcome<()> {
        for reaction in reactions {
            if reaction.delay_ms <= 0.0 {
                self.run_now(around, &reaction, None)?;
            } else {
                self.schedule(
                    reaction.delay_ms,
                    Due::Pointer {
                        key: (crossing, id.clone()),
                        reaction,
                    },
                );
            }
        }
        Ok(())
    }

    fn copied(&mut self, around: &mut Around<'_>, root_id: &JsString) -> Outcome<bool> {
        graph_of(&mut self.memory, around.graph, root_id)?;
        Ok(self.memory.views().contains_key(root_id))
    }

    fn follow(&mut self, around: &mut Around<'_>, next: Vec<JsString>) -> Outcome<()> {
        let Some(root_id) = self.session.as_ref().map(shown_frame) else {
            return Ok(());
        };
        let changes = proto::path_changes(&[js_ids(&self.path), js_ids(&next)])?;
        let ids = |key: &str| -> Outcome<Vec<JsString>> {
            match core_prototype::rt::get(&changes, key)? {
                JsValue::Array(items) => Ok(items
                    .into_iter()
                    .filter_map(|item| match item {
                        JsValue::String(units) => Some(JsString(units)),
                        _ => None,
                    })
                    .collect()),
                _ => Ok(Vec::new()),
            }
        };
        let (left, entered) = (ids("left")?, ids("entered")?);
        self.path = next;
        let copied = self.copied(around, &root_id)?;
        for id in &left {
            self.cancel_delayed(Crossing::Enter, id);
            self.undo(around, Held::Hovering, Some(id))?;
            let trigger = PrototypeTriggerType::MouseLeave;
            let reactions = self.reactions_of(around, &root_id, copied, id, trigger)?;
            self.cross(around, Crossing::Leave, reactions, id)?;
        }
        for id in &entered {
            let copied = self.copied(around, &root_id)?;
            self.cancel_delayed(Crossing::Leave, id);
            let trigger = PrototypeTriggerType::OnHover;
            for reaction in self.reactions_of(around, &root_id, copied, id, trigger)? {
                self.run_now(around, &reaction, Some(Held::Hovering))?;
            }
            let trigger = PrototypeTriggerType::MouseEnter;
            let reactions = self.reactions_of(around, &root_id, copied, id, trigger)?;
            self.cross(around, Crossing::Enter, reactions, id)?;
        }
        Ok(())
    }

    /// `takesPointer` of `hit.ts`: a layer with any reaction.
    fn move_to(&mut self, around: &mut Around<'_>, x: f64, y: f64) -> Outcome<()> {
        let reacting = |graph: &Graph, id: &JsString| {
            graph
                .node(id)
                .is_some_and(|node| !effective_reactions(graph, node).is_empty())
        };
        let within = |graph: &Graph, root_id: &JsString| -> HashSet<JsString> {
            let mut found = HashSet::new();
            let mut waiting = vec![root_id.clone()];
            while let Some(id) = waiting.pop() {
                if reacting(graph, &id) {
                    found.insert(id.clone());
                }
                waiting.extend(graph.get_children(&id));
            }
            found
        };
        let Some(base_id) = self
            .session
            .as_ref()
            .map(|session| session.frame_id.clone())
        else {
            return Ok(());
        };
        // What the pointer is over in the base frame, even while an overlay covers it.
        if !self.hovering.is_empty() {
            let (graph, scroll) = graph_of(&mut self.memory, around.graph, &base_id)?;
            let takes = within(graph, &base_id);
            let path = pointer_path(graph, &base_id, x, y, scroll, &mut |node| {
                takes.contains(&node_id(node))
            });
            self.close_left_overlays(&path)?;
        }
        let Some(root_id) = self.session.as_ref().map(shown_frame) else {
            return Ok(());
        };
        if self.path_root.as_ref() != Some(&root_id) {
            self.reset_pointer(around)?;
        }
        self.path_root = Some(root_id.clone());
        let (graph, scroll) = graph_of(&mut self.memory, around.graph, &root_id)?;
        // A layer a While hovering keeps showing takes the pointer too, as its new variant may have
        // no reaction.
        let mut takes = within(graph, &root_id);
        takes.extend(self.hovering.iter().map(watch_id).cloned());
        let path = pointer_path(graph, &root_id, x, y, scroll, &mut |node| {
            takes.contains(&node_id(node))
        });
        self.follow(around, path)
    }

    /// `reset`: a variant the pointer switched goes back, while an overlay it opened stays until the
    /// pointer leaves its trigger or lifts.
    fn reset_pointer(&mut self, around: &mut Around<'_>) -> Outcome<()> {
        self.queued_move = None;
        self.timers
            .retain(|timer| !matches!(timer.due, Due::Pointer { .. }));
        let open = self
            .session
            .as_ref()
            .map(|session| session.overlays.clone())
            .unwrap_or_default();
        for held in [Held::Hovering, Held::Pressing] {
            let mut changes = Vec::new();
            let mut overlays = Vec::new();
            for undo in std::mem::take(self.held(held)) {
                match &undo {
                    PlayRevert::Change { .. } => changes.push(undo),
                    PlayRevert::Overlay { frame_id, .. } if open.contains(frame_id) => {
                        overlays.push(undo);
                    }
                    _ => {}
                }
            }
            *self.held(held) = overlays;
            for undo in changes.iter().rev() {
                self.revert(around, undo)?;
            }
        }
        self.path.clear();
        self.path_root = None;
        Ok(())
    }

    fn click(&mut self, around: &mut Around<'_>, x: f64, y: f64) -> Outcome<()> {
        let Some(session) = self.session.clone() else {
            return Ok(());
        };
        let hit = self.reaction(around, &session, x, y, PrototypeTriggerType::OnClick)?;
        if let Some(click) = hit {
            self.run_action(around, &session, &click)?;
        }
        Ok(())
    }

    fn reaction(
        &mut self,
        around: &mut Around<'_>,
        session: &PlaySession,
        x: f64,
        y: f64,
        trigger: PrototypeTriggerType,
    ) -> Outcome<Option<PlayClick>> {
        let (x, y) = around.viewport.screen_to_canvas(x, y);
        let (graph, scroll) = graph_of(&mut self.memory, around.graph, &shown_frame(session))?;
        Ok(reaction_at(graph, session, x, y, trigger, scroll))
    }

    // -- Scrolling (`scroll.ts`) ------------------------------------------------------------------

    /// The layers under a screen point that could scroll, from the shown frame down.
    fn scroll_path(&mut self, around: &mut Around<'_>, x: f64, y: f64) -> Outcome<Vec<JsString>> {
        let Some(root_id) = self.session.as_ref().map(shown_frame) else {
            return Ok(Vec::new());
        };
        let (x, y) = around.viewport.screen_to_canvas(x, y);
        let (graph, scroll) = graph_of(&mut self.memory, around.graph, &root_id)?;
        let path = pointer_path(graph, &root_id, x, y, scroll, &mut |_| true);
        let scrolls = path.iter().any(|id| {
            let range = scroll_range(graph, id);
            range.x > 0.0 || range.y > 0.0
        });
        Ok(if scrolls { path } else { Vec::new() })
    }

    /// `scrollBy`: what the frames along `path` leave of a delta in canvas units.
    fn scroll_by(
        &mut self,
        document: &Graph,
        path: &[JsString],
        dx: f64,
        dy: f64,
    ) -> Outcome<Vector> {
        let Some(root_id) = self.session.as_ref().map(shown_frame) else {
            return Ok(Vector { x: dx, y: dy });
        };
        // The pointer takes over from an animated Scroll to.
        self.tween = None;
        let rest = with_scenes(&mut self.memory, document, |scenes| {
            scenes.scroll_by(&root_id, path, dx, dy)
        })?;
        self.repaint |= rest.x != dx || rest.y != dy;
        Ok(rest)
    }

    /// A wheel in DOM deltas; whether a frame took any of it. The rest pans the canvas.
    fn wheel(
        &mut self,
        around: &mut Around<'_>,
        at: (f64, f64),
        (delta_x, delta_y): (f64, f64),
        shift: bool,
    ) -> Outcome<bool> {
        let path = self.scroll_path(around, at.0, at.1)?;
        if path.is_empty() {
            return Ok(false);
        }
        let (dx, dy) = if shift && delta_x == 0.0 {
            (delta_y, 0.0)
        } else {
            (delta_x, delta_y)
        };
        let mut failed = None;
        let (scrolled, (pan_x, pan_y)) = split_wheel(
            &mut |_, dx, dy| match self.scroll_by(around.graph, &path, dx, dy) {
                Ok(rest) => (rest.x, rest.y),
                Err(error) => {
                    failed = Some(error);
                    (dx, dy)
                }
            },
            &[],
            dx,
            dy,
            around.viewport.zoom,
        );
        if let Some(error) = failed {
            return Err(error);
        }
        if scrolled && (pan_x != 0.0 || pan_y != 0.0) {
            around.viewport.pan(pan_x, pan_y);
        }
        Ok(scrolled)
    }

    fn drag_to(&mut self, around: &mut Around<'_>, x: f64, y: f64) -> Outcome<()> {
        let Some(mut drag) = self.drag.take() else {
            return Ok(());
        };
        let (dx, dy) = (x - drag.x, y - drag.y);
        let result = if !drag.scrolled && dx.hypot(dy) < DRAG_SCROLL_THRESHOLD {
            Ok(())
        } else {
            drag.scrolled = true;
            drag.x = x;
            drag.y = y;
            // Content follows the pointer, so it scrolls against the drag.
            let zoom = around.viewport.zoom;
            self.scroll_by(around.graph, &drag.path, -dx / zoom, -dy / zoom)
                .map(|_| ())
        };
        self.drag = Some(drag);
        result
    }

    // -- Time -------------------------------------------------------------------------------------

    fn step_tween(&mut self, around: &Around<'_>) {
        let Some(tween) = self.tween.take() else {
            return;
        };
        let t = ((self.now - tween.started) / SCROLL_ANIMATION_MS).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        with_scenes(&mut self.memory, around.graph, |scenes| {
            for ScrollChange { id, from, to } in &tween.moves {
                scenes.set_scroll(
                    id.clone(),
                    Vector {
                        x: from.x + (to.x - from.x) * eased,
                        y: from.y + (to.y - from.y) * eased,
                    },
                );
            }
        });
        self.repaint = true;
        if t < 1.0 {
            self.tween = Some(tween);
        }
    }

    fn step_smart(&mut self) -> Outcome<()> {
        let now = self.now;
        let Some(running) = &mut self.smart else {
            return Ok(());
        };
        let progress = ((now - running.started) / running.duration).min(1.0);
        running.animation.seek(progress)?;
        self.repaint = true;
        if progress >= 1.0 {
            self.stop_smart(None);
        }
        Ok(())
    }

    /// Everything that is due by now: the queued move, the animations' next frame and the timers.
    fn tick(&mut self, around: &mut Around<'_>) -> Outcome<()> {
        if let Some((x, y)) = self.queued_move.take() {
            self.move_to(around, x, y)?;
            self.settle(around)?;
        }
        self.step_smart()?;
        self.step_tween(around);
        if let Some(dissolve) = &self.dissolve {
            self.repaint = true;
            if self.now >= dissolve.started + dissolve.duration {
                self.dissolve = None;
            }
        }
        let next = |play: &Self| {
            play.timers
                .iter()
                .enumerate()
                .filter(|(_, timer)| timer.at <= play.now)
                .min_by(|(_, a), (_, b)| a.at.total_cmp(&b.at).then(a.id.cmp(&b.id)))
                .map(|(index, _)| index)
        };
        // A reaction without a delay that arms itself again waits for the next tick.
        let last = self.next_timer;
        while let Some(index) = next(self).filter(|index| self.timers[*index].id <= last) {
            let timer = self.timers.remove(index);
            self.fire(around, timer.due)?;
            self.settle(around)?;
        }
        Ok(())
    }

    /// Runs what Vue's watchers run after an event, until nothing they watch moves.
    fn settle(&mut self, around: &mut Around<'_>) -> Outcome<()> {
        let edited = std::mem::take(&mut *self.edited.borrow_mut());
        if !edited.is_empty() {
            self.document_edits += 1;
            self.repaint = true;
            let kept = self.memory.views().len();
            with_scenes(&mut self.memory, around.graph, |scenes| {
                scenes.forget(&edited);
            });
            if self.memory.views().len() != kept {
                self.changed();
            }
        }
        loop {
            let mut moved = false;
            let live = around.live;
            let restarted = self.seen.live != Some(live);
            if restarted {
                self.tween = None;
                if !self.memory.is_empty() {
                    self.memory = PlayMemory::default();
                    self.changed();
                }
            }
            let session = self.session.as_ref();
            let layers = session.map(|session| {
                let frames: Vec<String> = std::iter::once(&session.frame_id)
                    .chain(&session.overlays)
                    .map(JsString::spelled)
                    .collect();
                format!("{live}:{}:{}", self.revision, frames.join(","))
            });
            if layers != self.seen.layers {
                self.seen.layers = layers;
                self.arm_layers(around)?;
                moved = true;
            }
            let shown = self.session.as_ref().map(shown_frame);
            let tracking = shown
                .as_ref()
                .map(|id| format!("{live}:{}:{}", self.revision, id.spelled()));
            if tracking != self.seen.tracking {
                self.seen.tracking = tracking;
                self.tracking = match &shown {
                    Some(id) => {
                        let (graph, _) = graph_of(&mut self.memory, around.graph, id)?;
                        has_pointer_triggers(graph, id)
                    }
                    None => false,
                };
            }
            let pointer = shown.as_ref().map(|id| format!("{live}:{}", id.spelled()));
            if pointer != self.seen.pointer {
                self.seen.pointer = pointer;
                self.reset_pointer(around)?;
                moved = true;
            }
            if restarted {
                self.seen.live = Some(live);
                self.entering_ms = 0.0;
                self.stop_smart(None);
                self.refuse(None);
                self.session = match &self.session {
                    Some(session) => Some(restart_session(session)),
                    None => start_frame(around.graph, around.page_id, around.selected)
                        .map(|id| start_session(&id)),
                };
                self.fit(around);
                moved = true;
            }
            let frame = self
                .session
                .as_ref()
                .map(|session| format!("{live}:{}", shown_frame(session).spelled()));
            if frame != self.seen.frame {
                self.seen.frame = frame;
                self.arm_frame(around);
                moved = true;
            }
            let fit = Some((
                self.session.as_ref().map(shown_frame),
                around.viewport.width,
                around.viewport.height,
            ));
            if fit != self.seen.fit {
                self.seen.fit = fit;
                self.fit(around);
                moved = true;
            }
            if !moved {
                break;
            }
        }
        if (self.islands).follow(
            around.graph,
            around.page_id,
            around.live,
            self.document_edits,
        )? {
            self.repaint = true;
        }
        Ok(())
    }
}

/// What the pointer did on the stage, in canvas pixels.
#[derive(Clone, Copy, Debug)]
pub enum PlayInput {
    /// A button went down; the left one is 0.
    Down {
        x: f64,
        y: f64,
        button: u8,
    },
    Move {
        x: f64,
        y: f64,
    },
    Up {
        x: f64,
        y: f64,
        button: u8,
    },
    /// The platform took the press away.
    Cancel,
    /// The pointer left the canvas.
    Leave,
    /// A wheel with DOM deltas; one with ctrl or ⌘ zooms the canvas and never comes here.
    Wheel {
        x: f64,
        y: f64,
        delta: (f64, f64),
        shift: bool,
    },
}

impl Drop for Play {
    fn drop(&mut self) {
        if let Some(following) = self.following.take() {
            following.unsubscribe();
        }
    }
}

impl App {
    /// How long after `now` a pane's prototype has something to do on its own.
    pub(super) fn play_wake(&self, now: f64) -> Option<f64> {
        self.plays()
            .filter_map(|play| Some((play.wake()? + play.now - now).max(0.0)))
            .min_by(f64::total_cmp)
    }

    /// Whether the active pane shows its prototype instead of the editor.
    pub fn playing(&self) -> bool {
        self.play.is_some()
    }

    pub fn play(&self) -> Option<&Play> {
        self.play.as_deref()
    }

    /// `startPlay`: the editor gives way to the stage, which starts at the selected frame.
    pub fn open_play(&mut self, now: f64, motion: bool) -> Result<(), String> {
        if self.playing() {
            return Ok(());
        }
        self.commit_text()?;
        self.input.hovered = None;
        self.sync_editor_view();
        self.editor.start_play();
        let place = (self.viewport.pan_x, self.viewport.pan_y, self.viewport.zoom);
        let play = Play::new(self.document.graph_mut(), place, motion, now);
        self.play = Some(Box::new(play));
        self.settle_play(now)
    }

    /// Leaves play: the editor's view comes back, and what play did is gone.
    pub fn close_play(&mut self) {
        let Some(play) = self.play.take() else {
            return;
        };
        self.editor.stop_play();
        (self.viewport.pan_x, self.viewport.pan_y, self.viewport.zoom) = play.place;
        self.sync_editor_view();
        self.dirty = true;
    }

    /// The canvas has a new size, which the stage fits again.
    pub(crate) fn resize_play(&mut self) -> Result<(), String> {
        match self.play.as_ref().map(|play| play.now) {
            Some(now) => self.settle_play(now),
            None => Ok(()),
        }
    }

    /// `resetPlay`: play starts over at the frame it started from.
    pub fn reset_play(&mut self, now: f64) -> Result<(), String> {
        self.editor.reset_play();
        self.settle_play(now)
    }

    /// Puts another screen on the stage, with the one it leaves in the history, as a link without a transition would.
    pub fn show_play_frame(&mut self, frame: &JsString, now: f64) -> Result<(), String> {
        self.with_play(now, |play, _| {
            let Some(current) = play.session.clone() else {
                return Ok(());
            };
            if current.frame_id == *frame && current.overlays.is_empty() {
                return Ok(());
            }
            play.stop_smart(None);
            let mut history = current.history;
            history.push(current.frame_id);
            play.session = Some(PlaySession {
                frame_id: frame.clone(),
                start_frame_id: current.start_frame_id,
                history,
                overlays: Vec::new(),
            });
            play.fresh = false;
            play.entering_ms = 0.0;
            play.repaint = true;
            Ok(())
        })
        .map(|_| ())
    }

    /// Whether play has not run since it opened.
    pub(super) fn play_is_fresh(&self) -> bool {
        self.play.as_ref().is_some_and(|play| play.fresh)
    }

    /// A new stage over the same play view, whose place to return to stays.
    pub(super) fn restart_play(&mut self, now: f64, motion: bool) -> Result<(), String> {
        let Some(old) = self.play.take() else {
            return Ok(());
        };
        let play = Play::new(self.document.graph_mut(), old.place, motion, now);
        self.play = Some(Box::new(play));
        self.settle_play(now)
    }

    /// Follows edits, a new size and a Reset.
    pub fn settle_play(&mut self, now: f64) -> Result<(), String> {
        self.with_play(now, |_, _| Ok(())).map(|_| ())
    }

    /// Runs what is due by `now`, in every pane that plays.
    pub fn tick_play(&mut self, now: f64) -> Result<(), String> {
        self.each_play(|app| {
            app.with_play(now, |play, around| {
                play.fresh = false;
                play.tick(around)
            })
            .map(|_| ())
        })
    }

    /// One pointer or wheel event on the stage. Returns whether play took it, which only a wheel
    /// and a press over content that scrolls may refuse the canvas.
    pub fn play_input(&mut self, input: PlayInput, now: f64) -> Result<bool, String> {
        let taken = self.with_play(now, |play, around| play.input(around, input))?;
        Ok(taken.unwrap_or(false))
    }

    /// A key while the prototype plays, for the live control that has the keys.
    pub fn play_key(&mut self, code: &str, shift: bool, now: f64) -> Result<bool, String> {
        let taken = self.with_play(now, |play, around| {
            let shown = play.session.as_ref().map(shown_frame);
            let before = play.islands.revision();
            let taken = (play.islands).key(around.graph, code, shift, shown.as_ref())?;
            play.repaint |= taken || play.islands.revision() != before;
            Ok(taken)
        })?;
        Ok(taken.unwrap_or(false))
    }

    /// The window's field changed while a live field has the keys: its text, and its caret and
    /// anchor as byte offsets.
    pub fn play_typed(
        &mut self,
        text: &str,
        cursor: usize,
        anchor: usize,
        now: f64,
    ) -> Result<(), String> {
        self.with_play(now, |play, around| {
            play.repaint |= play.islands.typed(around.graph, text, cursor, anchor)?;
            Ok(())
        })
        .map(|_| ())
    }

    fn with_play<T>(
        &mut self,
        now: f64,
        run: impl FnOnce(&mut Play, &mut Around<'_>) -> Outcome<T>,
    ) -> Outcome<Option<T>> {
        use core_editor::view::CanvasView;
        let live = match &self.editor.view.canvas_view {
            CanvasView::Play { revision, .. } => *revision,
            _ => return Ok(None),
        };
        let Some(mut play) = self.play.take() else {
            return Ok(None);
        };
        // A text layer a variable or a variant changes is measured with the canvas's fonts.
        let host = self.render.font_host();
        play.islands.measure_with(host.clone());
        let _measurer = host.map(|host| host.install());
        play.now = now;
        let margins = self.stage_margins();
        let result = {
            let mut around = Around {
                graph: self.document.graph_mut(),
                page_id: &self.page_id,
                selected: &self.editor.state.selected_ids,
                viewport: &mut self.viewport,
                render: &mut self.render,
                live,
                margins,
            };
            let done = run(&mut play, &mut around);
            let settled = play.settle(&mut around);
            done.and_then(|value| settled.map(|()| value))
        };
        self.dirty |= std::mem::take(&mut play.repaint);
        self.play = Some(play);
        self.sync_editor_view();
        result.map(Some)
    }
}

impl Play {
    fn input(&mut self, around: &mut Around<'_>, input: PlayInput) -> Outcome<bool> {
        self.fresh = false;
        if self.control(around, input)? {
            return Ok(true);
        }
        match input {
            PlayInput::Down { x, y, button } => {
                if let Some(session) = self.session.clone()
                    && let Some(PlayClick {
                        source_id,
                        action,
                        transition,
                    }) = self.reaction(around, &session, x, y, PrototypeTriggerType::OnPress)?
                {
                    let reaction = PlayPointerReaction {
                        source_id,
                        action,
                        transition,
                        delay_ms: 0.0,
                    };
                    self.run_now(around, &reaction, Some(Held::Pressing))?;
                    self.settle(around)?;
                }
                if button != 0 {
                    return Ok(false);
                }
                self.pressed = true;
                let path = self.scroll_path(around, x, y)?;
                self.drag = (!path.is_empty()).then_some(ScrollDrag {
                    path,
                    x,
                    y,
                    scrolled: false,
                });
                Ok(self.drag.is_some())
            }
            PlayInput::Move { x, y } => {
                if self.tracking && self.session.is_some() {
                    self.queued_move = Some(around.viewport.screen_to_canvas(x, y));
                }
                self.drag_to(around, x, y)?;
                Ok(self.drag.is_some())
            }
            PlayInput::Up { x, y, button } => {
                self.undo(around, Held::Pressing, None)?;
                self.settle(around)?;
                let scrolled = self.drag.take().is_some_and(|drag| drag.scrolled);
                // A drag that scrolled is no click.
                if button == 0 && std::mem::take(&mut self.pressed) && !scrolled {
                    self.click(around, x, y)?;
                }
                Ok(false)
            }
            PlayInput::Cancel => {
                self.pressed = false;
                self.drag = None;
                self.undo(around, Held::Pressing, None)?;
                Ok(false)
            }
            PlayInput::Leave => {
                self.queued_move = None;
                self.close_left_overlays(&[])?;
                self.follow(around, Vec::new())?;
                self.undo(around, Held::Pressing, None)?;
                Ok(false)
            }
            PlayInput::Wheel { x, y, delta, shift } => self.wheel(around, (x, y), delta, shift),
        }
    }
}
