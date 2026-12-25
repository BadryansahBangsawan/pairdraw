//! Every pointer on one canvas and the view that follows one of them (`presence/cursor-motion.ts`).
//!
//! The TS schedules its own frames. Here [`Stage::wake`] says when the caller should call
//! [`Stage::step`] next: at the next display frame while something glides, at a time while a
//! resting pointer floats, and not at all when nothing moves.

use crate::Point;
use crate::motion::{
    CURSOR_FLOAT_FRAME_MS, CURSOR_FLOAT_STOP_MS, CURSOR_GLIDE_MS, CURSOR_IDLE_MS, FOLLOW_GLIDE_MS,
    Glide, cursor_dots, cursor_float, ease_out_cubic,
};

/// Where a pointer should be, with the identity it keeps between updates so it can glide.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    /// The word its label says while it rests, such as `drawing`; the dots follow it.
    pub word: String,
    pub at: Point,
}

/// A pointer as it is drawn now.
#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    pub id: String,
    pub at: Point,
    /// The word and its climbing dots, once the pointer has rested for a moment.
    pub status: Option<String>,
}

/// The middle of the view on the canvas, and its zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewCenter {
    pub at: Point,
    pub zoom: f64,
}

/// When the stage wants [`Stage::step`] called again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wake {
    /// At the next display frame.
    Frame,
    /// At this time on the clock of [`Scene::now`].
    At(f64),
}

/// What one step draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub cursors: Vec<Cursor>,
    /// Where following moves the view in this step.
    pub view: Option<ViewCenter>,
}

struct Tracked {
    target: Target,
    glide: Glide,
    moved_at: f64,
    /// The float drawn most recently, so a move eases it out rather than snapping.
    offset: Point,
    /// The float a move started from.
    stop_from: Option<Point>,
}

struct ViewGlide {
    center: Glide,
    from_zoom: f64,
    to_zoom: f64,
}

/// The pointers of one canvas.
#[derive(Default)]
pub struct Stage {
    tracked: Vec<Tracked>,
    view: Option<ViewGlide>,
    wake: Option<Wake>,
}

/// What the canvas is like at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub now: f64,
    /// False with reduced motion: pointers and view move at once and nothing floats.
    pub animate: bool,
    /// Whether a resting pointer drifts a little, as the web app's does. The drawn one stands
    /// still, and costs no frames while it does.
    pub floats: bool,
    /// The view's switch for agents' pointers; hidden ones keep moving underneath.
    pub visible: bool,
    pub zoom: f64,
}

impl Stage {
    /// When to call [`Stage::step`] next; `None` when nothing moves or rests.
    pub fn wake(&self) -> Option<Wake> {
        self.wake
    }

    /// Shows the pointers at `targets`. Each one glides from where it is drawn now; a new one
    /// appears in place, one that is not listed goes.
    pub fn show(&mut self, targets: Vec<Target>, scene: Scene) -> Drawn {
        let now = scene.now;
        let mut before = std::mem::take(&mut self.tracked);
        self.tracked = targets
            .into_iter()
            .map(|target| {
                let was = before
                    .iter()
                    .position(|one| one.target.id == target.id)
                    .map(|at| before.swap_remove(at));
                let previous = was.as_ref().filter(|_| scene.animate).map(|one| one.glide);
                let glide = Glide::retarget(previous, target.at, now, CURSOR_GLIDE_MS);
                match was {
                    Some(was) if was.target.at == target.at => Tracked {
                        target,
                        glide,
                        ..was
                    },
                    // A new position ends the float from where it is drawn.
                    Some(was) => Tracked {
                        target,
                        glide,
                        moved_at: now,
                        offset: was.offset,
                        stop_from: Some(was.offset),
                    },
                    None => Tracked {
                        target,
                        glide,
                        moved_at: now,
                        offset: Point::default(),
                        stop_from: None,
                    },
                }
            })
            .collect();
        self.step(scene)
    }

