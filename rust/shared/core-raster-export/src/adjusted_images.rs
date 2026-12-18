//! `packages/core/src/io/formats/raster/adjusted-images.ts`: whether an image paint carries
//! adjustments a vector format must bake (`hasAdjustedImagePaints`), the bake key and the
//! paint-level pieces `bakeAdjustedImages` uses: the image-adjustment predicate, the rendered fill
//! a bake draws, the hash and decoded size of an encoded image, and the replaced paint
//! (`withBakedImage`). The bake's render and graph copy live in
//! `pairdraw_renderer::adjusted_images`.

use std::collections::{HashMap, HashSet};

use scene_graph::scene::Graph;
use scene_graph::types::{
    Field, Fill, FillType, ImageFilters, ImageScaleMode, JsString, SceneNode, Stroke,
};

/// `hasImageAdjustments`: a filter set with any value set away from zero.
pub fn has_image_adjustments(filters: &ImageFilters) -> bool {
    [
        &filters.contrast,
        &filters.exposure,
        &filters.highlights,
        &filters.saturation,
        &filters.shadows,
        &filters.temperature,
        &filters.tint,
    ]
    .into_iter()
    .filter_map(Field::value)
    .any(|value| *value != 0.0)
}

/// `JSON.stringify(paint.filters)`, for the bake key: the members the object holds, in the
/// schema's order.
fn filters_json(filters: &ImageFilters) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (name, field) in [
        ("contrast", &filters.contrast),
        ("exposure", &filters.exposure),
        ("highlights", &filters.highlights),
        ("saturation", &filters.saturation),
        ("shadows", &filters.shadows),
        ("temperature", &filters.temperature),
        ("tint", &filters.tint),
    ] {
        if let Some(value) = field.value() {
            parts.push(format!("\"{name}\":{value}"));
        }
    }
    format!("{{{}}}", parts.join(","))
}

/// `` `${paint.imageHash}:${JSON.stringify(paint.filters)}` ``: the key the bake stores under.
pub fn image_paint_key(image_hash: &JsString, filters: &ImageFilters) -> String {
    format!(
        "{}:{}",
        String::from_utf16_lossy(&image_hash.0),
        filters_json(filters)
    )
}

/// `computeImageHash(data)`: the hex SHA-1 of the bytes, which names images.
pub fn compute_image_hash(data: &[u8]) -> String {
    sg_images::compute_image_hash(data)
}

/// `ck.MakeImageFromEncoded(source)`'s width and height, or `None` when Skia cannot decode it.
pub fn decoded_image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
    Some((
        u32::try_from(image.width()).ok()?,
        u32::try_from(image.height()).ok()?,
    ))
}

/// A truthy string `imageHash`: a present, non-empty string.
fn truthy_hash(image_hash: &Field<JsString>) -> Option<&JsString> {
    match image_hash {
        Field::Value(hash) if !hash.0.is_empty() => Some(hash),
        _ => None,
    }
}

/// `paint.type === 'IMAGE' && !!paint.imageHash && hasImageAdjustments(paint.filters)`.
fn adjusted_paint_fields(
    kind: &FillType,
    image_hash: &Field<JsString>,
    filters: &Field<ImageFilters>,
) -> bool {
    *kind == FillType::Image
        && truthy_hash(image_hash).is_some()
        && filters.value().is_some_and(has_image_adjustments)
}

/// One adjusted image paint of a node (`adjustedPaints(node)`): the paint's image hash, its
/// filters, and the fill the bake's temporary rectangle draws (`{ ...paint, imageScaleMode:
/// 'FILL', opacity: 1, visible: true }`).
pub struct AdjustedPaint<'a> {
    pub image_hash: &'a JsString,
    pub filters: &'a ImageFilters,
    pub render_fill: Fill,
}

fn fill_for_render(fill: &Fill) -> Fill {
    let mut copy = fill.clone();
    copy.image_scale_mode = Field::Value(ImageScaleMode::Fill);
    copy.opacity = 1.0;
    copy.visible = true;
    copy
}

fn fill_for_render_from_stroke(stroke: &Stroke) -> Fill {
    Fill {
        blend_mode: stroke.blend_mode.clone(),
        color: stroke.color.clone(),
        custom_effect_id: stroke.custom_effect_id.clone(),
        density: stroke.density.clone(),
        filters: stroke.filters.clone(),
        gradient_stops: stroke.gradient_stops.clone(),
        gradient_transform: stroke.gradient_transform.clone(),
        horizontal_alignment: stroke.horizontal_alignment.clone(),
        image_hash: stroke.image_hash.clone(),
        image_rotation: stroke.image_rotation.clone(),
        image_scale_mode: Field::Value(ImageScaleMode::Fill),
        image_transform: stroke.image_transform.clone(),
        mesh_columns: stroke.mesh_columns.clone(),
        mesh_points: stroke.mesh_points.clone(),
        mesh_rows: stroke.mesh_rows.clone(),
        noise_size: stroke.noise_size.clone(),
        noise_type: stroke.noise_type.clone(),
        opacity: 1.0,
        pattern_spacing: stroke.pattern_spacing.clone(),
        pattern_tile_type: stroke.pattern_tile_type.clone(),
        scale: stroke.scale.clone(),
        source_node_id: stroke.source_node_id.clone(),
        spacing: stroke.spacing.clone(),
        type_: stroke.type_,
        vertical_alignment: stroke.vertical_alignment.clone(),
        visible: true,
        key_order: Default::default(),
    }
}

