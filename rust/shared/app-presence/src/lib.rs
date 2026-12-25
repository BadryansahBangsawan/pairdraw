//! Agents on the canvas (milestone R3): who works where, how their pointers move, following one,
//! and the questions they ask the person.
//!
//! Plain library crate (ADR-026): no Slint, no Skia, no runtime. The pointers' motion is the port
//! of `src/app/presence` (ADR-002 keeps it); every clock is a `now` in milliseconds the caller
//! passes in, so the crate holds no timer: it says when it wants to be called again.

pub mod agents;
pub mod brand;
pub mod follow;
pub mod motion;
pub mod picture;
pub mod questions;
pub mod stage;
pub mod tools;

/// A point; on the canvas (world) or on the screen, as the function says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A rectangle, with the same rule as [`Point`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn center(&self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }

    /// Whether the point is inside or on the edge.
    pub fn holds(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.x + self.width
            && point.y >= self.y
            && point.y <= self.y + self.height
    }
}
