//! The API the play/preview window calls: open a play session on a top-level frame, step time,
//! deliver pointer or key events, get the frame to draw (and snapshot it), read the overlay
//! stack, and close. Time comes from the caller (`step_time`); nothing here reads a clock.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::types::{
    JsString, PrototypeAction, PrototypeBackAction, PrototypeBackActionType, PrototypeCloseAction,
    PrototypeCloseActionType, PrototypeTriggerType,
};

use crate::play::{
    EasingPlayback, PlayAnimation, PlayClick, PlaySession, animation_for, ease_playback,
    reaction_at, restart_session, shown_frame, start_session, top_frame_of, transition_ms,
};
use crate::port::rt::R;
use crate::scenes::{PlayScenes, PlayStep};
use crate::smart_animate::{PlayFrame, SmartAnimation, create_smart_animation};
use crate::snapshot::{SnapshotOptions, SnapshotRenderer, snapshot_play_frame};

/// A key the play window delivers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowKey {
    /// Escape: closes the top overlay when one is open, else closes the window.
    Escape,
    /// Backspace: runs Back.
    Back,
    /// R: restarts play from its start frame.
    Restart,
}

#[expect(
    clippy::large_enum_variant,
    reason = "the window holds at most one transition; a dissolve carries its two sessions and graphs"
)]
enum WindowAnimation {
    Dissolve {
        from: PlaySession,
        to: PlaySession,
        from_graph: Option<Rc<Graph>>,
        to_graph: Option<Rc<Graph>>,
        start_ms: f64,
        duration_ms: f64,
        easing: Option<scene_graph::types::PrototypeEasingType>,
        easing_curve: Option<scene_graph::types::PrototypeCubicBezier>,
        easing_spring: Option<scene_graph::types::PrototypeSpring>,
    },
    Smart {
        animation: Box<SmartAnimation>,
        start_ms: f64,
        duration_ms: f64,
    },
}

/// What the window draws now: one frame, two mixed by a dissolve, or a posed Smart animate.
pub enum DrawFrame<'a> {
    Frame {
        graph: &'a Graph,
        frame_id: JsString,
        session: &'a PlaySession,
        overlays: &'a [JsString],
    },
    Dissolve {
        from: &'a PlaySession,
        to: &'a PlaySession,
        mix: f64,
        from_graph: &'a Graph,
        to_graph: &'a Graph,
        overlays: &'a [JsString],
    },
    Smart {
        animation: &'a SmartAnimation,
        progress: f64,
        overlays: &'a [JsString],
    },
}

/// A play/preview window over a document graph.
pub struct PlayWindow<'d> {
    document: &'d Graph,
    play: PlayScenes<'d>,
    session: PlaySession,
    now_ms: f64,
    animation: Option<WindowAnimation>,
    closed: bool,
}

impl<'d> PlayWindow<'d> {
    /// Opens play on `frame_id`, which must be a top-level frame.
    pub fn open(document: &'d Graph, frame_id: &JsString) -> R<Self> {
        let node = document
            .node(frame_id)
            .ok_or_else(|| format!("'{}' is not a top-level frame", frame_id.spelled()))?;
        if top_frame_of(document, Some(node)).as_ref() != Some(frame_id) {
            return Err(format!("'{}' is not a top-level frame", frame_id.spelled()));
        }
        Ok(PlayWindow {
            document,
            play: PlayScenes::new(document),
            session: start_session(frame_id),
            now_ms: 0.0,
            animation: None,
            closed: false,
        })
    }

    /// The current session.
    pub fn session(&self) -> &PlaySession {
        &self.session
    }

    /// The frame on screen: the top overlay when one is open, else the base frame.
    pub fn shown_frame(&self) -> JsString {
        shown_frame(&self.session)
    }

    /// The overlay stack, bottom first.
    pub fn overlays(&self) -> &[JsString] {
        &self.session.overlays
    }

