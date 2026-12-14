//! `canvas/text/ink.ts`: where a glyph's ink crosses a horizontal band.

use skia_safe::{Path, PathVerb};

use crate::text::hb::OutlineCommand;

/// Straight pieces a curve is followed in (`CURVE_STEPS`).
const CURVE_STEPS: usize = 24;

/// Where a glyph's ink crosses a horizontal band: its leftmost and rightmost x there.
pub type InkSpan = (f64, f64);

/// Collects the x where outline edges run through the band `[top, bottom]`.
struct BandInk {
    left: f64,
    right: f64,
    x: f64,
    y: f64,
    start_x: f64,
    start_y: f64,
    top: f64,
    bottom: f64,
}

impl BandInk {
    fn new(top: f64, bottom: f64) -> Self {
        BandInk {
            left: f64::INFINITY,
            right: f64::NEG_INFINITY,
            x: 0.0,
            y: 0.0,
            start_x: 0.0,
            start_y: 0.0,
            top,
            bottom,
        }
    }

    fn move_to(&mut self, x: f64, y: f64) {
        self.x = x;
        self.y = y;
        self.start_x = x;
        self.start_y = y;
    }

    /// `Z` draws the contour closed, as HarfBuzz's closing command does.
    fn close(&mut self) {
        let (x, y) = (self.start_x, self.start_y);
        self.line_to(x, y);
    }

    fn line_to(&mut self, x: f64, y: f64) {
        let (x0, y0, top, bottom) = (self.x, self.y, self.top, self.bottom);
        if y0 >= top && y0 <= bottom {
            self.include(x0);
        }
        if y >= top && y <= bottom {
            self.include(x);
        }
        for edge in [top, bottom] {
            if (y0 - edge) * (y - edge) < 0.0 {
                self.include(x0 + ((edge - y0) / (y - y0)) * (x - x0));
            }
        }
        self.x = x;
        self.y = y;
    }

    /// A quadratic is the cubic whose control points lie two thirds of the way to its own.
    fn quad_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        let (x0, y0) = (self.x, self.y);
        self.cubic_to(
            x0 + (2.0 / 3.0) * (x1 - x0),
            y0 + (2.0 / 3.0) * (y1 - y0),
            x + (2.0 / 3.0) * (x1 - x),
            y + (2.0 / 3.0) * (y1 - y),
            x,
            y,
        );
    }

    fn cubic_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        let (x0, y0) = (self.x, self.y);
        for step in 1..=CURVE_STEPS {
            let t = step as f64 / CURVE_STEPS as f64;
            let u = 1.0 - t;
            let a = u * u * u;
            let b = 3.0 * u * u * t;
            let c = 3.0 * u * t * t;
            let d = t * t * t;
            self.line_to(
                a * x0 + b * x1 + c * x2 + d * x,
                a * y0 + b * y1 + c * y2 + d * y,
            );
        }
    }

    fn span(&self) -> Option<InkSpan> {
        if self.left <= self.right {
            Some((self.left, self.right))
        } else {
            None
        }
    }

    fn include(&mut self, x: f64) {
        self.left = self.left.min(x);
        self.right = self.right.max(x);
    }
}

/// `outlineInk(commands, x, y, top, bottom)`: the ink of an outline in the band, the commands in
/// font units scaled to `font_size` at `(x, y)` below the baseline.
pub fn outline_ink(
    commands: &[OutlineCommand],
    scale: f64,
    x: f64,
    y: f64,
    top: f64,
    bottom: f64,
) -> Option<InkSpan> {
    let mut ink = BandInk::new(top, bottom);
    let mut start = (0.0_f64, 0.0_f64);
    let px = |value: f64| x + value * scale;
    let py = |value: f64| y - value * scale;
    for command in commands {
        let [x1, y1, x2, y2, x3, y3] = command.coords;
        match command.kind {
            0 => ink.line_to(start.0, start.1),
            1 => {
                start = (px(x1), py(y1));
                ink.move_to(start.0, start.1);
            }
            2 => ink.line_to(px(x1), py(y1)),
            3 => ink.quad_to(px(x1), py(y1), px(x2), py(y2)),
            4 => ink.cubic_to(px(x1), py(y1), px(x2), py(y2), px(x3), py(y3)),
            _ => {}
        }
    }
    ink.span()
}

