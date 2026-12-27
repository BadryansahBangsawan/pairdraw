//! The paint edits of the pickers as plain functions over a `Fill`: the kind changes of
//! `useFill.ts`, the stops of `useGradientStops.ts` and the points of `MeshEditor.vue`. A stroke's
//! paint is read as a fill and put back over the stroke's own geometry (`applyStrokePaint`).

use crate::shell::language::{native, tr};
use scene_graph::types::{
    Color, Field, Fill, FillType, GradientStop, KeyOrder, Matrix, MeshGradientPoint, Stroke, Vector,
};

use super::color::clamp_unit;

/// `MAX_MESH_CELLS` (`MeshEditor.vue`).
const MAX_MESH_CELLS: f64 = 4.0;
const DEFAULT_GRADIENT_SHADE: f64 = 0.6;
const DEFAULT_GRADIENT_TRANSFORM: Matrix = Matrix {
    m00: 0.0,
    m01: 1.0,
    m02: 0.0,
    m10: -1.0,
    m11: 0.0,
    m12: 1.0,
};
/// The gradient kinds the picker offers, with their names.
pub(super) fn gradients() -> [(FillType, &'static str); 4] {
    [
        (
            FillType::GradientLinear,
            tr("panels", "linearGradient", "Linear"),
        ),
        (
            FillType::GradientRadial,
            tr("panels", "radialGradient", "Radial"),
        ),
        (FillType::GradientAngular, native("angular")),
        (
            FillType::GradientDiamond,
            tr("shapes", "diamond", "Diamond"),
        ),
    ]
}

/// `FillCategory`: which tab of the picker a paint shows under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::shell) enum Category {
    #[default]
    Solid,
    Gradient,
    Mesh,
    Image,
}

impl Category {
    pub(in crate::shell) fn of(kind: FillType) -> Self {
        match kind {
            FillType::GradientLinear
            | FillType::GradientRadial
            | FillType::GradientAngular
            | FillType::GradientDiamond => Category::Gradient,
            FillType::Mesh => Category::Mesh,
            FillType::Image => Category::Image,
            _ => Category::Solid,
        }
    }

    pub(super) fn from_tab(tab: i32) -> Option<Self> {
        Some(match tab {
            0 => Category::Solid,
            1 => Category::Gradient,
            2 => Category::Mesh,
            3 => Category::Image,
            _ => return None,
        })
    }

    pub(in crate::shell) fn tab(self) -> i32 {
        match self {
            Category::Solid => 0,
            Category::Gradient => 1,
            Category::Mesh => 2,
            Category::Image => 3,
        }
    }

    /// The swatch's name (`${category.toLowerCase()} fill`).
    pub(in crate::shell) fn swatch_label(self) -> &'static str {
        match self {
            Category::Solid => native("solidFill"),
            Category::Gradient => native("gradientFill"),
            Category::Mesh => native("meshFill"),
            Category::Image => native("imageFill"),
        }
    }
}

/// A stroke's paint as the picker's fill, without the stroke's own geometry.
pub(in crate::shell) fn paint_of_stroke(stroke: &Stroke) -> Fill {
    let s = stroke.clone();
    let mut key_order = KeyOrder::default();
    key_order.saw("type");
    key_order.saw("color");
    Fill {
        blend_mode: s.blend_mode,
        color: s.color,
        custom_effect_id: s.custom_effect_id,
        density: s.density,
        filters: s.filters,
        gradient_stops: s.gradient_stops,
        gradient_transform: s.gradient_transform,
        horizontal_alignment: s.horizontal_alignment,
        image_hash: s.image_hash,
        image_rotation: s.image_rotation,
        image_scale_mode: s.image_scale_mode,
        image_transform: s.image_transform,
        mesh_columns: s.mesh_columns,
        mesh_points: s.mesh_points,
        mesh_rows: s.mesh_rows,
        noise_size: s.noise_size,
        noise_type: s.noise_type,
        opacity: s.opacity,
        pattern_spacing: s.pattern_spacing,
        pattern_tile_type: s.pattern_tile_type,
        scale: s.scale,
        source_node_id: s.source_node_id,
        spacing: s.spacing,
        type_: s.type_,
        vertical_alignment: s.vertical_alignment,
        visible: s.visible,
        key_order,
    }
}

