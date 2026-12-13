//! `packages/scene-graph/src/shape-with-text/geometry.ts`.

use ferrigura_jsmath::node;
use scene_graph::scene::polygon::OutlineCommand;
use scene_graph::types::ShapeWithTextType;

pub struct ShapeWithTextGeometry {
    pub outline: Vec<OutlineCommand>,
    pub details: Vec<OutlineCommand>,
}

const KAPPA: f64 = 0.5522847498;

fn m(x: f64, y: f64) -> OutlineCommand {
    OutlineCommand::M(x, y)
}

fn l(x: f64, y: f64) -> OutlineCommand {
    OutlineCommand::L(x, y)
}

fn c(x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) -> OutlineCommand {
    OutlineCommand::C([x1, y1, x2, y2, x, y])
}

fn polygon(points: &[(f64, f64)]) -> Vec<OutlineCommand> {
    let mut cmds: Vec<OutlineCommand> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| if i == 0 { m(x, y) } else { l(x, y) })
        .collect();
    cmds.push(OutlineCommand::Z);
    cmds
}

fn line(from: (f64, f64), to: (f64, f64)) -> Vec<OutlineCommand> {
    vec![m(from.0, from.1), l(to.0, to.1)]
}

fn ellipse(x: f64, y: f64, w: f64, h: f64) -> Vec<OutlineCommand> {
    let rx = w / 2.0;
    let ry = h / 2.0;
    let cx = x + rx;
    let cy = y + ry;
    let kx = rx * KAPPA;
    let ky = ry * KAPPA;
    vec![
        m(cx, y),
        c(cx + kx, y, x + w, cy - ky, x + w, cy),
        c(x + w, cy + ky, cx + kx, y + h, cx, y + h),
        c(cx - kx, y + h, x, cy + ky, x, cy),
        c(x, cy - ky, cx - kx, y, cx, y),
        OutlineCommand::Z,
    ]
}

fn rounded_rect(w: f64, h: f64, radius: f64) -> Vec<OutlineCommand> {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * (1.0 - KAPPA);
    vec![
        m(r, 0.0),
        l(w - r, 0.0),
        c(w - k, 0.0, w, k, w, r),
        l(w, h - r),
        c(w, h - k, w - k, h, w - r, h),
        l(r, h),
        c(k, h, 0.0, h - k, 0.0, h - r),
        l(0.0, r),
        c(0.0, k, k, 0.0, r, 0.0),
        OutlineCommand::Z,
    ]
}

fn document_page(x: f64, y: f64, w: f64, h: f64) -> Vec<OutlineCommand> {
    let wave = h * 0.1;
    let base = y + h - wave;
    vec![
        m(x, y),
        l(x + w, y),
        l(x + w, base),
        c(
            x + w * 0.8,
            base - wave * 1.2,
            x + w * 0.7,
            base - wave * 1.2,
            x + w * 0.5,
            base,
        ),
        c(x + w * 0.3, base + wave, x + w * 0.2, base + wave, x, base),
        OutlineCommand::Z,
    ]
}

fn star(w: f64, h: f64) -> Vec<(f64, f64)> {
    (0..10)
        .map(|i| {
            let angle = -std::f64::consts::FRAC_PI_2 + (i as f64 * std::f64::consts::PI) / 5.0;
            let radius = if i % 2 == 0 { 1.0 } else { 0.382 };
            (
                w / 2.0 + (node::cos(angle) * radius * w) / 2.0,
                h / 2.0 + (node::sin(angle) * radius * h) / 2.0 + h * 0.05,
            )
        })
        .collect()
}

fn on_ellipse(w: f64, h: f64, angle: f64) -> (f64, f64) {
    (
        w / 2.0 + (node::cos(angle) * w) / 2.0,
        h / 2.0 + (node::sin(angle) * h) / 2.0,
    )
}

fn box_with_lines(w: f64, h: f64, details: Vec<OutlineCommand>) -> ShapeWithTextGeometry {
    ShapeWithTextGeometry {
        outline: polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]),
        details,
    }
}

