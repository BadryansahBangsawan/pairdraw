//! `timeline.ts`: plays a prototype on a virtual clock from its After delay reactions and
//! scripted clicks, and reports what it shows at any moment. Time is an argument; nothing here
//! reads a clock.

use std::fmt;
use std::rc::Rc;

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{
    Field, JsString, PrototypeAction, PrototypeCubicBezier, PrototypeEasingType,
    PrototypeOverlayPositionType, PrototypeSpring, PrototypeTransitionType, PrototypeTriggerType,
    SceneNode,
};

use crate::play::{
    EasingPlayback, MAX_TIMELINE_STEPS, PlayAnimation, PlayClick, PlaySession, animation_for,
    ease_playback, session_draw_key, shown_frame, start_session, timeout_reactions, top_frame_of,
    transition_ms,
};
use crate::port::rt::min as js_min;
use crate::scenes::PlayScenes;

/// A scripted click: the layer clicked and when, in milliseconds from the start of play.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineClick {
    pub at_ms: f64,
    pub node_id: JsString,
}

/// `TimelineOptions`: where play starts, the clicks to run, the cap and the tail.
#[derive(Clone, Debug)]
pub struct TimelineOptions {
    pub start_frame_id: JsString,
    pub clicks: Vec<TimelineClick>,
    pub max_ms: f64,
    pub tail_ms: f64,
}

/// A stretch of play that moves from one screen to the next over a transition's own length.
#[derive(Clone)]
pub struct TimelineTransition {
    pub from: PlaySession,
    pub to: PlaySession,
    pub start_ms: f64,
    pub end_ms: f64,
    /// The transition's own length, which keeps its pace when a later step cuts it short.
    pub fade_ms: f64,
    pub easing: Option<PrototypeEasingType>,
    pub easing_curve: Option<PrototypeCubicBezier>,
    pub easing_spring: Option<PrototypeSpring>,
    /// The screens as play showed them, with variable values and modes applied (`None` is the
    /// document itself).
    pub from_graph: Option<Rc<Graph>>,
    pub to_graph: Option<Rc<Graph>>,
}

/// A stretch of play: one screen held still, a crossfade, or a Smart animate.
#[derive(Clone)]
pub enum TimelineSegment {
    Hold {
        session: PlaySession,
        start_ms: f64,
        end_ms: f64,
        /// `None` is the document itself.
        graph: Option<Rc<Graph>>,
    },
    Dissolve(TimelineTransition),
    Smart(TimelineTransition),
}

impl TimelineSegment {
    pub fn start_ms(&self) -> f64 {
        match self {
            TimelineSegment::Hold { start_ms, .. } => *start_ms,
            TimelineSegment::Dissolve(t) | TimelineSegment::Smart(t) => t.start_ms,
        }
    }

    pub fn end_ms(&self) -> f64 {
        match self {
            TimelineSegment::Hold { end_ms, .. } => *end_ms,
            TimelineSegment::Dissolve(t) | TimelineSegment::Smart(t) => t.end_ms,
        }
    }

    fn set_end_ms(&mut self, end_ms: f64) {
        match self {
            TimelineSegment::Hold { end_ms: value, .. } => *value = end_ms,
            TimelineSegment::Dissolve(t) | TimelineSegment::Smart(t) => t.end_ms = end_ms,
        }
    }
}

/// One step play took: when, the frame it shows afterwards, what started it, and how it moved.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineStep {
    pub at_ms: f64,
    pub frame_id: JsString,
    pub trigger: PrototypeTriggerType,
    pub transition: PrototypeTransitionType,
}

