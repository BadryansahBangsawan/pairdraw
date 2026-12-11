//! `packages/core/src/io/formats/svg/effects.ts`.

use std::collections::HashMap;

use scene_graph::matrix::{IDENTITY, Mat3, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::visual::{compute_descendant_visual_bounds, effect_overflow};
use scene_graph::types::{Effect, Field, JsString, SceneNode, ShadowEffectType};

use crate::defs::SvgExportContext;
use crate::filter::{FilterBuilder, flood_color};
use crate::grain::{noise_filter, texture_filter};
use crate::node::{AttrVal, SvgChild, SvgNode, svg};
use crate::paths::round2;

fn world_matrix_of<'g>(
    id: &JsString,
    get_node: &impl Fn(&JsString) -> Option<&'g SceneNode>,
) -> Mat3 {
    let mut chain: Vec<Mat3> = Vec::new();
    let mut cur = Some(id.clone());
    while let Some(cid) = cur {
        let Some(n) = get_node(&cid) else {
            break;
        };
        chain.push(node_local_matrix(n));
        cur = n.parent_id.value().and_then(|p| p.as_ref().cloned());
    }
    let mut m = IDENTITY;
    for item in chain.iter().rev() {
        m = multiply(&m, item);
    }
    m
}

fn collect_subtree(graph: &Graph, node: &SceneNode, out: &mut HashMap<JsString, SceneNode>) {
    let Some(id) = node.id.value() else {
        return;
    };
    if out.contains_key(id) {
        return;
    }
    out.insert(id.clone(), node.clone());
    if let Some(children) = node.child_ids.value() {
        for child in children {
            if let Some(child_node) = graph.node(child) {
                collect_subtree(graph, child_node, out);
            }
        }
    }
}

fn local_content_bounds(node: &SceneNode, ctx: &SvgExportContext<'_>) -> VisualBounds {
    let root_id = node.id.value().cloned().unwrap_or_default();
    let mut local_nodes = HashMap::new();
    collect_subtree(ctx.graph, node, &mut local_nodes);
    let mut local_root = node.clone();
    local_root.parent_id = Field::Value(None);
    local_root.x = Field::Value(0.0);
    local_root.y = Field::Value(0.0);
    local_root.rotation = Field::Value(0.0);
    local_root.flip_x = Field::Value(false);
    local_root.flip_y = Field::Value(false);
    local_root.effects = Field::Value(Vec::new());
    local_nodes.insert(root_id.clone(), local_root);

    let get_node = |id: &JsString| local_nodes.get(id);
    let bounds =
        compute_descendant_visual_bounds(std::slice::from_ref(&root_id), &get_node, &mut |id| {
            if get_node(id).is_some() {
                let m = world_matrix_of(id, &get_node);
                map_point(&m, 0.0, 0.0)
            } else {
                (0.0, 0.0)
            }
        })
        .ok()
        .flatten();
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    bounds.unwrap_or(VisualBounds {
        min_x: 0.0,
        min_y: 0.0,
        max_x: w,
        max_y: h,
    })
}

fn effect_reach_padding(effects: &[Effect]) -> [f64; 4] {
    let casting: Vec<Effect> = effects
        .iter()
        .cloned()
        .map(|effect| match effect {
            Effect::ShadowEffect(mut s)
                if matches!(
                    s.type_,
                    ShadowEffectType::DropShadow
                        | ShadowEffectType::LayerBlur
                        | ShadowEffectType::ForegroundBlur
                ) =>
            {
                s.spread = s.spread.max(0.0);
                Effect::ShadowEffect(s)
            }
            other => other,
        })
        .collect();
    let overflow = effect_overflow(&casting);
    let mut extra = 0.0_f64;
    for effect in effects {
        match effect {
            Effect::NoiseEffect(_) | Effect::ShaderEffect(_) => {}
            Effect::TextureEffect(t) => {
                extra = extra.max(t.radius);
            }
            Effect::ShadowEffect(s) => match s.type_ {
                ShadowEffectType::BackgroundBlur => {
                    extra = extra.max(s.radius);
                }
                ShadowEffectType::InnerShadow => {
                    let offset = s.offset.x.abs().max(s.offset.y.abs());
                    extra = extra.max(s.radius + s.spread.max(0.0) + offset);
                }
                ShadowEffectType::DropShadow
                | ShadowEffectType::LayerBlur
                | ShadowEffectType::ForegroundBlur => {}
            },
        }
    }
    [
        overflow[0].max(extra),
        overflow[1].max(extra),
        overflow[2].max(extra),
        overflow[3].max(extra),
    ]
}

fn effect_visible(effect: &Effect) -> bool {
    match effect {
        Effect::ShadowEffect(s) => s.visible,
        Effect::NoiseEffect(n) => n.visible,
        Effect::TextureEffect(t) => t.visible,
        Effect::ShaderEffect(_) => false,
    }
}