/// `outlineInk` over a path already in pixels: its bands, as the shared straight-piece follow
/// takes them.
pub fn path_ink(path: &Path, top: f64, bottom: f64) -> Option<InkSpan> {
    let mut ink = BandInk::new(top, bottom);
    for record in path.iter() {
        let points = record.points();
        match record.verb() {
            PathVerb::Move => {
                if let Some(point) = points.first() {
                    ink.move_to(f64::from(point.x), f64::from(point.y));
                }
            }
            PathVerb::Line => {
                if let Some(point) = points.last() {
                    ink.line_to(f64::from(point.x), f64::from(point.y));
                }
            }
            PathVerb::Quad | PathVerb::Conic => {
                if let (Some(control), Some(point)) = (points.get(1), points.get(2)) {
                    ink.quad_to(
                        f64::from(control.x),
                        f64::from(control.y),
                        f64::from(point.x),
                        f64::from(point.y),
                    );
                }
            }
            PathVerb::Cubic => {
                if let (Some(c1), Some(c2), Some(point)) =
                    (points.get(1), points.get(2), points.get(3))
                {
                    ink.cubic_to(
                        f64::from(c1.x),
                        f64::from(c1.y),
                        f64::from(c2.x),
                        f64::from(c2.y),
                        f64::from(point.x),
                        f64::from(point.y),
                    );
                }
            }
            PathVerb::Close => ink.close(),
        }
    }
    ink.span()
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::PathBuilder;

    fn path(commands: &[(&str, &[(f32, f32)])]) -> Path {
        let mut builder = PathBuilder::new();
        for (verb, points) in commands {
            match *verb {
                "m" => {
                    builder.move_to(Point::new(points[0].0, points[0].1));
                }
                "l" => {
                    builder.line_to(Point::new(points[0].0, points[0].1));
                }
                "q" => {
                    builder.quad_to(
                        Point::new(points[0].0, points[0].1),
                        Point::new(points[1].0, points[1].1),
                    );
                }
                "z" => {
                    builder.close();
                }
                _ => {}
            }
        }
        builder.detach()
    }

    use skia_safe::Point;

    #[test]
    fn a_line_across_the_band_spans_where_it_crosses() {
        let line = path(&[("m", &[(0.0, 0.0)]), ("l", &[(10.0, 10.0)])]);
        assert_eq!(path_ink(&line, 4.0, 6.0), Some((4.0, 6.0)));
        assert_eq!(path_ink(&line, 20.0, 22.0), None);
    }

    #[test]
    fn a_closed_outline_draws_its_closing_edge() {
        // The edge back to the start (x = 0) crosses the band; without it the span shrinks.
        let triangle = path(&[
            ("m", &[(0.0, 0.0)]),
            ("l", &[(10.0, 0.0)]),
            ("l", &[(0.0, 10.0)]),
            ("z", &[]),
        ]);
        let span = path_ink(&triangle, 4.0, 6.0).expect("the outline crosses the band");
        assert!(span.0.abs() < 1e-4, "{span:?}");
        assert!((span.1 - 6.0).abs() < 1e-4, "{span:?}");
    }

    #[test]
    fn a_quadratic_crosses_where_index_arithmetic_puts_it() {
        let curve = path(&[("m", &[(0.0, 0.0)]), ("q", &[(5.0, 10.0), (10.0, 0.0)])]);
        // y = 20t(1 - t): y = 4 at t = 0.2764 and 0.7236, where x = 10t.
        let span = path_ink(&curve, 4.0, 6.0).expect("the curve crosses the band");
        assert!((span.0 - 2.764).abs() < 0.15, "{span:?}");
        assert!((span.1 - 7.236).abs() < 0.15, "{span:?}");
    }
}