    /// The virtual clock in milliseconds.
    pub fn now_ms(&self) -> f64 {
        self.now_ms
    }

    /// Whether `close` was called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Advances the virtual clock, finishing a transition that has run its time.
    pub fn step_time(&mut self, delta_ms: f64) {
        self.now_ms += delta_ms;
        let done = match &self.animation {
            Some(WindowAnimation::Dissolve {
                start_ms,
                duration_ms,
                ..
            })
            | Some(WindowAnimation::Smart {
                start_ms,
                duration_ms,
                ..
            }) => self.now_ms >= start_ms + duration_ms,
            None => false,
        };
        if done {
            self.animation = None;
        }
    }

    /// Delivers a pointer event at a point in the shown frame's coordinates. `Some(step)` when a
    /// reaction ran.
    pub fn pointer_event(
        &mut self,
        x: f64,
        y: f64,
        trigger: PrototypeTriggerType,
    ) -> R<Option<PlayStep>> {
        if self.closed {
            return Ok(None);
        }
        let shown = shown_frame(&self.session);
        let scroll = self.play.scroll().clone();
        let click = {
            let graph = self.play.graph_for_mut(&shown)?;
            reaction_at(graph, &self.session, x, y, trigger, &scroll)
        };
        let Some(click) = click else {
            return Ok(None);
        };
        self.run_click(&click, &shown).map(Some)
    }

    /// Delivers a key event. Returns the step when it ran a reaction.
    pub fn key_event(&mut self, key: WindowKey) -> R<Option<PlayStep>> {
        if self.closed {
            return Ok(None);
        }
        match key {
            WindowKey::Escape => {
                if self.session.overlays.is_empty() {
                    self.close();
                    return Ok(None);
                }
                let shown = shown_frame(&self.session);
                let click = PlayClick {
                    source_id: shown.clone(),
                    action: PrototypeAction::PrototypeCloseAction(PrototypeCloseAction {
                        type_: PrototypeCloseActionType::Close,
                    }),
                    transition: None,
                };
                self.run_click(&click, &shown).map(Some)
            }
            WindowKey::Back => {
                let shown = shown_frame(&self.session);
                let click = PlayClick {
                    source_id: shown.clone(),
                    action: PrototypeAction::PrototypeBackAction(PrototypeBackAction {
                        type_: PrototypeBackActionType::Back,
                    }),
                    transition: None,
                };
                self.run_click(&click, &shown).map(Some)
            }
            WindowKey::Restart => {
                self.session = restart_session(&self.session);
                self.animation = None;
                self.play.clear();
                Ok(None)
            }
        }
    }

    fn run_click(&mut self, click: &PlayClick, shown: &JsString) -> R<PlayStep> {
        let before = self.session.clone();
        let mut step = self.play.run(&before, click, Some(shown))?;
        let after = step.session.clone();
        let duration_ms = transition_ms(&click.action);
        if let Some(animation) = step.animation.take() {
            self.animation = Some(WindowAnimation::Smart {
                animation: Box::new(animation),
                start_ms: self.now_ms,
                duration_ms,
            });
        } else if step.changed.is_none() {
            let animation = animation_for(&before, &click.action);
            if animation != PlayAnimation::Cut && duration_ms > 0.0 {
                self.start_transition(&before, &after, click, animation, duration_ms)?;
            }
        }
        self.session = after;
        Ok(step)
    }