/// A played timeline (`Timeline`).
#[derive(Clone)]
pub struct Timeline {
    pub segments: Vec<TimelineSegment>,
    pub duration_ms: f64,
    /// Clicks the walk never ran: past the cap, or on a layer whose hit runs no reaction.
    pub skipped_clicks: Vec<TimelineClick>,
    /// Play came back to the screen it started on, so the clip repeats seamlessly.
    pub loops: bool,
    /// The flow went on past `maxMs`, where the timeline stops.
    pub truncated: bool,
    pub steps: Vec<TimelineStep>,
    /// Where each overlay frame play opened sits over the screen, from the action that opened it.
    pub overlay_positions: IndexMap<JsString, PrototypeOverlayPositionType>,
}

/// What a timeline shows at a moment (`TimelineFrame`).
pub enum TimelineFrame<'a> {
    Hold {
        session: &'a PlaySession,
        graph: Option<&'a Graph>,
    },
    Mix {
        from: &'a PlaySession,
        to: &'a PlaySession,
        mix: f64,
        from_graph: Option<&'a Graph>,
        to_graph: Option<&'a Graph>,
    },
    Smart {
        smart: &'a TimelineTransition,
        progress: f64,
    },
}

/// Why a flow cannot be played: the start frame has nothing to follow, or anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineErrorReason {
    NothingToFollow,
    Invalid,
}

impl TimelineErrorReason {
    pub fn as_str(self) -> &'static str {
        match self {
            TimelineErrorReason::NothingToFollow => "nothing-to-follow",
            TimelineErrorReason::Invalid => "invalid",
        }
    }
}

/// A flow that cannot be played as asked, with a message naming the frame or click at fault.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineError {
    pub message: String,
    pub reason: TimelineErrorReason,
}

impl TimelineError {
    pub fn new(message: impl Into<String>, reason: TimelineErrorReason) -> Self {
        TimelineError {
            message: message.into(),
            reason,
        }
    }

    fn invalid(message: impl Into<String>) -> Self {
        TimelineError::new(message, TimelineErrorReason::Invalid)
    }
}

impl fmt::Display for TimelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TimelineError: {}", self.message)
    }
}

impl std::error::Error for TimelineError {}

fn graph_error(message: String) -> TimelineError {
    TimelineError::invalid(message)
}