    /// Draws every pointer where its glide is now, floats the resting ones and moves a view that
    /// follows.
    pub fn step(&mut self, scene: Scene) -> Drawn {
        let Scene {
            now,
            animate,
            floats,
            visible,
            zoom,
        } = scene;
        let zoom = if zoom == 0.0 { 1.0 } else { zoom };
        let (mut moving, mut floating) = (false, false);
        let mut next_rest = f64::INFINITY;
        let mut cursors = Vec::with_capacity(self.tracked.len());
        for one in &mut self.tracked {
            let (mut at, arrived) = one.glide.at(now);
            moving |= !arrived;
            if !visible {
                continue;
            }
            let mut offset = Point::default();
            let mut status = None;
            let still = now - one.moved_at;
            if still >= CURSOR_IDLE_MS {
                let rested = still - CURSOR_IDLE_MS;
                status = Some(format!(
                    "{}{}",
                    one.target.word,
                    cursor_dots(rested, animate)
                ));
                if animate && floats {
                    offset = cursor_float(rested);
                    floating = true;
                }
            } else {
                // Wake once when it comes to rest, so the label appears with motion off too.
                next_rest = next_rest.min(one.moved_at + CURSOR_IDLE_MS - now);
                if animate
                    && floats
                    && let Some(from) = one.stop_from
                    && still < CURSOR_FLOAT_STOP_MS
                {
                    let left = 1.0 - ease_out_cubic(still / CURSOR_FLOAT_STOP_MS);
                    offset = Point {
                        x: from.x * left,
                        y: from.y * left,
                    };
                    floating = true;
                }
            }
            one.offset = offset;
            at.x += offset.x / zoom;
            at.y += offset.y / zoom;
            cursors.push(Cursor {
                id: one.target.id.clone(),
                at,
                status,
            });
        }
        let view = self.view.as_ref().map(|view| {
            let (at, arrived) = view.center.at(now);
            let t = if arrived {
                1.0
            } else {
                view.center.progress(now).clamp(0.0, 1.0)
            };
            // Zoom changes by ratio, so it eases evenly whether it doubles or halves.
            let zoom = view.from_zoom * (view.to_zoom / view.from_zoom).powf(t);
            (ViewCenter { at, zoom }, arrived)
        });
        if let Some((_, arrived)) = view {
            if arrived {
                self.view = None;
            } else {
                moving = true;
            }
        }
        self.wake = if moving {
            animate.then_some(Wake::Frame)
        } else if floating {
            Some(Wake::At(now + CURSOR_FLOAT_FRAME_MS))
        } else if next_rest.is_finite() {
            Some(Wake::At(now + next_rest.max(1.0)))
        } else {
            None
        };
        Drawn {
            cursors,
            view: view.map(|(view, _)| view),
        }
    }

    /// Pans the view so that `to` is in the middle, from where it looks now (`from`). The answer
    /// is where to put it at once, with animations off.
    pub fn glide_view(
        &mut self,
        from: ViewCenter,
        to: ViewCenter,
        scene: Scene,
    ) -> Option<ViewCenter> {
        if !scene.animate {
            self.view = None;
            return Some(to);
        }
        let from = ViewCenter {
            at: self
                .view
                .as_ref()
                .map_or(from.at, |view| view.center.at(scene.now).0),
            zoom: from.zoom,
        };
        if from != to {
            self.view = Some(ViewGlide {
                center: Glide {
                    from: from.at,
                    to: to.at,
                    start: scene.now,
                    duration: FOLLOW_GLIDE_MS,
                    steady: false,
                },
                from_zoom: from.zoom,
                to_zoom: to.zoom,
            });
            // A float tick in the background must not delay the view's first frame.
            self.wake = Some(Wake::Frame);
        }
        None
    }

    /// Stops a moving view where it is, as when following ends.
    pub fn stop_view(&mut self) {
        self.view = None;
    }
}