    fn start_transition(
        &mut self,
        before: &PlaySession,
        after: &PlaySession,
        click: &PlayClick,
        animation: PlayAnimation,
        duration_ms: f64,
    ) -> R<()> {
        let node_transition = match &click.action {
            PrototypeAction::PrototypeNodeAction(node) => Some(&node.transition),
            _ => None,
        };
        let easing = node_transition.and_then(|t| t.easing.value().copied());
        let easing_curve = node_transition.and_then(|t| t.easing_curve.value().cloned());
        let easing_spring = node_transition.and_then(|t| t.easing_spring.value().cloned());
        if animation == PlayAnimation::Smart {
            let from_owned = if self.play.has_variables() {
                Some(self.play.clone_graph_for(&shown_frame(before))?)
            } else {
                None
            };
            let to_owned = if self.play.has_variables() {
                Some(self.play.clone_graph_for(&shown_frame(after))?)
            } else {
                None
            };
            let from_frame = PlayFrame {
                graph: from_owned.as_ref().unwrap_or(self.document),
                root_id: shown_frame(before),
            };
            let to_frame = PlayFrame {
                graph: to_owned.as_ref().unwrap_or(self.document),
                root_id: shown_frame(after),
            };
            let playback = EasingPlayback {
                curve: easing_curve,
                spring: easing_spring,
                duration: Some(duration_ms / 1000.0),
            };
            let smart = create_smart_animation(&from_frame, &to_frame, easing, playback)?;
            self.animation = Some(WindowAnimation::Smart {
                animation: Box::new(smart),
                start_ms: self.now_ms,
                duration_ms,
            });
            return Ok(());
        }
        let from_graph = if self.play.has_variables() {
            Some(Rc::new(self.play.clone_graph_for(&shown_frame(before))?))
        } else {
            None
        };
        let to_graph = if self.play.has_variables() {
            Some(Rc::new(self.play.clone_graph_for(&shown_frame(after))?))
        } else {
            None
        };
        self.animation = Some(WindowAnimation::Dissolve {
            from: before.clone(),
            to: after.clone(),
            from_graph,
            to_graph,
            start_ms: self.now_ms,
            duration_ms,
            easing,
            easing_curve,
            easing_spring,
        });
        Ok(())
    }

