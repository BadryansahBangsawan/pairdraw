//! Text as shapes: the glyph outlines a `.fig` saves with each text become the layer's geometry,
//! so the picture needs no font and shows what the file's own app drew.

use scene_graph::types::{
    DerivedTextGlyph, Field, Fill, GeometryPath, NodeType, SceneNode, WindingRule,
};

/// The saved glyphs of a text.
pub fn saved_glyphs(node: &SceneNode) -> &[DerivedTextGlyph] {
    node.derived_text_glyphs
        .value()
        .and_then(|glyphs| glyphs.as_deref())
        .unwrap_or(&[])
}

/// The numbers after each command of a saved outline: close, move, line, quad, cubic.
fn coordinates(command: u8) -> Option<usize> {
    [0, 2, 2, 4, 6].get(usize::from(command)).copied()
}

/// Appends a glyph's outline, saved in ems with y up, in the layer's own pixels.
fn place(glyph: &DerivedTextGlyph, y: f64, out: &mut Vec<u8>) {
    let number = |field: &Field<f64>, fallback: f64| field.value().copied().unwrap_or(fallback);
    let (sin, cos) = (-number(&glyph.rotation, 0.0)).sin_cos();
    let (scale_x, scale_y) = (number(&glyph.scale_x, 1.0), number(&glyph.scale_y, 1.0));
    let blob = &glyph.commands_blob;
    // Saved outlines open with a close, which an SVG path must not.
    let (mut at, mut begun) = (0, false);
    while let Some(&command) = blob.get(at) {
        at += 1;
        let Some(count) = coordinates(command) else {
            return;
        };
        let Some(bytes) = blob.get(at..at + count * 4) else {
            return;
        };
        at += count * 4;
        if command == 0 && !begun {
            continue;
        }
        begun = command != 0;
        out.push(command);
        for pair in bytes.as_chunks::<8>().0 {
            let read = |b: &[u8]| f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            let (px, py) = (
                read(pair) * glyph.font_size,
                -read(&pair[4..]) * glyph.font_size,
            );
            let x = glyph.x + scale_x * (cos * px - sin * py);
            let y = y + scale_y * (sin * px + cos * py);
            out.extend_from_slice(&(x as f32).to_le_bytes());
            out.extend_from_slice(&(y as f32).to_le_bytes());
        }
    }
}

/// The fills the run of `character` gives it, when it has its own.
fn run_fills(node: &SceneNode, character: Option<f64>) -> Option<&Vec<Fill>> {
    let character = character?;
    node.style_runs
        .value()?
        .iter()
        .find(|run| character >= run.start && character < run.start + run.length)?
        .style
        .fills
        .value()
}

/// The text's saved glyphs as geometry, one path for each stretch of glyphs in the same paint.
pub fn geometry(node: &SceneNode) -> Vec<GeometryPath> {
    let glyphs = saved_glyphs(node);
    let rotated = glyphs
        .iter()
        .any(|g| g.rotation.value().is_some_and(|r| *r != 0.0));
    let mut paths: Vec<GeometryPath> = Vec::new();
    for glyph in glyphs {
        if stands_for_character(glyph) {
            continue;
        }
        // The renderer sets a straight baseline on a whole pixel (`snapDerivedGlyphBaseline`).
        let y = if rotated {
            glyph.y
        } else {
            (glyph.y + 0.5).floor()
        };
        let fills = run_fills(node, glyph.first_character.value().copied())
            .or_else(|| node.fills.value())
            .cloned()
            .unwrap_or_default();
        let same = paths
            .last()
            .is_some_and(|p| p.fills.value() == Some(&fills));
        if !same {
            paths.push(GeometryPath {
                commands_blob: Vec::new(),
                fill_style_id: Field::Absent,
                fills: Field::Value(fills),
                winding_rule: WindingRule::Nonzero,
            });
        }
        if let Some(path) = paths.last_mut() {
            place(glyph, y, &mut path.commands_blob);
        }
    }
    // One paint: the layer's own fills draw it, all of them.
    if let [only] = &mut paths[..]
        && only.fills.value() == node.fills.value()
    {
        only.fills = Field::Absent;
    }
    paths.retain(|p| !p.commands_blob.is_empty());
    paths
}

/// Whether a glyph has no outline and names its character instead, as an emoji does.
fn stands_for_character(glyph: &DerivedTextGlyph) -> bool {
    glyph
        .emoji_code_points
        .value()
        .is_some_and(|points| !points.is_empty())
}

/// The characters only the system's own fonts can draw, each with its place and size.
pub fn borrowed_characters(node: &SceneNode) -> Vec<(String, f64, f64, f64)> {
    let named = saved_glyphs(node)
        .iter()
        .filter(|glyph| stands_for_character(glyph));
    named
        .filter_map(|glyph| {
            let points = glyph.emoji_code_points.value()?;
            let text: String = points
                .iter()
                .filter_map(|p| char::from_u32(*p as u32))
                .collect();
            Some((text, glyph.x, glyph.y, glyph.font_size))
        })
        .collect()
}

/// `node`, a text, as the shape that draws the same picture. `None` when it holds no glyphs.
pub fn as_shape(node: &SceneNode) -> Option<SceneNode> {
    if node.type_.value() != Some(&NodeType::Text) || saved_glyphs(node).is_empty() {
        return None;
    }
    let mut shape = node.clone();
    shape.type_ = Field::Value(NodeType::Vector);
    shape.fill_geometry = Field::Value(geometry(node));
    shape.vector_network = Field::Absent;
    Some(shape)
}

/// The shapes that draw a text's shape, from the back. An SVG stroke lies half over its fill, so one
/// that belongs outside the letters is drawn twice as wide behind them. None for no outlines.
pub fn layered(shape: SceneNode) -> Vec<SceneNode> {
    if shape.fill_geometry.value().is_none_or(Vec::is_empty) {
        return Vec::new();
    }
    let strokes = shape.strokes.value().map_or(&[][..], Vec::as_slice);
    let (outside, over): (Vec<_>, Vec<_>) = strokes
        .iter()
        .cloned()
        .partition(|stroke| stroke.align.as_str() == "OUTSIDE");
    if !outside.iter().any(|stroke| stroke.visible) {
        return vec![shape];
    }
    let mut behind = shape.clone();
    behind.strokes = Field::Value(
        outside
            .into_iter()
            .map(|mut s| {
                s.weight *= 2.0;
                s
            })
            .collect(),
    );
    let mut front = shape;
    front.strokes = Field::Value(over);
    vec![behind, front]
}