/// `adjustedPaints(node)`: the fills then the strokes that are images with adjustments.
pub fn adjusted_paints(node: &SceneNode) -> Vec<AdjustedPaint<'_>> {
    let mut paints = Vec::new();
    if let Some(fills) = node.fills.value() {
        for fill in fills {
            if !adjusted_paint_fields(&fill.type_, &fill.image_hash, &fill.filters) {
                continue;
            }
            let (Some(image_hash), Some(filters)) =
                (truthy_hash(&fill.image_hash), fill.filters.value())
            else {
                continue;
            };
            paints.push(AdjustedPaint {
                image_hash,
                filters,
                render_fill: fill_for_render(fill),
            });
        }
    }
    if let Some(strokes) = node.strokes.value() {
        for stroke in strokes {
            if !adjusted_paint_fields(&stroke.type_, &stroke.image_hash, &stroke.filters) {
                continue;
            }
            let (Some(image_hash), Some(filters)) =
                (truthy_hash(&stroke.image_hash), stroke.filters.value())
            else {
                continue;
            };
            paints.push(AdjustedPaint {
                image_hash,
                filters,
                render_fill: fill_for_render_from_stroke(stroke),
            });
        }
    }
    paints
}

/// `adjustedPaints(node).length > 0`.
pub fn paints_adjusted_image(node: &SceneNode) -> bool {
    node.fills.value().is_some_and(|fills| {
        fills
            .iter()
            .any(|fill| adjusted_paint_fields(&fill.type_, &fill.image_hash, &fill.filters))
    }) || node.strokes.value().is_some_and(|strokes| {
        strokes
            .iter()
            .any(|stroke| adjusted_paint_fields(&stroke.type_, &stroke.image_hash, &stroke.filters))
    })
}

/// Every node under `node_ids`, each once, in the order `subtree` visits them.
pub fn subtree_nodes<'a>(graph: &'a Graph, node_ids: &[JsString]) -> Vec<&'a SceneNode> {
    let mut pending: Vec<JsString> = node_ids.to_vec();
    let mut seen: HashSet<JsString> = HashSet::new();
    let mut nodes = Vec::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(node) = graph.node(&id) else {
            continue;
        };
        nodes.push(node);
        if let Some(children) = node.child_ids.value() {
            pending.extend(children.iter().cloned());
        }
    }
    nodes
}

/// `hasAdjustedImagePaints(graph, nodeIds)`: any paint under `node_ids` is an image with
/// adjustments the vector formats must bake.
pub fn has_adjusted_image_paints(graph: &Graph, node_ids: &[JsString]) -> bool {
    subtree_nodes(graph, node_ids)
        .iter()
        .any(|node| paints_adjusted_image(node))
}

/// `bakedHash`: the hash the bake stored for this paint's image and filters, when one was baked.
fn baked_hash<'a>(
    image_hash: &Field<JsString>,
    filters: &Field<ImageFilters>,
    baked: &'a HashMap<String, String>,
) -> Option<&'a String> {
    let hash = truthy_hash(image_hash)?;
    let filters = filters
        .value()
        .filter(|filters| has_image_adjustments(filters))?;
    baked.get(&image_paint_key(hash, filters))
}

/// `withBakedImage(paint, baked)` for a fill: the paint drawing its baked PNG with no adjustments
/// left, or `None` when the paint keeps its own image.
pub fn with_baked_fill(fill: &Fill, baked: &HashMap<String, String>) -> Option<Fill> {
    if fill.type_ != FillType::Image {
        return None;
    }
    let hash = baked_hash(&fill.image_hash, &fill.filters, baked)?;
    let mut copy = fill.clone();
    copy.image_hash = Field::Value(JsString::from(hash.as_str()));
    copy.filters = Field::Absent;
    Some(copy)
}

/// `withBakedImage(paint, baked)` for a stroke.
pub fn with_baked_stroke(stroke: &Stroke, baked: &HashMap<String, String>) -> Option<Stroke> {
    if stroke.type_ != FillType::Image {
        return None;
    }
    let hash = baked_hash(&stroke.image_hash, &stroke.filters, baked)?;
    let mut copy = stroke.clone();
    copy.image_hash = Field::Value(JsString::from(hash.as_str()));
    copy.filters = Field::Absent;
    Some(copy)
}

#[cfg(test)]
mod tests {
    use super::{has_image_adjustments, image_paint_key};
    use scene_graph::types::{Field, ImageFilters, JsString};

    #[test]
    fn adjustments_only_count_a_value_away_from_zero() {
        let mut filters = ImageFilters::default();
        assert!(!has_image_adjustments(&filters));
        filters.exposure = Field::Value(0.0);
        assert!(!has_image_adjustments(&filters));
        filters.exposure = Field::Value(-0.0);
        assert!(!has_image_adjustments(&filters));
        filters.tint = Field::Value(0.25);
        assert!(has_image_adjustments(&filters));
        filters.tint = Field::Absent;
        filters.shadows = Field::Value(-0.5);
        assert!(has_image_adjustments(&filters));
    }

    #[test]
    fn bake_key_carries_only_the_present_fields() {
        let filters = ImageFilters {
            exposure: Field::Value(0.3),
            contrast: Field::Value(0.2),
            ..ImageFilters::default()
        };
        assert_eq!(
            image_paint_key(&JsString::from("abc"), &filters),
            "abc:{\"contrast\":0.2,\"exposure\":0.3}"
        );
    }
}