fn text_of(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn name_of(graph: &Graph, id: &JsString) -> String {
    graph
        .node(id)
        .and_then(|node| node.name.value())
        .map(text_of)
        .unwrap_or_else(|| text_of(id))
}

fn seconds(ms: f64) -> String {
    format!("{:.2} s", ms / 1000.0)
}

/// Whether `node` sits in `frame_id`, or is that frame.
fn is_inside(graph: &Graph, node: &SceneNode, frame_id: &JsString) -> bool {
    let mut current = Some(node.clone());
    while let Some(node) = current {
        let id = node.id.value().cloned().unwrap_or_default();
        if id == *frame_id {
            return true;
        }
        current = match &node.parent_id {
            Field::Value(Some(parent)) if !parent.0.is_empty() => graph.node(parent).cloned(),
            _ => None,
        };
    }
    false
}

/// The action a click on `node_id` runs: the layer or its nearest ancestor inside the shown
/// frame with an `ON_CLICK` reaction. `Err` when the layer is not on the shown frame.
fn click_action(
    graph: &Graph,
    session: &PlaySession,
    click: &TimelineClick,
    index: usize,
) -> Result<Option<PrototypeAction>, TimelineError> {
    let shown = shown_frame(session);
    let node = graph.node(&click.node_id);
    let inside = node.is_some_and(|node| is_inside(graph, node, &shown));
    if !inside {
        let name = match node {
            Some(_node) => name_of(graph, &click.node_id),
            None => text_of(&click.node_id),
        };
        return Err(TimelineError::invalid(format!(
            "click {}: '{}' is not on the shown frame '{}' at {}",
            index + 1,
            name,
            name_of(graph, &shown),
            seconds(click.at_ms)
        )));
    }
    let Some(mut current) = node.cloned() else {
        return Ok(None);
    };
    loop {
        let reaction = current
            .prototype_reactions
            .value()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .find(|candidate| candidate.trigger.type_ == PrototypeTriggerType::OnClick);
        if let Some(action) = reaction.and_then(|reaction| reaction.actions.first()) {
            return Ok(Some(action.clone()));
        }
        let current_id = current.id.value().cloned().unwrap_or_default();
        if current_id == shown {
            return Ok(None);
        }
        let parent = match &current.parent_id {
            Field::Value(Some(parent)) if !parent.0.is_empty() => graph.node(parent).cloned(),
            _ => None,
        };
        match parent {
            Some(parent) => current = parent,
            None => return Ok(None),
        }
    }
}

#[derive(Clone, Debug)]
struct ArmedTimer {
    at_ms: f64,
    source_id: JsString,
    action: PrototypeAction,
}

/// The shown frame's After delay reactions, each due `delay` after the frame finished entering.
fn arm_timers(graph: &Graph, session: &PlaySession, ready_ms: f64) -> Vec<ArmedTimer> {
    let source_id = shown_frame(session);
    let mut timers: Vec<ArmedTimer> = timeout_reactions(graph, session)
        .into_iter()
        .map(|entry| ArmedTimer {
            at_ms: ready_ms + entry.delay_ms,
            source_id: source_id.clone(),
            action: entry.action,
        })
        .collect();
    timers.sort_by(|a, b| {
        (a.at_ms - b.at_ms)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    timers
}

/// Play in progress on the virtual clock: what is shown, since when, and what is due next.
struct Walk<'d> {
    graph: &'d Graph,
    play: PlayScenes<'d>,
    session: PlaySession,
    /// The shown screen as play draws it now; `None` is the document itself.
    state_graph: Option<Rc<Graph>>,
    /// When the shown screen finished entering; its After delays count from here.
    ready_ms: f64,
    timers: Vec<ArmedTimer>,
    clicks: Vec<TimelineClick>,
    click_index: usize,
    skipped_clicks: Vec<TimelineClick>,
    segments: Vec<TimelineSegment>,
    steps: Vec<TimelineStep>,
    overlay_positions: IndexMap<JsString, PrototypeOverlayPositionType>,
}

#[derive(Clone, Debug)]
struct WalkEvent {
    at_ms: f64,
    source_id: JsString,
    action: Option<PrototypeAction>,
    trigger: PrototypeTriggerType,
}

struct AdvanceEvent {
    at_ms: f64,
    action: PrototypeAction,
    trigger: PrototypeTriggerType,
}

/// Play at its start frame, which must be a top-level frame with something to follow.
fn start_walk<'d>(
    graph: &'d Graph,
    play: PlayScenes<'d>,
    options: &TimelineOptions,
) -> Result<(Walk<'d>, String), TimelineError> {
    let start = graph.node(&options.start_frame_id).cloned();
    let is_top = start
        .as_ref()
        .is_some_and(|node| top_frame_of(graph, Some(node)).as_ref() == node.id.value());
    if !is_top {
        let name = match &start {
            Some(node) => node
                .name
                .value()
                .map(text_of)
                .unwrap_or_else(|| text_of(&options.start_frame_id)),
            None => text_of(&options.start_frame_id),
        };
        return Err(TimelineError::invalid(format!(
            "'{name}' is not a top-level frame"
        )));
    }
    let Some(start) = start else {
        return Err(TimelineError::invalid(format!(
            "'{}' is not a top-level frame",
            text_of(&options.start_frame_id)
        )));
    };
    let start_id = start.id.value().cloned().unwrap_or_default();
    let session = start_session(&start_id);
    let mut clicks = options.clicks.clone();
    clicks.sort_by(|a, b| {
        (a.at_ms - b.at_ms)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let timers = arm_timers(graph, &session, 0.0);
    let start_name = start
        .name
        .value()
        .map(text_of)
        .unwrap_or_else(|| text_of(&start_id));
    let walk = Walk {
        graph,
        play,
        session,
        state_graph: None,
        ready_ms: 0.0,
        timers,
        clicks,
        click_index: 0,
        skipped_clicks: Vec::new(),
        segments: Vec::new(),
        steps: Vec::new(),
        overlay_positions: IndexMap::new(),
    };
    if walk.timers.is_empty() && walk.clicks.is_empty() {
        return Err(TimelineError::new(
            format!("'{start_name}' has no After delay interaction to follow"),
            TimelineErrorReason::NothingToFollow,
        ));
    }
    Ok((walk, start_name))
}

/// Holds the shown screen from when it finished entering until `end_ms`.
fn hold(walk: &mut Walk<'_>, end_ms: f64, graph: Option<Rc<Graph>>) {
    if end_ms <= walk.ready_ms {
        return;
    }
    walk.segments.push(TimelineSegment::Hold {
        session: walk.session.clone(),
        start_ms: walk.ready_ms,
        end_ms,
        graph,
    });
}

/// The earliest due timer or click, taken off its queue; `None` when nothing else will happen.
fn take_next_event(walk: &mut Walk<'_>) -> Result<Option<WalkEvent>, TimelineError> {
    let timer = walk.timers.first().cloned();
    let click = walk.clicks.get(walk.click_index).cloned();
    if let Some(timer) = &timer
        && (click.is_none() || timer.at_ms <= click.as_ref().map_or(f64::INFINITY, |c| c.at_ms))
    {
        walk.timers.remove(0);
        return Ok(Some(WalkEvent {
            at_ms: timer.at_ms,
            source_id: timer.source_id.clone(),
            action: Some(timer.action.clone()),
            trigger: PrototypeTriggerType::AfterTimeout,
        }));
    }
    let Some(click) = click else {
        return Ok(None);
    };
    let action = click_action(walk.graph, &walk.session, &click, walk.click_index)?;
    walk.click_index += 1;
    if action.is_none() {
        walk.skipped_clicks.push(click.clone());
    }
    Ok(Some(WalkEvent {
        at_ms: click.at_ms,
        source_id: click.node_id,
        action,
        trigger: PrototypeTriggerType::OnClick,
    }))
}

/// The earliest event's time without taking it, or infinity when nothing else will happen.
fn next_event_at(walk: &Walk<'_>) -> f64 {
    let timer_at = walk
        .timers
        .first()
        .map_or(f64::INFINITY, |timer| timer.at_ms);
    let click_at = walk
        .clicks
        .get(walk.click_index)
        .map_or(f64::INFINITY, |click| click.at_ms);
    js_min(timer_at, click_at)
}

/// Runs `action` at `at_ms`, recording the hold before it, its transition, and the step.
fn advance(
    walk: &mut Walk<'_>,
    event: &AdvanceEvent,
    next: PlaySession,
) -> Result<(), TimelineError> {
    let at_ms = event.at_ms;
    let action = &event.action;
    let from_graph = walk.state_graph.clone();
    let to_graph = if walk.play.has_variables() {
        Some(Rc::new(
            walk.play
                .clone_graph_for(&shown_frame(&next))
                .map_err(graph_error)?,
        ))
    } else {
        None
    };
    if let Some(running) = walk.segments.last_mut()
        && !matches!(running, TimelineSegment::Hold { .. })
        && running.end_ms() > at_ms
    {
        running.set_end_ms(at_ms);
    }
    let current_graph = walk.state_graph.clone();
    hold(walk, at_ms, current_graph);
    let duration_ms = transition_ms(action);
    let animation = animation_for(&walk.session, action);
    if animation != PlayAnimation::Cut {
        let (easing, easing_curve, easing_spring) = match action {
            PrototypeAction::PrototypeNodeAction(node) => match node.transition.easing.value() {
                Some(kind) => (
                    Some(*kind),
                    node.transition.easing_curve.value().cloned(),
                    node.transition.easing_spring.value().cloned(),
                ),
                None => (None, None, None),
            },
            _ => (None, None, None),
        };
        let transition = TimelineTransition {
            from: walk.session.clone(),
            to: next.clone(),
            start_ms: at_ms,
            end_ms: at_ms + duration_ms,
            fade_ms: duration_ms,
            easing,
            easing_curve,
            easing_spring,
            from_graph: from_graph.clone(),
            to_graph: to_graph.clone(),
        };
        if animation == PlayAnimation::Smart {
            walk.segments.push(TimelineSegment::Smart(transition));
        } else {
            walk.segments.push(TimelineSegment::Dissolve(transition));
        }
    }
    let transition_type = match action {
        PrototypeAction::PrototypeNodeAction(node) if duration_ms > 0.0 => node.transition.type_,
        _ => PrototypeTransitionType::Instant,
    };
    walk.steps.push(TimelineStep {
        at_ms,
        frame_id: shown_frame(&next),
        trigger: event.trigger,
        transition: transition_type,
    });
    if let PrototypeAction::PrototypeNodeAction(node) = action
        && node.navigation == scene_graph::types::PrototypeNavigationType::Overlay
        && let Some(node_id) = &node.node_id
        && !node_id.0.is_empty()
    {
        walk.overlay_positions
            .insert(node_id.clone(), node.overlay_position);
    }
    walk.session = next;
    walk.state_graph = to_graph;
    walk.ready_ms = at_ms + duration_ms;
    walk.timers = arm_timers(walk.graph, &walk.session, walk.ready_ms);
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Ends,
    Loops,
    Truncated,
}

fn finish(walk: Walk<'_>, duration_ms: f64, end: End) -> Timeline {
    let skipped = walk.clicks[walk.click_index..].to_vec();
    let mut skipped_clicks = walk.skipped_clicks;
    skipped_clicks.extend(skipped);
    Timeline {
        segments: walk.segments,
        duration_ms,
        loops: end == End::Loops,
        truncated: end == End::Truncated,
        steps: walk.steps,
        overlay_positions: walk.overlay_positions,
        skipped_clicks,
    }
}

/// Plays a prototype on a virtual clock, from `start_frame_id`, following its After delay
/// reactions and the scripted clicks as the player would without waiting for real time.
pub fn plan_timeline(graph: &Graph, options: &TimelineOptions) -> Result<Timeline, TimelineError> {
    let play = PlayScenes::new(graph);
    let (mut walk, start_name) = start_walk(graph, play, options)?;
    let start_key = session_draw_key(&walk.session);

    for _taken in 0..=MAX_TIMELINE_STEPS {
        let due_at = next_event_at(&walk);
        if due_at >= options.max_ms {
            let end_ms = js_min(walk.ready_ms + options.tail_ms, options.max_ms);
            // More is due past the cap, or the cap falls before the last transition has ended.
            let truncated = due_at != f64::INFINITY || walk.ready_ms > options.max_ms;
            let graph_now = walk.state_graph.clone();
            hold(
                &mut walk,
                if truncated { options.max_ms } else { end_ms },
                graph_now,
            );
            if !truncated && end_ms <= walk.ready_ms {
                walk.segments.push(TimelineSegment::Hold {
                    session: walk.session.clone(),
                    start_ms: walk.ready_ms,
                    end_ms: walk.ready_ms,
                    graph: None,
                });
            }
            return Ok(if truncated {
                finish(walk, options.max_ms, End::Truncated)
            } else {
                finish(walk, end_ms, End::Ends)
            });
        }
        let event = take_next_event(&mut walk)?;
        let Some(event) = event.filter(|event| event.action.is_some()) else {
            continue;
        };
        let action = event
            .action
            .clone()
            .unwrap_or(PrototypeAction::PrototypeBackAction(
                scene_graph::types::PrototypeBackAction {
                    type_: scene_graph::types::PrototypeBackActionType::Back,
                },
            ));
        let transition = match &action {
            PrototypeAction::PrototypeNodeAction(node) => Some(node.transition.clone()),
            _ => None,
        };
        let result = walk
            .play
            .run(
                &walk.session,
                &PlayClick {
                    source_id: event.source_id.clone(),
                    action: action.clone(),
                    transition,
                },
                Some(&shown_frame(&walk.session)),
            )
            .map_err(graph_error)?;
        if let Some(refused) = &result.variables_refused {
            return Err(TimelineError::invalid(format!(
                "Could not run a variable action at {}: {}",
                seconds(event.at_ms),
                refused
            )));
        }
        let resolved = result.action.clone().unwrap_or_else(|| action.clone());
        let next = result.session.clone();
        if next == walk.session {
            // A variable or mode change shows at once, without a transition or a step.
            if result.repaint == Some(true) {
                let graph_now = walk.state_graph.clone();
                hold(&mut walk, event.at_ms, graph_now);
                walk.ready_ms = event.at_ms;
                walk.state_graph = if walk.play.has_variables() {
                    Some(Rc::new(
                        walk.play
                            .clone_graph_for(&shown_frame(&walk.session))
                            .map_err(graph_error)?,
                    ))
                } else {
                    None
                };
            }
            continue;
        }
        advance(
            &mut walk,
            &AdvanceEvent {
                at_ms: event.at_ms,
                action: resolved,
                trigger: event.trigger,
            },
            next,
        )?;

        if session_draw_key(&walk.session) == start_key && walk.click_index >= walk.clicks.len() {
            if walk.ready_ms == 0.0 {
                return Err(TimelineError::invalid(format!(
                    "The flow loops back to '{start_name}' at once"
                )));
            }
            if walk.ready_ms > options.max_ms {
                return Ok(finish(walk, options.max_ms, End::Truncated));
            }
            let ready_ms = walk.ready_ms;
            return Ok(finish(walk, ready_ms, End::Loops));
        }
    }
    Err(TimelineError::invalid(format!(
        "The flow takes more than {MAX_TIMELINE_STEPS} steps"
    )))
}

/// What the timeline shows at `at_ms`; past its end, the last screen it shows.
pub fn frame_at<'t>(
    timeline: &'t Timeline,
    at_ms: f64,
) -> Result<TimelineFrame<'t>, TimelineError> {
    for segment in &timeline.segments {
        if at_ms >= segment.end_ms() {
            continue;
        }
        match segment {
            TimelineSegment::Hold { session, graph, .. } => {
                return Ok(TimelineFrame::Hold {
                    session,
                    graph: graph.as_deref(),
                });
            }
            TimelineSegment::Smart(transition) => {
                let progress = (at_ms - transition.start_ms) / transition.fade_ms;
                return Ok(TimelineFrame::Smart {
                    smart: transition,
                    progress,
                });
            }
            TimelineSegment::Dissolve(transition) => {
                let progress = (at_ms - transition.start_ms) / transition.fade_ms;
                let mix = ease_playback(
                    transition.easing,
                    progress,
                    &EasingPlayback {
                        curve: transition.easing_curve.clone(),
                        spring: transition.easing_spring.clone(),
                        duration: Some(transition.fade_ms / 1000.0),
                    },
                )
                .map_err(graph_error)?;
                return Ok(TimelineFrame::Mix {
                    from: &transition.from,
                    to: &transition.to,
                    mix,
                    from_graph: transition.from_graph.as_deref(),
                    to_graph: transition.to_graph.as_deref(),
                });
            }
        }
    }
    let Some(last) = timeline.segments.last() else {
        return Err(TimelineError::invalid("The timeline is empty"));
    };
    let session = match last {
        TimelineSegment::Hold { session, .. } => session,
        TimelineSegment::Dissolve(t) | TimelineSegment::Smart(t) => &t.to,
    };
    Ok(TimelineFrame::Hold {
        session,
        graph: None,
    })
}
