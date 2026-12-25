//! Glides and the resting float of a pointer (`presence/motion.ts`, `presence/idle.ts`).

use std::f64::consts::PI;

use crate::Point;

/// How long a pointer takes to glide to where its agent last moved it.
pub const CURSOR_GLIDE_MS: f64 = 180.0;
/// Updates closer together than this are one stream: the pointer moves at an even pace over each
/// gap instead of settling and starting again.
pub const CURSOR_STREAM_GAP_MS: f64 = 400.0;
/// The shortest step of a streamed glide, so updates that bunch up still read as motion.
const MIN_STREAM_STEP_MS: f64 = 60.0;
/// How long the view takes to pan to where the followed agent went.
pub const FOLLOW_GLIDE_MS: f64 = 260.0;

/// How long a pointer stays still before its label shows the agent is working.
pub const CURSOR_IDLE_MS: f64 = 1200.0;
/// One slow loop of the float, which keeps a working agent's pointer from looking frozen.
pub const CURSOR_FLOAT_PERIOD_MS: f64 = 2400.0;
/// How long the float takes to grow from rest, so it never starts with a jump.
pub const CURSOR_FLOAT_RAMP_MS: f64 = 300.0;
/// How long the float takes to settle when the agent moves again.
pub const CURSOR_FLOAT_STOP_MS: f64 = 250.0;
/// How long each of the label's climbing dots shows.
pub const CURSOR_STATUS_STEP_MS: f64 = 400.0;
/// A frame near 30 a second, enough for a slow drift.
pub const CURSOR_FLOAT_FRAME_MS: f64 = 33.0;
/// The float's reach in screen pixels.
const FLOAT_X: f64 = 1.0;
const FLOAT_Y: f64 = 2.0;

/// A move from one point to another that started at `start` and lasts `duration` ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    pub from: Point,
    pub to: Point,
    pub start: f64,
    pub duration: f64,
    /// Moves at an even pace, for a pointer that keeps receiving updates; otherwise it eases out.
    pub steady: bool,
}

/// Fast start, gentle stop.
pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Glide {
    /// How far along its time the glide is: 1 or more once it has arrived.
    pub fn progress(&self, now: f64) -> f64 {
        if self.duration > 0.0 {
            (now - self.start) / self.duration
        } else {
            1.0
        }
    }

    /// Where the glide is at `now`, and whether it has arrived.
    pub fn at(&self, now: f64) -> (Point, bool) {
        let t = self.progress(now);
        let k = if self.steady {
            t.clamp(0.0, 1.0)
        } else {
            ease_out_cubic(t)
        };
        let point = Point {
            x: self.from.x + (self.to.x - self.from.x) * k,
            y: self.from.y + (self.to.y - self.from.y) * k,
        };
        (point, t >= 1.0)
    }

    /// A glide to `to` that starts wherever the previous one is now. Without a previous glide the
    /// point appears at `to`; an update within [`CURSOR_STREAM_GAP_MS`] of the last glides
    /// steadily for as long as that gap.
    pub fn retarget(previous: Option<Glide>, to: Point, now: f64, duration: f64) -> Glide {
        let Some(previous) = previous else {
            return Glide {
                from: to,
                to,
                start: now,
                duration: 0.0,
                steady: false,
            };
        };
        if previous.to == to {
            return previous;
        }
        let (from, _) = previous.at(now);
        let gap = now - previous.start;
        let streamed = gap < CURSOR_STREAM_GAP_MS;
        Glide {
            from,
            to,
            start: now,
            duration: if streamed {
                gap.max(MIN_STREAM_STEP_MS)
            } else {
                duration
            },
            steady: streamed,
        }
    }
}

/// Where the float is `phase` ms into its loop, in screen pixels.
pub fn cursor_float(phase: f64) -> Point {
    let t = phase.max(0.0);
    let ramp = (t / CURSOR_FLOAT_RAMP_MS).min(1.0);
    let angle = (t / CURSOR_FLOAT_PERIOD_MS) * 2.0 * PI;
    Point {
        x: angle.sin() * FLOAT_X * ramp,
        y: angle.cos() * FLOAT_Y * ramp,
    }
}

/// The climbing dots after an activity word: one, two, three, then again from one.
pub fn cursor_dots(idle_for: f64, animate: bool) -> &'static str {
    if !animate {
        return "…";
    }
    match (idle_for.max(0.0) / CURSOR_STATUS_STEP_MS).floor() % 3.0 {
        step if step < 1.0 => ".",
        step if step < 2.0 => "..",
        _ => "...",
    }
}