pub fn create_filter_def(
    node: &SceneNode,
    ctx: &mut SvgExportContext<'_>,
) -> Option<(String, SvgNode)> {
    let visible: Vec<Effect> = node
        .effects
        .value()
        .map(|list| list.iter().filter(|e| effect_visible(e)).cloned().collect())
        .unwrap_or_default();
    if visible.is_empty() {
        return None;
    }

    let id = ctx.next_def_id("fx");
    let mut filter = FilterBuilder::new(
        id.clone(),
        ctx.color_space,
        ctx.document_color_space.clone(),
    );
    let mut shape = "SourceGraphic".to_owned();

    for effect in &visible {
        match effect {
            Effect::ShadowEffect(s) => match s.type_ {
                ShadowEffectType::DropShadow => {
                    let dropped = filter.result("dropShadow");
                    let fc =
                        flood_color(&s.color, filter.color_space, &filter.document_color_space);
                    filter.push(
                        "feDropShadow",
                        vec![
                            ("in", Some(AttrVal::Str(shape))),
                            ("dx", Some(AttrVal::Num(round2(s.offset.x)))),
                            ("dy", Some(AttrVal::Num(round2(s.offset.y)))),
                            ("stdDeviation", Some(AttrVal::Num(round2(s.radius / 2.0)))),
                            ("flood-color", Some(AttrVal::Str(fc))),
                            ("flood-opacity", Some(AttrVal::Num(round2(s.color.a)))),
                            ("result", Some(AttrVal::Str(dropped.clone()))),
                        ],
                        Vec::new(),
                    );
                    shape = dropped;
                }
                ShadowEffectType::InnerShadow => {
                    let blur = filter.result("innerBlur");
                    let offset = filter.result("innerOffset");
                    let inverted = filter.result("innerInverse");
                    let shadow = filter.result("innerShadow");
                    let composited = filter.result("innerComposited");
                    filter.push(
                        "feGaussianBlur",
                        vec![
                            ("in", Some(AttrVal::Str(shape.clone()))),
                            ("stdDeviation", Some(AttrVal::Num(round2(s.radius / 2.0)))),
                            ("result", Some(AttrVal::Str(blur.clone()))),
                        ],
                        Vec::new(),
                    );
                    filter.push(
                        "feOffset",
                        vec![
                            ("in", Some(AttrVal::Str(blur))),
                            ("dx", Some(AttrVal::Num(round2(s.offset.x)))),
                            ("dy", Some(AttrVal::Num(round2(s.offset.y)))),
                            ("result", Some(AttrVal::Str(offset.clone()))),
                        ],
                        Vec::new(),
                    );
                    filter.push(
                        "feComposite",
                        vec![
                            ("in", Some(AttrVal::Str(shape.clone()))),
                            ("in2", Some(AttrVal::Str(offset))),
                            ("operator", Some(AttrVal::Str("out".into()))),
                            ("result", Some(AttrVal::Str(inverted.clone()))),
                        ],
                        Vec::new(),
                    );
                    let fc =
                        flood_color(&s.color, filter.color_space, &filter.document_color_space);
                    filter.push(
                        "feFlood",
                        vec![
                            ("flood-color", Some(AttrVal::Str(fc))),
                            ("flood-opacity", Some(AttrVal::Num(round2(s.color.a)))),
                            ("result", Some(AttrVal::Str(shadow.clone()))),
                        ],
                        Vec::new(),
                    );
                    let shadow_masked = format!("{shadow}Masked");
                    filter.push(
                        "feComposite",
                        vec![
                            ("in", Some(AttrVal::Str(shadow))),
                            ("in2", Some(AttrVal::Str(inverted))),
                            ("operator", Some(AttrVal::Str("in".into()))),
                            ("result", Some(AttrVal::Str(shadow_masked.clone()))),
                        ],
                        Vec::new(),
                    );
                    filter.push(
                        "feComposite",
                        vec![
                            ("in", Some(AttrVal::Str(shadow_masked))),
                            ("in2", Some(AttrVal::Str(shape))),
                            ("operator", Some(AttrVal::Str("over".into()))),
                            ("result", Some(AttrVal::Str(composited.clone()))),
                        ],
                        Vec::new(),
                    );
                    shape = composited;
                }
                ShadowEffectType::LayerBlur
                | ShadowEffectType::ForegroundBlur
                | ShadowEffectType::BackgroundBlur => {
                    if s.radius <= 0.0 {
                        continue;
                    }
                    let blurred = filter.result("layerBlur");
                    filter.push(
                        "feGaussianBlur",
                        vec![
                            ("in", Some(AttrVal::Str(shape))),
                            ("stdDeviation", Some(AttrVal::Num(round2(s.radius / 2.0)))),
                            ("result", Some(AttrVal::Str(blurred.clone()))),
                        ],
                        Vec::new(),
                    );
                    shape = blurred;
                }
            },
            Effect::TextureEffect(t) => {
                shape = texture_filter(&mut filter, t, &shape);
            }
            Effect::NoiseEffect(n) => {
                shape = noise_filter(&mut filter, n, &shape);
            }
            Effect::ShaderEffect(_) => {}
        }
    }

    let content = local_content_bounds(node, ctx);
    let [left, right, top, bottom] = effect_reach_padding(&visible);
    let min_x = content.min_x - left;
    let min_y = content.min_y - top;
    let max_x = content.max_x + right;
    let max_y = content.max_y + bottom;

    let children: Vec<Option<SvgChild>> = filter
        .primitives
        .into_iter()
        .map(|n| Some(SvgChild::Node(n)))
        .collect();
    let filter_node = svg(
        "filter",
        vec![
            ("id", Some(AttrVal::Str(id.clone()))),
            ("x", Some(AttrVal::Num(round2(min_x)))),
            ("y", Some(AttrVal::Num(round2(min_y)))),
            ("width", Some(AttrVal::Num(round2(max_x - min_x)))),
            ("height", Some(AttrVal::Num(round2(max_y - min_y)))),
            ("filterUnits", Some(AttrVal::Str("userSpaceOnUse".into()))),
            (
                "color-interpolation-filters",
                Some(AttrVal::Str("sRGB".into())),
            ),
        ],
        children,
    );
    Some((id, filter_node))
}
