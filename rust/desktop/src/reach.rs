//! How far each layer of a page draws, so that an edit redraws only what it touches. The areas may be
//! larger than what a layer paints, never smaller; a layer whose area is not known reaches everywhere.

use std::collections::{HashMap, HashSet};

use pairdraw_renderer::shaders::shader_of_paint;
use pairdraw_renderer::visual_bounds::map_visual_bounds;
use scene_graph::matrix::{Mat3, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::text_overflow::text_lines_reach;
use scene_graph::scene::geometry::visual::{
    geometry_blob_bounds, stroke_overflow, text_decoration_overflow, union_visual_bounds,
};
use scene_graph::scene::values::num;
use scene_graph::types::{
    Effect, Field, FillType, GeometryPath, JsString, SceneNode, TextLength, TextLengthUnit,
};

/// More changed layers than this are not followed one by one.
const MOST_CHANGES: usize = 256;

const EVERYWHERE: VisualBounds = VisualBounds {
    min_x: f64::NEG_INFINITY,
    min_y: f64::NEG_INFINITY,
    max_x: f64::INFINITY,
    max_y: f64::INFINITY,
};

/// What a layer's pixels depend on besides the layer and the pixels right beneath it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Special {
    /// The pixels around them (a blur, noise, a texture): it is drawn as a whole or not at all.
    Around,
    /// Another layer (a pattern fill), so every change may change it.
    Elsewhere,
    /// The time (a shader): it is never kept.
    Time,
}

struct Layer {
    parent: Option<JsString>,
    /// The layer with everything in it, on the page.
    area: VisualBounds,
    /// Whether what a layer inside it draws stays that layer's own: no effect, mask or boolean
    /// operation of this layer takes its shape from it.
    open: bool,
}

pub(crate) struct Reach {
    layers: HashMap<JsString, Layer>,
    special: HashMap<JsString, (Special, VisualBounds)>,
    /// The farthest a layer has drawn past its box, with the effects of the layers around it.
    furthest: f64,
}

fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn is(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

fn kind_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

fn parent_of(node: &SceneNode) -> Option<&JsString> {
    node.parent_id.value().and_then(Option::as_ref)
}

fn grown(area: VisualBounds, by: f64) -> VisualBounds {
    VisualBounds {
        min_x: area.min_x - by,
        min_y: area.min_y - by,
        max_x: area.max_x + by,
        max_y: area.max_y + by,
    }
}

fn is_visible(effect: &Effect) -> bool {
    match effect {
        Effect::ShadowEffect(effect) => effect.visible,
        Effect::NoiseEffect(effect) => effect.visible,
        Effect::ShaderEffect(effect) => effect.visible,
        Effect::TextureEffect(effect) => effect.visible,
    }
}

fn is_open(graph: &Graph, node: &SceneNode) -> bool {
    matches!(
        kind_of(node),
        "CANVAS" | "FRAME" | "GROUP" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
    ) && !items(&node.effects).iter().any(is_visible)
        && !items(&node.child_ids)
            .iter()
            .any(|id| graph.node(id).is_some_and(|child| is(&child.is_mask)))
}

fn clips(node: &SceneNode) -> bool {
    is(&node.clips_content) && matches!(kind_of(node), "FRAME" | "COMPONENT" | "INSTANCE")
}

fn special_of(node: &SceneNode) -> Option<Special> {
    if !is(&node.visible) {
        return None;
    }
    let effects = || items(&node.effects).iter().filter(|e| is_visible(e));
    let fills = items(&node.fills);
    if effects().any(|effect| matches!(effect, Effect::ShaderEffect(_)))
        || fills
            .iter()
            .any(|fill| shader_of_paint(node, fill).is_some())
    {
        return Some(Special::Time);
    }
    if fills.iter().any(|fill| fill.type_ == FillType::Pattern)
        || items(&node.strokes)
            .iter()
            .any(|stroke| stroke.type_ == FillType::Pattern)
    {
        return Some(Special::Elsewhere);
    }
    let reads_around = |effect: &Effect| match effect {
        Effect::ShadowEffect(effect) => {
            !matches!(effect.type_.as_str(), "DROP_SHADOW" | "INNER_SHADOW")
        }
        _ => true,
    };
    effects().any(reads_around).then_some(Special::Around)
}

/// How far a layer draws past its shape.
fn margin(node: &SceneNode) -> f64 {
    let Ok(stroke) = stroke_overflow(node) else {
        return f64::INFINITY;
    };
    let effect = items(&node.effects)
        .iter()
        .map(|effect| match effect {
            // A blur fades out at three times its sigma, 0.43 of the radius.
            Effect::ShadowEffect(effect) => {
                effect.radius * 2.0
                    + effect.spread.abs()
                    + effect.offset.x.abs().max(effect.offset.y.abs())
            }
            Effect::TextureEffect(effect) => effect.radius * 2.0,
            Effect::NoiseEffect(_) | Effect::ShaderEffect(_) => 0.0,
        })
        .fold(0.0, f64::max);
    // A glyph may lean or rise out of its line.
    let glyphs = if kind_of(node) == "TEXT" {
        items(&node.style_runs)
            .iter()
            .map(|run| num(&run.style.font_size))
            .fold(num(&node.font_size), f64::max)
            + text_decoration_overflow(node)
    } else {
        0.0
    };
    1.0 + stroke + effect + glyphs
}

/// More than the width and height the lines of a text can take up: they are known only once they are
/// laid out, and the box may not hold them.
fn most_text_size(node: &SceneNode) -> (f64, f64) {
    let Some(text) = node.text.value().filter(|_| kind_of(node) == "TEXT") else {
        return (0.0, 0.0);
    };
    let runs = items(&node.style_runs).iter().map(|run| &run.style);
    let sizes = runs.clone().map(|run| num(&run.font_size));
    let size = sizes.fold(num(&node.font_size), f64::max);
    let most = |lengths: &mut dyn Iterator<Item = &TextLength>| {
        lengths
            .map(|length| match length.unit {
                TextLengthUnit::Percent => length.value / 100.0 * size,
                TextLengthUnit::Pixels => length.value,
            })
            .fold(0.0, f64::max)
    };
    let spacings = runs.clone().filter_map(|run| run.letter_spacing.value());
    let spacing = most(&mut spacings.chain(node.letter_spacing.value()));
    let heights = runs.filter_map(|run| run.line_height.value()?.as_ref());
    let line = most(&mut heights.chain(node.line_height.value().and_then(Option::as_ref)));
    let breaks = text
        .0
        .iter()
        .filter(|unit| matches!(unit, 10 | 13 | 0x2028 | 0x2029))
        .count() as f64;
    let letters = text.0.len() as f64;
    // A letter is no wider than 1.2 times its size, and words that move on leave gaps.
    let width = letters * (size * 1.2 + spacing);
    let wrapped = width * 1.5 / num(&node.width).max(1.0);
    let height = (1.0 + breaks + wrapped.min(letters)) * line.max(size * 2.0)
        + breaks * num(&node.paragraph_spacing);
    let wraps = matches!(
        node.text_auto_resize.value().map(|resize| resize.as_str()),
        Some("NONE" | "HEIGHT" | "TRUNCATE")
    );
    (if wraps { 0.0 } else { width }, height)
}

/// What the layer draws itself, before its margin and in its own axes.
fn own_box(node: &SceneNode) -> VisualBounds {
    if node.text_path_data.value().is_some_and(Option::is_some) {
        return EVERYWHERE;
    }
    let (mut top, mut bottom) = text_lines_reach(node);
    let (line, lines) = most_text_size(node);
    bottom = bottom.max(lines);
    if node
        .text_align_vertical
        .value()
        .is_some_and(|a| a.as_str() != "TOP")
    {
        top = top.min(num(&node.height) - lines);
    }
    let width = num(&node.width);
    let starts_left = node
        .text_align_horizontal
        .value()
        .is_none_or(|align| align.as_str() == "LEFT");
    let mut area = VisualBounds {
        min_x: if starts_left {
            0.0
        } else {
            (width - line).min(0.0)
        },
        min_y: top,
        max_x: width.max(line),
        max_y: bottom,
    };
    let paths: Vec<&GeometryPath> = items(&node.fill_geometry)
        .iter()
        .chain(items(&node.stroke_geometry))
        .collect();
    if let Some(path) = geometry_blob_bounds(&paths) {
        area = union_visual_bounds(
            area,
            VisualBounds {
                min_x: path.x,
                min_y: path.y,
                max_x: path.x + path.width,
                max_y: path.y + path.height,
            },
        );
    }
    if let Some(network) = node.vector_network.value().and_then(Option::as_ref) {
        // A curve stays inside its points and handles; a rounded corner inside its corner.
        let handles = network.segments.iter().flat_map(|segment| {
            [
                (segment.start, &segment.tangent_start),
                (segment.end, &segment.tangent_end),
            ]
            .into_iter()
            .filter_map(|(index, handle)| {
                let vertex = network.vertices.get(index as usize)?;
                Some((vertex.x + handle.x, vertex.y + handle.y))
            })
        });
        for (x, y) in network.vertices.iter().map(|v| (v.x, v.y)).chain(handles) {
            area = union_visual_bounds(
                area,
                VisualBounds {
                    min_x: x,
                    min_y: y,
                    max_x: x,
                    max_y: y,
                },
            );
        }
    }
    area
}

impl Reach {
    /// The layers of a page as they are now.
    pub(crate) fn measure(graph: &Graph, page_id: &JsString) -> Self {
        let mut reach = Reach {
            layers: HashMap::new(),
            special: HashMap::new(),
            furthest: 0.0,
        };
        let to_page = graph.parent_world_matrix_of(Some(page_id));
        if let Some(page) = graph.node(page_id) {
            for id in items(&page.child_ids) {
                reach.add(graph, id, &to_page, 0.0);
            }
        }
        reach
    }

    /// Notes a layer and what is in it, and returns its area. The effects of the layers around it
    /// draw it `around` farther.
    fn add(
        &mut self,
        graph: &Graph,
        id: &JsString,
        to_page: &Mat3,
        around: f64,
    ) -> Option<VisualBounds> {
        let node = graph.node(id)?;
        let matrix = multiply(to_page, &node_local_matrix(node));
        let margin = margin(node);
        let own = own_box(node);
        let mut area = if own == EVERYWHERE || margin.is_infinite() {
            self.furthest = f64::INFINITY;
            EVERYWHERE
        } else {
            let past = [
                -own.min_x,
                -own.min_y,
                own.max_x - num(&node.width),
                own.max_y - num(&node.height),
            ]
            .into_iter()
            .fold(0.0, f64::max);
            // Along the diagonal when the layer is turned.
            let past = (past + margin + around) * std::f64::consts::SQRT_2;
            self.furthest = self.furthest.max(past);
            map_visual_bounds(&matrix, &grown(own, margin))
        };
        let open = is_open(graph, node);
        let clips = clips(node);
        let past = if open { 0.0 } else { margin };
        for child in items(&node.child_ids) {
            let inside = self.add(graph, child, &matrix, around + past);
            if let Some(inside) = inside.filter(|_| !clips) {
                area = union_visual_bounds(area, grown(inside, past));
            }
        }
        match special_of(node) {
            Some(special) => self.special.insert(id.clone(), (special, area)),
            None => self.special.remove(id),
        };
        self.layers.insert(
            id.clone(),
            Layer {
                parent: parent_of(node).cloned(),
                area,
                open,
            },
        );
        Some(area)
    }

    /// Whether the page draws differently each time.
    pub(crate) fn follows_time(&self) -> bool {
        self.has(Special::Time)
    }

    fn has(&self, wanted: Special) -> bool {
        self.special.values().any(|(special, _)| *special == wanted)
    }

    /// How far a layer may draw past its box.
    pub(crate) fn furthest(&self) -> f64 {
        self.furthest
    }

    /// The areas of the layers that draw as a whole or not at all.
    pub(crate) fn whole(&self) -> impl Iterator<Item = &VisualBounds> {
        self.special
            .values()
            .filter(|(special, _)| *special == Special::Around)
            .map(|(_, area)| area)
    }

    /// The area of a layer with everything in it; everywhere when it is not known.
    pub(crate) fn area(&self, id: &JsString) -> VisualBounds {
        self.layers.get(id).map_or(EVERYWHERE, |layer| layer.area)
    }

    /// The layer whose drawing a change of `id` changes, as it was drawn: `id`, or the outermost
    /// layer around it that is not open.
    fn drawn_top(&self, id: &JsString) -> JsString {
        let mut top = id;
        let mut at = self.layers.get(id).and_then(|layer| layer.parent.as_ref());
        while let Some((id, layer)) = at.and_then(|id| Some((id, self.layers.get(id)?))) {
            if !layer.open {
                top = id;
            }
            at = layer.parent.as_ref();
        }
        top.clone()
    }

    /// [`Self::drawn_top`] as the layers are now; `None` for a layer that is not on the page.
    fn present_top(graph: &Graph, page_id: &JsString, id: &JsString) -> Option<JsString> {
        let mut top = id;
        let mut at = parent_of(graph.node(id)?)?;
        while at != page_id {
            let node = graph.node(at)?;
            if !is_open(graph, node) {
                top = at;
            }
            at = parent_of(node)?;
        }
        Some(top.clone())
    }

    /// Takes over the changes of the layers `ids` and returns the areas they drew and draw in, or
    /// `None` when any part of the page may have changed.
    pub(crate) fn update(
        &mut self,
        graph: &Graph,
        page_id: &JsString,
        ids: &HashSet<JsString>,
    ) -> Option<Vec<VisualBounds>> {
        if ids.contains(page_id) || ids.len() > MOST_CHANGES {
            *self = Self::measure(graph, page_id);
            return None;
        }
        let mut tops = HashSet::new();
        for id in ids {
            if self.layers.contains_key(id) {
                tops.insert(self.drawn_top(id));
            }
            tops.extend(Self::present_top(graph, page_id, id));
        }
        let mut areas: Vec<VisualBounds> = tops
            .iter()
            .filter_map(|id| self.layers.get(id).map(|layer| layer.area))
            .collect();
        for id in &tops {
            if Self::present_top(graph, page_id, id).is_none() {
                self.layers.remove(id);
                continue;
            }
            let Some(node) = graph.node(id) else { continue };
            let parent = parent_of(node);
            let Some(area) = self.add(graph, id, &graph.parent_world_matrix_of(parent), 0.0) else {
                continue;
            };
            areas.push(area);
            self.grow_around(parent.cloned(), area);
        }
        self.special.retain(|id, _| graph.node(id).is_some());
        (!self.has(Special::Elsewhere)).then_some(areas)
    }

    /// The layers around a changed one hold its new area too.
    fn grow_around(&mut self, mut parent: Option<JsString>, area: VisualBounds) {
        while let Some(layer) = parent.and_then(|id| self.layers.get_mut(&id)) {
            layer.area = union_visual_bounds(layer.area, area);
            parent = layer.parent.clone();
        }
    }
}