/// `applyStrokePaint(stroke, paint)`: every paint field from `paint`, the geometry from `stroke`.
pub(super) fn stroke_with(stroke: &Stroke, paint: &Fill) -> Stroke {
    let p = paint.clone();
    Stroke {
        align: stroke.align,
        cap: stroke.cap.clone(),
        join: stroke.join.clone(),
        dash_pattern: stroke.dash_pattern.clone(),
        weight: stroke.weight,
        blend_mode: p.blend_mode,
        color: p.color,
        custom_effect_id: p.custom_effect_id,
        density: p.density,
        filters: p.filters,
        gradient_stops: p.gradient_stops,
        gradient_transform: p.gradient_transform,
        horizontal_alignment: p.horizontal_alignment,
        image_hash: p.image_hash,
        image_rotation: p.image_rotation,
        image_scale_mode: p.image_scale_mode,
        image_transform: p.image_transform,
        mesh_columns: p.mesh_columns,
        mesh_points: p.mesh_points,
        mesh_rows: p.mesh_rows,
        noise_size: p.noise_size,
        noise_type: p.noise_type,
        opacity: p.opacity,
        pattern_spacing: p.pattern_spacing,
        pattern_tile_type: p.pattern_tile_type,
        scale: p.scale,
        source_node_id: p.source_node_id,
        spacing: p.spacing,
        type_: p.type_,
        vertical_alignment: p.vertical_alignment,
        visible: p.visible,
        key_order: p.key_order,
    }
}

/// `applySolidFillColor(fill, color)`.
pub(super) fn set_solid(fill: &mut Fill, color: Color) {
    fill.opacity = color.a;
    fill.color = color;
    fill.key_order.saw("color");
    fill.key_order.saw("opacity");
}

pub(in crate::shell) fn stops(fill: &Fill) -> &[GradientStop] {
    fill.gradient_stops.value().map_or(&[], Vec::as_slice)
}

pub(in crate::shell) fn points(fill: &Fill) -> &[MeshGradientPoint] {
    fill.mesh_points.value().map_or(&[], Vec::as_slice)
}

fn stop(color: Color, position: f64) -> GradientStop {
    let mut key_order = KeyOrder::default();
    key_order.saw("color");
    key_order.saw("position");
    GradientStop {
        color,
        position,
        key_order,
    }
}

fn set_stops(fill: &mut Fill, stops: Vec<GradientStop>) {
    fill.gradient_stops = Field::Value(stops);
    fill.key_order.saw("gradientStops");
}

/// `toSolid`, `toGradient`, `toMesh` and `toImage`: whether the paint changed.
pub(super) fn convert(fill: &mut Fill, to: Category) -> bool {
    if Category::of(fill.type_) == to {
        return false;
    }
    fill.key_order.saw("type");
    match to {
        Category::Solid => {
            let color = stops(fill)
                .first()
                .map(|s| &s.color)
                .or_else(|| points(fill).first().map(|p| &p.color))
                .unwrap_or(&fill.color)
                .clone();
            fill.type_ = FillType::Solid;
            fill.color = color;
            fill.key_order.saw("color");
        }
        Category::Gradient => {
            if stops(fill).is_empty() {
                let color = fill.color.clone();
                let shade = Color {
                    r: color.r * DEFAULT_GRADIENT_SHADE,
                    g: color.g * DEFAULT_GRADIENT_SHADE,
                    b: color.b * DEFAULT_GRADIENT_SHADE,
                    a: color.a,
                };
                set_stops(fill, vec![stop(color, 0.0), stop(shade, 1.0)]);
            }
            fill.type_ = FillType::GradientLinear;
            keep_transform(fill);
        }
        Category::Mesh => {
            let color = points(fill)
                .first()
                .map_or_else(|| fill.color.clone(), |p| p.color.clone());
            fill.type_ = FillType::Mesh;
            set_mesh(fill, 1.0, 1.0, mesh_grid(&color));
        }
        Category::Image => fill.type_ = FillType::Image,
    }
    true
}

/// `gradientTransform: fill.gradientTransform ?? DEFAULT_GRADIENT_TRANSFORM`.
fn keep_transform(fill: &mut Fill) {
    if fill.gradient_transform.value().is_none() {
        fill.gradient_transform = Field::Value(DEFAULT_GRADIENT_TRANSFORM);
        fill.key_order.saw("gradientTransform");
    }
}

/// `setSubtype(type)`.
pub(super) fn set_subtype(fill: &mut Fill, kind: FillType) -> bool {
    if fill.type_ == kind {
        return false;
    }
    fill.type_ = kind;
    keep_transform(fill);
    true
}

/// `activeColor` of a gradient: the selected stop's, or the last one's past the end.
pub(super) fn stop_color(fill: &Fill, active: usize) -> Color {
    let stops = stops(fill);
    match stops.len() {
        0 => fill.color.clone(),
        n => stops[active.min(n - 1)].color.clone(),
    }
}