    /// The frame to draw now.
    pub fn frame_to_draw(&mut self) -> R<DrawFrame<'_>> {
        match &self.animation {
            Some(WindowAnimation::Smart {
                animation,
                start_ms,
                duration_ms,
            }) => {
                let progress = (self.now_ms - start_ms) / duration_ms;
                Ok(DrawFrame::Smart {
                    animation: animation.as_ref(),
                    progress,
                    overlays: &self.session.overlays,
                })
            }
            Some(WindowAnimation::Dissolve {
                from,
                to,
                from_graph,
                to_graph,
                start_ms,
                duration_ms,
                easing,
                easing_curve,
                easing_spring,
            }) => {
                let progress = (self.now_ms - start_ms) / duration_ms;
                let mix = ease_playback(
                    *easing,
                    progress,
                    &EasingPlayback {
                        curve: easing_curve.clone(),
                        spring: easing_spring.clone(),
                        duration: Some(duration_ms / 1000.0),
                    },
                )?;
                let document = self.document;
                Ok(DrawFrame::Dissolve {
                    from,
                    to,
                    mix,
                    from_graph: from_graph.as_deref().unwrap_or(document),
                    to_graph: to_graph.as_deref().unwrap_or(document),
                    overlays: &self.session.overlays,
                })
            }
            None => {
                let shown = shown_frame(&self.session);
                let graph = self.play.graph_for(&shown)?;
                Ok(DrawFrame::Frame {
                    graph,
                    frame_id: shown,
                    session: &self.session,
                    overlays: &self.session.overlays,
                })
            }
        }
    }

    /// Snapshots the frame to draw now as PNG bytes through the renderer seam.
    pub fn snapshot(
        &mut self,
        renderer: &mut dyn SnapshotRenderer,
        scale: f64,
    ) -> R<Option<Vec<u8>>> {
        let scroll = self.play.scroll().clone();
        match &self.animation {
            Some(WindowAnimation::Smart { animation, .. }) => {
                let touched: Vec<JsString> = animation.touched.iter().cloned().collect();
                Ok(snapshot_play_frame(
                    renderer,
                    &animation.graph,
                    &animation.root_id,
                    &SnapshotOptions {
                        scale,
                        scroll: None,
                        touched: Some(&touched),
                    },
                ))
            }
            Some(WindowAnimation::Dissolve { to, to_graph, .. }) => {
                let frame_id = shown_frame(to);
                let graph = to_graph.as_deref().unwrap_or(self.document);
                Ok(snapshot_play_frame(
                    renderer,
                    graph,
                    &frame_id,
                    &SnapshotOptions {
                        scale,
                        scroll: Some(&scroll),
                        touched: None,
                    },
                ))
            }
            None => {
                let shown = shown_frame(&self.session);
                let touched: Vec<JsString> = match self.play.views().get(&shown) {
                    Some(scene) => scene.touched.iter().cloned().collect(),
                    None => Vec::new(),
                };
                let graph_ref = if self.play.views().contains_key(&shown) {
                    match self.play.scenes_get(&shown) {
                        Some(scene) => scene,
                        None => self.document,
                    }
                } else {
                    self.document
                };
                Ok(snapshot_play_frame(
                    renderer,
                    graph_ref,
                    &shown,
                    &SnapshotOptions {
                        scale,
                        scroll: Some(&scroll),
                        touched: Some(&touched),
                    },
                ))
            }
        }
    }

    /// Closes the window, forgetting its copies.
    pub fn close(&mut self) {
        self.closed = true;
        self.animation = None;
        self.play.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::scene::{Graph, IdGen};
    use scene_graph::types::{
        NodeField, NodePatch, PrototypeNavigationType, PrototypeNodeAction,
        PrototypeNodeActionType, PrototypeOverlayPositionType, PrototypeReaction,
        PrototypeTransition, PrototypeTransitionType, PrototypeTrigger, PrototypeTriggerType, Slot,
    };

    fn graph() -> Graph {
        let mut next = 0u32;
        let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        Graph::new(ids).expect("graph")
    }

    fn js(text: &str) -> JsString {
        JsString(text.encode_utf16().collect())
    }

    fn node_action(
        node_id: &str,
        navigation: PrototypeNavigationType,
        transition: PrototypeTransitionType,
        duration: f64,
    ) -> PrototypeAction {
        PrototypeAction::PrototypeNodeAction(PrototypeNodeAction {
            navigation,
            node_id: Some(js(node_id)),
            overlay_position: PrototypeOverlayPositionType::TopCenter,
            transition: PrototypeTransition {
                duration,
                easing: scene_graph::types::Field::Absent,
                easing_curve: scene_graph::types::Field::Absent,
                easing_spring: scene_graph::types::Field::Absent,
                type_: transition,
            },
            type_: PrototypeNodeActionType::Node,
        })
    }

    fn click_reaction(id: &str, action: PrototypeAction) -> PrototypeReaction {
        PrototypeReaction {
            actions: vec![action],
            id: js(id),
            trigger: PrototypeTrigger {
                delay: 0.0,
                type_: PrototypeTriggerType::OnClick,
            },
        }
    }

    fn react(g: &mut Graph, id: &str, action: PrototypeAction) {
        g.update_node(
            &js(id),
            NodePatch(vec![NodeField::Prototypereactions(Slot::Value(vec![
                click_reaction("r", action),
            ]))]),
        )
        .expect("reaction");
    }

    fn scene() -> (Graph, JsString, JsString, JsString) {
        let mut g = graph();
        let page = g.get_pages(false)[0].clone();
        let mut create =
            |id: &str, kind: &str, parent: &JsString, x: f64, width: f64, height: f64| {
                g.create_node_with_id(&js(id), kind, Some(parent), &NodePatch(Vec::new()))
                    .expect("node");
                g.update_node(
                    &js(id),
                    NodePatch(vec![
                        NodeField::X(Slot::Value(x)),
                        NodeField::Y(Slot::Value(10.0)),
                        NodeField::Width(Slot::Value(width)),
                        NodeField::Height(Slot::Value(height)),
                    ]),
                )
                .expect("geometry");
            };
        create("a", "FRAME", &page, 0.0, 200.0, 200.0);
        create("b", "FRAME", &page, 400.0, 200.0, 200.0);
        create("ov", "FRAME", &page, 0.0, 100.0, 100.0);
        create("go", "RECTANGLE", &js("a"), 10.0, 20.0, 20.0);
        create("open", "RECTANGLE", &js("a"), 50.0, 20.0, 20.0);
        create("close", "RECTANGLE", &js("ov"), 0.0, 10.0, 10.0);
        react(
            &mut g,
            "go",
            node_action(
                "b",
                PrototypeNavigationType::Navigate,
                PrototypeTransitionType::Dissolve,
                0.15,
            ),
        );
        react(
            &mut g,
            "open",
            node_action(
                "ov",
                PrototypeNavigationType::Overlay,
                PrototypeTransitionType::Dissolve,
                0.1,
            ),
        );
        react(
            &mut g,
            "close",
            PrototypeAction::PrototypeCloseAction(PrototypeCloseAction {
                type_: PrototypeCloseActionType::Close,
            }),
        );
        (g, js("a"), js("b"), js("ov"))
    }

    #[test]
    fn opens_delivers_pointer_and_steps_a_transition() {
        let (g, a, b, _) = scene();
        let mut window = PlayWindow::open(&g, &a).expect("open");
        assert_eq!(window.shown_frame(), a);
        assert!(
            window
                .pointer_event(300.0, 150.0, PrototypeTriggerType::OnClick)
                .expect("pointer")
                .is_none()
        );
        let step = window
            .pointer_event(15.0, 25.0, PrototypeTriggerType::OnClick)
            .expect("pointer")
            .expect("reaction");
        assert_eq!(step.session.frame_id, b);
        assert_eq!(window.shown_frame(), b);
        match window.frame_to_draw().expect("draw") {
            DrawFrame::Dissolve { from, to, mix, .. } => {
                assert_eq!(from.frame_id, a);
                assert_eq!(to.frame_id, b);
                assert_eq!(mix, 0.0);
            }
            _ => panic!("expected a dissolve while the transition runs"),
        }
        window.step_time(150.0);
        match window.frame_to_draw().expect("draw") {
            DrawFrame::Frame { frame_id, .. } => assert_eq!(frame_id, b),
            _ => panic!("expected the destination frame once the transition ends"),
        }
        let back = window
            .key_event(WindowKey::Back)
            .expect("key")
            .expect("step");
        assert_eq!(back.session.frame_id, a);
    }

    #[test]
    fn tracks_the_overlay_stack_and_closes() {
        let (g, a, _, ov) = scene();
        let mut window = PlayWindow::open(&g, &a).expect("open");
        let step = window
            .pointer_event(55.0, 25.0, PrototypeTriggerType::OnClick)
            .expect("pointer")
            .expect("reaction");
        assert_eq!(step.session.overlays, vec![ov.clone()]);
        assert_eq!(window.overlays(), &[ov]);
        assert_eq!(window.shown_frame(), js("ov"));
        let close = window
            .key_event(WindowKey::Escape)
            .expect("key")
            .expect("step");
        assert!(close.session.overlays.is_empty());
        assert!(!window.is_closed());
        assert!(window.key_event(WindowKey::Escape).expect("key").is_none());
        assert!(window.is_closed());
        assert!(window.key_event(WindowKey::Restart).expect("key").is_none());
    }

    #[test]
    fn refuses_a_frame_that_is_not_top_level() {
        let (g, _, _, _) = scene();
        assert!(PlayWindow::open(&g, &js("go")).is_err());
        assert!(PlayWindow::open(&g, &js("missing")).is_err());
    }
}