fn speech_bubble(w: f64, h: f64) -> Vec<OutlineCommand> {
    let body = h * 0.8;
    let bx = rounded_rect(w, body, w.min(body) * 0.2);
    let mut out = bx[..5].to_vec();
    out.push(l(w * 0.38, body));
    out.push(l(w * 0.18, h));
    out.push(l(w * 0.22, body));
    out.extend_from_slice(&bx[5..]);
    out
}

fn plain(outline: Vec<OutlineCommand>) -> ShapeWithTextGeometry {
    ShapeWithTextGeometry {
        outline,
        details: Vec::new(),
    }
}

fn parallelogram_slant(w: f64, h: f64) -> f64 {
    (h * 0.43).min(w * 0.45)
}

fn database_cap(w: f64, h: f64) -> f64 {
    24.0_f64.min(h * 0.25).min(w * 0.25)
}

fn build(kind: ShapeWithTextType, w: f64, h: f64, min: f64) -> ShapeWithTextGeometry {
    match kind {
        ShapeWithTextType::Square => plain(polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])),
        ShapeWithTextType::Ellipse => plain(ellipse(0.0, 0.0, w, h)),
        ShapeWithTextType::Diamond => plain(polygon(&[
            (w / 2.0, 0.0),
            (w, h / 2.0),
            (w / 2.0, h),
            (0.0, h / 2.0),
        ])),
        ShapeWithTextType::TriangleUp => plain(polygon(&[(w / 2.0, 0.0), (w, h), (0.0, h)])),
        ShapeWithTextType::TriangleDown => plain(polygon(&[(0.0, 0.0), (w, 0.0), (w / 2.0, h)])),
        ShapeWithTextType::RoundedRectangle => plain(rounded_rect(w, h, min * 0.4)),
        ShapeWithTextType::ParallelogramRight => {
            let s = parallelogram_slant(w, h);
            plain(polygon(&[(s, 0.0), (w, 0.0), (w - s, h), (0.0, h)]))
        }
        ShapeWithTextType::ParallelogramLeft => {
            let s = parallelogram_slant(w, h);
            plain(polygon(&[(0.0, 0.0), (w - s, 0.0), (w, h), (s, h)]))
        }
        ShapeWithTextType::EngDatabase => {
            let ry = database_cap(w, h);
            let kx = (w / 2.0) * KAPPA;
            let ky = ry * KAPPA;
            ShapeWithTextGeometry {
                outline: vec![
                    m(0.0, ry),
                    c(0.0, ry - ky, w / 2.0 - kx, 0.0, w / 2.0, 0.0),
                    c(w / 2.0 + kx, 0.0, w, ry - ky, w, ry),
                    l(w, h - ry),
                    c(w, h - ry + ky, w / 2.0 + kx, h, w / 2.0, h),
                    c(w / 2.0 - kx, h, 0.0, h - ry + ky, 0.0, h - ry),
                    OutlineCommand::Z,
                ],
                details: vec![
                    m(0.0, ry),
                    c(0.0, ry + ky, w / 2.0 - kx, ry * 2.0, w / 2.0, ry * 2.0),
                    c(w / 2.0 + kx, ry * 2.0, w, ry + ky, w, ry),
                ],
            }
        }
        ShapeWithTextType::EngQueue => {
            let rx = (w * 0.15).min(h * 0.25);
            let kx = rx * KAPPA;
            let ky = (h / 2.0) * KAPPA;
            ShapeWithTextGeometry {
                outline: vec![
                    m(rx, 0.0),
                    l(w - rx, 0.0),
                    c(w - rx + kx, 0.0, w, h / 2.0 - ky, w, h / 2.0),
                    c(w, h / 2.0 + ky, w - rx + kx, h, w - rx, h),
                    l(rx, h),
                    c(rx - kx, h, 0.0, h / 2.0 + ky, 0.0, h / 2.0),
                    c(0.0, h / 2.0 - ky, rx - kx, 0.0, rx, 0.0),
                    OutlineCommand::Z,
                ],
                details: vec![
                    m(w - rx, 0.0),
                    c(
                        w - rx - kx,
                        0.0,
                        w - rx * 2.0,
                        h / 2.0 - ky,
                        w - rx * 2.0,
                        h / 2.0,
                    ),
                    c(w - rx * 2.0, h / 2.0 + ky, w - rx - kx, h, w - rx, h),
                ],
            }
        }
        ShapeWithTextType::EngFile => {
            let f = min * 0.25;
            let mut details = line((w - f, 0.0), (w - f, f));
            details.push(l(w, f));
            ShapeWithTextGeometry {
                outline: polygon(&[(0.0, 0.0), (w - f, 0.0), (w, f), (w, h), (0.0, h)]),
                details,
            }
        }
        ShapeWithTextType::EngFolder => {
            let tab = (h * 0.18).min(w * 0.2);
            plain(polygon(&[
                (0.0, 0.0),
                (w * 0.4, 0.0),
                (w * 0.4 + tab, tab),
                (w, tab),
                (w, h),
                (0.0, h),
            ]))
        }
        ShapeWithTextType::Trapezoid => {
            let s = (w * 0.2).min(h);
            plain(polygon(&[(s, 0.0), (w - s, 0.0), (w, h), (0.0, h)]))
        }
        ShapeWithTextType::PredefinedProcess => {
            let e = (w * 0.1).min(h * 0.5);
            let mut details = line((e, 0.0), (e, h));
            details.extend(line((w - e, 0.0), (w - e, h)));
            box_with_lines(w, h, details)
        }
        ShapeWithTextType::Shield => plain(vec![
            m(0.0, 0.0),
            l(w, 0.0),
            l(w, h * 0.45),
            c(w, h * 0.75, w * 0.75, h * 0.9, w / 2.0, h),
            c(w * 0.25, h * 0.9, 0.0, h * 0.75, 0.0, h * 0.45),
            OutlineCommand::Z,
        ]),
        ShapeWithTextType::DocumentSingle => plain(document_page(0.0, 0.0, w, h)),
        ShapeWithTextType::DocumentMultiple => {
            let o = min * 0.06;
            let mut details = line((o, o * 2.0), (o, o));
            details.push(l(w - o, o));
            details.push(l(w - o, h - o * 2.0));
            details.extend(line((o * 2.0, o), (o * 2.0, 0.0)));
            details.push(l(w, 0.0));
            details.push(l(w, h - o * 3.0));
            ShapeWithTextGeometry {
                outline: document_page(0.0, o * 2.0, w - o * 2.0, h - o * 2.0),
                details,
            }
        }
        ShapeWithTextType::ManualInput => {
            plain(polygon(&[(0.0, h * 0.25), (w, 0.0), (w, h), (0.0, h)]))
        }
        ShapeWithTextType::Hexagon => {
            let s = (w * 0.25).min(h * 0.5);
            plain(polygon(&[
                (s, 0.0),
                (w - s, 0.0),
                (w, h / 2.0),
                (w - s, h),
                (s, h),
                (0.0, h / 2.0),
            ]))
        }
        ShapeWithTextType::Chevron => {
            let p = (w * 0.25).min(h * 0.5);
            plain(polygon(&[
                (0.0, 0.0),
                (w - p, 0.0),
                (w, h / 2.0),
                (w - p, h),
                (0.0, h),
                (p, h / 2.0),
            ]))
        }
        ShapeWithTextType::Pentagon => plain(polygon(&[
            (w / 2.0, 0.0),
            (w, h * 0.38),
            (w * 0.81, h),
            (w * 0.19, h),
            (0.0, h * 0.38),
        ])),
        ShapeWithTextType::Octagon => {
            let k = min * 0.29;
            plain(polygon(&[
                (k, 0.0),
                (w - k, 0.0),
                (w, k),
                (w, h - k),
                (w - k, h),
                (k, h),
                (0.0, h - k),
                (0.0, k),
            ]))
        }
        ShapeWithTextType::Star => plain(polygon(&star(w, h))),
        ShapeWithTextType::Plus => {
            let a = w / 3.0;
            let b = h / 3.0;
            plain(polygon(&[
                (a, 0.0),
                (a * 2.0, 0.0),
                (a * 2.0, b),
                (w, b),
                (w, b * 2.0),
                (a * 2.0, b * 2.0),
                (a * 2.0, h),
                (a, h),
                (a, b * 2.0),
                (0.0, b * 2.0),
                (0.0, b),
                (a, b),
            ]))
        }
        ShapeWithTextType::ArrowRight => {
            let head = (w * 0.4).min(h * 0.5);
            plain(polygon(&[
                (0.0, h * 0.25),
                (w - head, h * 0.25),
                (w - head, 0.0),
                (w, h / 2.0),
                (w - head, h),
                (w - head, h * 0.75),
                (0.0, h * 0.75),
            ]))
        }
        ShapeWithTextType::ArrowLeft => {
            let head = (w * 0.4).min(h * 0.5);
            plain(polygon(&[
                (w, h * 0.25),
                (head, h * 0.25),
                (head, 0.0),
                (0.0, h / 2.0),
                (head, h),
                (head, h * 0.75),
                (w, h * 0.75),
            ]))
        }
        ShapeWithTextType::SummingJunction => {
            let q = std::f64::consts::FRAC_PI_4;
            let mut details = line(
                on_ellipse(w, h, -q),
                on_ellipse(w, h, std::f64::consts::PI - q),
            );
            details.extend(line(
                on_ellipse(w, h, q),
                on_ellipse(w, h, std::f64::consts::PI + q),
            ));
            ShapeWithTextGeometry {
                outline: ellipse(0.0, 0.0, w, h),
                details,
            }
        }
        ShapeWithTextType::Or => {
            let mut details = line((w / 2.0, 0.0), (w / 2.0, h));
            details.extend(line((0.0, h / 2.0), (w, h / 2.0)));
            ShapeWithTextGeometry {
                outline: ellipse(0.0, 0.0, w, h),
                details,
            }
        }
        ShapeWithTextType::SpeechBubble => plain(speech_bubble(w, h)),
        ShapeWithTextType::InternalStorage => {
            let e = min * 0.15;
            let mut details = line((e, 0.0), (e, h));
            details.extend(line((0.0, e), (w, e)));
            box_with_lines(w, h, details)
        }
    }
}