/// `addStop()`: halfway between the last two, in the selected stop's colour. The new stop.
pub(super) fn add_stop(fill: &mut Fill, active: usize) -> usize {
    let mut list = stops(fill).to_vec();
    let position = match list.as_slice() {
        [.., a, b] => (a.position + b.position) / 2.0,
        _ => 0.5,
    };
    list.push(stop(stop_color(fill, active), position));
    list.sort_by(|a, b| a.position.total_cmp(&b.position));
    let at = list.iter().position(|s| s.position == position);
    set_stops(fill, list);
    at.unwrap_or(0)
}

/// `removeStop(index)`: the stop selected after it, or `None` when two are left.
pub(super) fn remove_stop(fill: &mut Fill, index: usize, active: usize) -> Option<usize> {
    let mut list = stops(fill).to_vec();
    if list.len() <= 2 || index >= list.len() {
        return None;
    }
    let last = list.len() - 2;
    list.remove(index);
    set_stops(fill, list);
    Some(active.min(last))
}

/// Edits stop `index` of a gradient.
pub(super) fn edit_stop(fill: &mut Fill, index: usize, edit: impl FnOnce(&mut GradientStop)) {
    let mut list = stops(fill).to_vec();
    if let Some(stop) = list.get_mut(index) {
        edit(stop);
        set_stops(fill, list);
    }
}

/// `clampCells(value)` (`MeshEditor.vue`).
fn cells(value: f64) -> f64 {
    let whole = value.floor();
    if whole.is_nan() {
        1.0
    } else {
        whole.clamp(1.0, MAX_MESH_CELLS)
    }
}

/// The columns and rows a mesh editor shows: one each while the grid is not complete.
pub(super) fn mesh_size(fill: &Fill) -> (f64, f64) {
    match (fill.mesh_columns.value(), fill.mesh_rows.value()) {
        (Some(columns), Some(rows)) if is_mesh(fill) => (*columns, *rows),
        _ => (1.0, 1.0),
    }
}

/// The points a mesh editor shows: none while the grid is not complete.
pub(super) fn mesh_points(fill: &Fill) -> &[MeshGradientPoint] {
    if is_mesh(fill) { points(fill) } else { &[] }
}

/// `isMeshFill(fill)`: a complete grid of points.
fn is_mesh(fill: &Fill) -> bool {
    let whole = |field: &Field<f64>| {
        field
            .value()
            .copied()
            .filter(|n| *n != 0.0 && n.fract() == 0.0)
    };
    match (whole(&fill.mesh_columns), whole(&fill.mesh_rows)) {
        (Some(columns), Some(rows)) => {
            fill.type_ == FillType::Mesh
                && points(fill).len() as f64 == (columns + 1.0) * (rows + 1.0)
        }
        _ => false,
    }
}

fn set_mesh(fill: &mut Fill, columns: f64, rows: f64, points: Vec<MeshGradientPoint>) {
    fill.mesh_columns = Field::Value(columns);
    fill.mesh_rows = Field::Value(rows);
    fill.mesh_points = Field::Value(points);
    for key in ["meshColumns", "meshRows", "meshPoints"] {
        fill.key_order.saw(key);
    }
}