fn round_corners(commands: Vec<OutlineCommand>, radius: f64) -> Vec<OutlineCommand> {
    if radius <= 0.0
        || commands
            .iter()
            .any(|cmd| matches!(cmd, OutlineCommand::C(..)))
    {
        return commands;
    }
    let mut points = Vec::new();
    for cmd in &commands {
        match *cmd {
            OutlineCommand::M(x, y) | OutlineCommand::L(x, y) => points.push((x, y)),
            OutlineCommand::C(..) | OutlineCommand::Z => {}
        }
    }
    if points.len() < 3 {
        return commands;
    }
    let mut rounded = Vec::with_capacity(points.len() * 2 + 1);
    for (index, &vertex) in points.iter().enumerate() {
        let before = points[(index + points.len() - 1) % points.len()];
        let after = points[(index + 1) % points.len()];
        let toward = |to: (f64, f64)| -> (f64, f64) {
            let length = node::hypot(to.0 - vertex.0, to.1 - vertex.1);
            let t = if length > 0.0 {
                radius.min(length / 2.0) / length
            } else {
                0.0
            };
            (
                vertex.0 + (to.0 - vertex.0) * t,
                vertex.1 + (to.1 - vertex.1) * t,
            )
        };
        let (in_x, in_y) = toward(before);
        let (out_x, out_y) = toward(after);
        rounded.push(if index == 0 {
            m(in_x, in_y)
        } else {
            l(in_x, in_y)
        });
        rounded.push(c(
            in_x + (vertex.0 - in_x) * KAPPA,
            in_y + (vertex.1 - in_y) * KAPPA,
            out_x + (vertex.0 - out_x) * KAPPA,
            out_y + (vertex.1 - out_y) * KAPPA,
            out_x,
            out_y,
        ));
    }
    rounded.push(OutlineCommand::Z);
    rounded
}

pub fn shape_with_text_geometry(
    kind: ShapeWithTextType,
    width: f64,
    height: f64,
    corner_radius: f64,
) -> ShapeWithTextGeometry {
    let w = width.max(0.0);
    let h = height.max(0.0);
    let geom = build(kind, w, h, w.min(h));
    ShapeWithTextGeometry {
        outline: round_corners(geom.outline, corner_radius),
        details: geom.details,
    }
}