/// `defaultMeshPoints(color)`.
fn mesh_grid(color: &Color) -> Vec<MeshGradientPoint> {
    [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .map(|(x, y)| MeshGradientPoint {
            color: color.clone(),
            position: Vector { x, y },
        })
        .collect()
}

/// `resampleMeshPoints(...)` (`gradient.ts`).
fn resample(
    points: &[MeshGradientPoint],
    from: (f64, f64),
    to: (f64, f64),
) -> Vec<MeshGradientPoint> {
    let blend = |u: f64, v: f64, channel: fn(&Color) -> f64| {
        let (x, y) = (
            (u * from.0).clamp(0.0, from.0),
            (v * from.1).clamp(0.0, from.1),
        );
        let (x0, y0) = (x.floor().min(from.0 - 1.0), y.floor().min(from.1 - 1.0));
        let (fx, fy) = (x - x0, y - y0);
        let at = |column: f64, row: f64| {
            points
                .get((row * (from.0 + 1.0) + column) as usize)
                .map_or(0.0, |p| channel(&p.color))
        };
        at(x0, y0) * (1.0 - fx) * (1.0 - fy)
            + at(x0 + 1.0, y0) * fx * (1.0 - fy)
            + at(x0, y0 + 1.0) * (1.0 - fx) * fy
            + at(x0 + 1.0, y0 + 1.0) * fx * fy
    };
    let mut out = Vec::new();
    for row in 0..=to.1 as usize {
        for column in 0..=to.0 as usize {
            let (u, v) = (column as f64 / to.0, row as f64 / to.1);
            out.push(MeshGradientPoint {
                color: Color {
                    r: blend(u, v, |c| c.r),
                    g: blend(u, v, |c| c.g),
                    b: blend(u, v, |c| c.b),
                    a: blend(u, v, |c| c.a),
                },
                position: Vector { x: u, y: v },
            });
        }
    }
    out
}

/// `resize(columns, rows)`: a grid of the new size, its colours blended from the old one.
pub(super) fn resize_mesh(fill: &mut Fill, columns: f64, rows: f64) -> bool {
    let from = mesh_size(fill);
    let to = (cells(columns), cells(rows));
    if from == to {
        return false;
    }
    let next = resample(mesh_points(fill), from, to);
    set_mesh(fill, to.0, to.1, next);
    true
}

/// Recolours mesh point `index`.
pub(super) fn set_point(fill: &mut Fill, index: usize, color: Color) {
    let mut list = mesh_points(fill).to_vec();
    if let Some(point) = list.get_mut(index) {
        point.color = color;
        fill.mesh_points = Field::Value(list);
    }
}

/// `updateStopPosition(index, percent)`'s value.
pub(super) fn position_of(percent: f64) -> f64 {
    clamp_unit(percent / 100.0)
}

#[cfg(test)]
mod tests {
    use scene_graph::types::{NodeField, Slot};

    use super::*;

    fn stroke() -> Stroke {
        let patch = scene_graph::types::decode_node_patch(
            r#"{"strokes":[{"type":"SOLID","color":{"r":1,"g":0.5,"b":0.25,"a":1},"opacity":1,"visible":true,"weight":7,"align":"INSIDE","dashPattern":[4,2]}]}"#,
        )
        .expect("a stroke");
        match patch.0.into_iter().next() {
            Some(NodeField::Strokes(Slot::Value(mut list))) => list.remove(0),
            other => panic!("{other:?}"),
        }
    }

    fn solid() -> Fill {
        paint_of_stroke(&stroke())
    }

    #[test]
    fn a_gradient_starts_from_the_colour_and_its_shade() {
        let mut fill = solid();
        assert!(convert(&mut fill, Category::Gradient));
        assert_eq!(fill.type_, FillType::GradientLinear);
        let shown: Vec<(f64, f64)> = stops(&fill)
            .iter()
            .map(|s| (s.color.r, s.position))
            .collect();
        assert_eq!(shown, [(1.0, 0.0), (0.6, 1.0)]);
        assert!(!convert(&mut fill, Category::Gradient));
        // Radial keeps the line the linear one had.
        assert!(set_subtype(&mut fill, FillType::GradientRadial));
        assert_eq!(
            fill.gradient_transform.value(),
            Some(&DEFAULT_GRADIENT_TRANSFORM)
        );
        assert!(convert(&mut fill, Category::Solid));
        assert_eq!(fill.color.r, 1.0);
    }

    #[test]
    fn stops_are_added_halfway_and_two_always_stay() {
        let mut fill = solid();
        convert(&mut fill, Category::Gradient);
        assert_eq!(add_stop(&mut fill, 1), 1);
        assert_eq!(stops(&fill)[1].position, 0.5);
        assert_eq!(stops(&fill)[1].color.r, 0.6);
        assert_eq!(remove_stop(&mut fill, 1, 2), Some(1));
        assert_eq!(remove_stop(&mut fill, 0, 0), None);
        assert_eq!(stops(&fill).len(), 2);
    }

    #[test]
    fn a_mesh_resizes_by_blending() {
        let mut fill = solid();
        convert(&mut fill, Category::Mesh);
        assert!(is_mesh(&fill));
        set_point(
            &mut fill,
            1,
            Color {
                r: 0.0,
                g: 0.5,
                b: 0.25,
                a: 1.0,
            },
        );
        assert!(resize_mesh(&mut fill, 2.0, 9.0));
        assert_eq!(mesh_size(&fill), (2.0, 4.0));
        assert_eq!(points(&fill).len(), 15);
        assert_eq!(points(&fill)[1].color.r, 0.5);
        assert_eq!(points(&fill)[1].position, Vector { x: 0.5, y: 0.0 });
    }

    #[test]
    fn a_stroke_keeps_its_geometry_under_a_new_paint() {
        let stroke = stroke();
        let mut paint = paint_of_stroke(&stroke);
        convert(&mut paint, Category::Image);
        let next = stroke_with(&stroke, &paint);
        assert_eq!(next.type_, FillType::Image);
        assert_eq!(next.weight, 7.0);
        assert_eq!(next.dash_pattern, stroke.dash_pattern);
    }
}
