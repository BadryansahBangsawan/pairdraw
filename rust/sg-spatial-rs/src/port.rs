//! The Rust port of `spatial.ts`: the S1 interpreter of `rust/shared/sg-script` with the S2
//! operations, each a call into the hit-test and spatial readers of `rust/shared/scene-graph`.

#![forbid(unsafe_code)]

use std::cell::Cell;

use indexmap::IndexSet;
use js_json::Json;
use scene_graph::matrix::Mat3;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{
    Bounds, axis_aligned_bounds_at, local_transform_from_world, node_rotation_origin,
    node_world_bounds,
};
use scene_graph::scene::draw_order::drawn_child_ids;
use scene_graph::scene::geometry::{compute_bounds, polygon_vertices};
use scene_graph::scene::group_bounds::GroupFit;
use scene_graph::scene::hit_test::shows_paint;
use scene_graph::scene::snap::{
    DEFAULT_SNAP_THRESHOLD, SpacingSpan, compute_selection_bounds, compute_snap, spacing_targets,
};
use scene_graph::types::{JsString, SceneNode, encode_node, encode_node_patch};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_num, enc_str};
use sg_script::read::{
    field, invalid, num, optional_bool, optional_num, optional_text, text, text_list,
};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// `MAX_POINTS` (spatial.ts:46).
const MAX_POINTS: f64 = 10_000.0;

thread_local! {
    /// The module counter of `group-bounds.ts` (`groupFits`), reset when a script starts.
    static GROUP_FITS: Cell<f64> = const { Cell::new(0.0) };
}

fn node<'g>(g: &'g Graph, id: &JsString) -> R<&'g SceneNode> {
    g.node(id)
        .ok_or_else(|| invalid(format!("no node \"{id}\"")))
}

fn id_list(op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    Ok(text_list(op, key)?
        .iter()
        .map(|s| JsString::from(s.as_str()))
        .collect())
}

/// `nodes(graph, op, key)` (spatial.ts:54): the ids, each one checked.
fn node_ids(g: &Graph, op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let ids = id_list(op, key)?;
    for id in &ids {
        node(g, id)?;
    }
    Ok(ids)
}

fn lookup<'g>(g: &'g Graph, ids: &[JsString]) -> Vec<&'g SceneNode> {
    ids.iter().filter_map(|id| g.node(id)).collect()
}

fn id_set(op: Op<'_>, key: &str) -> R<IndexSet<JsString>> {
    Ok(id_list(op, key)?.into_iter().collect())
}

fn hit(found: Option<JsString>) -> String {
    found.map_or_else(|| "null".to_owned(), |id| enc_js(&id))
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn record<'a>(op: Op<'a>, key: &str, what: &str) -> R<Op<'a>> {
    match field(op, key) {
        Some(Json::Obj(entries)) => Ok(entries),
        _ => Err(invalid(format!("\"{key}\" must be a {what}"))),
    }
}

fn rect(op: Op<'_>, key: &str) -> R<Bounds> {
    let r = record(op, key, "rect")?;
    Ok(Bounds {
        x: num(r, "x")?,
        y: num(r, "y")?,
        width: num(r, "width")?,
        height: num(r, "height")?,
    })
}

fn optional_rect(op: Op<'_>, key: &str) -> R<Option<Bounds>> {
    match field(op, key) {
        None => Ok(None),
        Some(_) => rect(op, key).map(Some),
    }
}

fn vector(op: Op<'_>, key: &str) -> R<(f64, f64)> {
    let r = record(op, key, "point")?;
    Ok((num(r, "x")?, num(r, "y")?))
}

fn matrix(op: Op<'_>, key: &str) -> R<Mat3> {
    let refuse = || invalid(format!("\"{key}\" must be nine numbers"));
    let Some(Json::Arr(items)) = field(op, key) else {
        return Err(refuse());
    };
    if items.len() != 9 {
        return Err(refuse());
    }
    let mut m = [0.0; 9];
    for (slot, item) in m.iter_mut().zip(items) {
        let entry = [(vec![0x6e], item.clone())];
        *slot = num(&entry, "n").map_err(|_| refuse())?;
    }
    Ok(m)
}

fn enc_xy(x: f64, y: f64) -> String {
    format!("{{\"x\":{},\"y\":{}}}", enc_num(x), enc_num(y))
}

fn enc_bounds(b: &Bounds) -> String {
    format!(
        "{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",
        enc_num(b.x),
        enc_num(b.y),
        enc_num(b.width),
        enc_num(b.height)
    )
}

fn enc_matrix(m: &Mat3) -> String {
    let cells: Vec<String> = m.iter().map(|n| enc_num(*n)).collect();
    format!("[{}]", cells.join(","))
}

fn enc_list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn enc_spans(spans: &[SpacingSpan]) -> String {
    enc_list(spans.iter().map(|s| {
        format!(
            "{{\"start\":{},\"end\":{},\"crossStart\":{},\"crossEnd\":{}}}",
            enc_num(s.start),
            enc_num(s.end),
            enc_num(s.cross_start),
            enc_num(s.cross_end)
        )
    }))
}

/// `encodeFit(fit)` (spatial.ts:96).
fn enc_fit(fit: Option<&GroupFit>) -> String {
    let Some(fit) = fit else {
        return "null".into();
    };
    let placements = |map: &indexmap::IndexMap<JsString, scene_graph::types::NodePatch>| {
        let entries: Vec<String> = map
            .iter()
            .map(|(id, value)| format!("[{},{}]", enc_js(id), encode_node_patch(value)))
            .collect();
        format!("{{\"$map\":[{}]}}", entries.join(","))
    };
    let removed = enc_list(fit.removed.iter().map(|(n, index)| {
        format!(
            "{{\"node\":{},\"index\":{}}}",
            encode_node(n),
            enc_num(*index)
        )
    }));
    format!(
        "{{\"before\":{},\"after\":{},\"removed\":{removed}}}",
        placements(&fit.before),
        placements(&fit.after)
    )
}

/// `guardPointCounts(graph)` (spatial.ts:88).
fn guard_point_counts(g: &Graph) -> R<()> {
    for n in g.nodes() {
        let kind = n.type_.value().map_or("", |t| t.as_str());
        if matches!(kind, "POLYGON" | "STAR")
            && n.point_count.value().is_some_and(|c| *c > MAX_POINTS)
        {
            return Err(invalid("a polygon has more points than the driver allows"));
        }
    }
    Ok(())
}

/// `fitSteps(op)` (spatial.ts:104): `true` for undo, `false` for redo.
fn fit_steps(op: Op<'_>) -> R<Vec<bool>> {
    text_list(op, "then")?
        .into_iter()
        .map(|step| match step.as_str() {
            "undo" => Ok(true),
            "redo" => Ok(false),
            _ => Err(invalid(format!("unknown fit step \"{step}\""))),
        })
        .collect()
}

/// The S2 operations (`spatialOps`, spatial.ts:112).
fn spatial_ops(_: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "hitTest"
        | "hitTestDeep"
        | "hitTestSelectable"
        | "hitTestOpenContainer"
        | "isPointMaskedOut"
        | "polygonVertices" => guard_point_counts(g).and_then(|()| guarded_op(g, name, op)),
        _ => plain_op(g, name, op)?,
    })
}

/// The ops that may build polygon vertices, once `guard_point_counts` let them run.
fn guarded_op(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "hitTest" => {
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            let scope = optional_text(op, "scopeId")?;
            g.hit_test(px, py, scope.as_ref()).map(hit)
        }
        "hitTestDeep" => {
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            let scope = optional_text(op, "scopeId")?;
            let pad = optional_num(op, "pad")?.unwrap_or(0.0);
            g.hit_test_deep(px, py, scope.as_ref(), pad).map(hit)
        }
        "hitTestSelectable" => {
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            let scope = text(op, "scopeId")?;
            let selected: Vec<JsString> = id_set(op, "selectedIds")?.into_iter().collect();
            let pad = optional_num(op, "pad")?.unwrap_or(0.0);
            let locked = optional_bool(op, "locked")?.unwrap_or(false);
            g.hit_test_selectable(px, py, &scope, &selected, pad, locked)
                .map(hit)
        }
        "hitTestOpenContainer" => {
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            let scope = text(op, "scopeId")?;
            g.hit_test_open_container(px, py, &scope).map(hit)
        }
        "isPointMaskedOut" => {
            let masks = match field(op, "masks") {
                None => None,
                Some(_) => Some(node_ids(g, op, "masks")?),
            };
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            g.is_point_masked_out(masks.as_deref(), px, py)
                .map(bool_text)
        }
        _ => {
            let n = node(g, &text(op, "id")?)?;
            Ok(enc_list(
                polygon_vertices(n).into_iter().map(|(x, y)| enc_xy(x, y)),
            ))
        }
    }
}

/// Every other S2 op; `None` leaves the op to S1.
fn plain_op(g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "isOpenContainer" => text(op, "nodeId").map(|id| bool_text(g.is_open_container(&id))),
        "isPointInNode" => (|| {
            let id = text(op, "nodeId")?;
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            g.is_point_in_node(&id, px, py).map(bool_text)
        })(),
        "hitTestDropTarget" => (|| {
            let sets = match field(op, "componentSetIds") {
                None => None,
                Some(_) => Some(id_set(op, "componentSetIds")?),
            };
            let (px, py) = (num(op, "px")?, num(op, "py")?);
            let exclude = id_set(op, "excludeIds")?;
            let scope = optional_text(op, "scopeId")?;
            g.hit_test_drop_target(px, py, &exclude, scope.as_ref(), sets.as_ref())
                .map(hit)
        })(),
        "hitTestDeepInRect" => (|| {
            let r = rect(op, "rect")?;
            let scope = text(op, "scopeId")?;
            Ok(enc_ids(&g.hit_test_deep_in_rect(&r, &scope)))
        })(),
        "clippingMasks" => {
            id_list(op, "childIds").map(|ids| enc_list(g.clipping_masks(&ids).iter().map(enc_ids)))
        }
        "showsPaint" => {
            text(op, "id").and_then(|id| node(g, &id).map(|n| bool_text(shows_paint(n))))
        }
        "drawnChildIds" => {
            text(op, "id").and_then(|id| node(g, &id).map(|n| enc_ids(&drawn_child_ids(n))))
        }
        _ => return coordinate_op(g, name, op),
    })
}

/// The `coordinate.ts` and `geometry.ts` ops.
fn coordinate_op(g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    let one = |op: Op<'_>| text(op, "id");
    Some(match name {
        "getWorldMatrix" => one(op)
            .and_then(|id| node(g, &id).map(|n| enc_matrix(&g.world_matrix_of(n)))),
        "getAxisAlignedWorldBounds" => one(op)
            .and_then(|id| node(g, &id).map(|n| enc_bounds(&g.axis_aligned_world_bounds(n)))),
        "getAxisAlignedBoundsAt" => (|| {
            let n = node(g, &one(op)?)?;
            Ok(enc_bounds(&axis_aligned_bounds_at(n, &matrix(op, "world")?)))
        })(),
        "getParentWorldMatrix" => optional_text(op, "parent")
            .map(|parent| enc_matrix(&g.parent_world_matrix_of(parent.as_ref()))),
        "getAxisAlignedBoundsInParent" => (|| {
            let ids = node_ids(g, op, "ids")?;
            let parent = text(op, "parentId")?;
            Ok(enc_bounds(
                &g.axis_aligned_bounds_in_parent(&lookup(g, &ids), &parent),
            ))
        })(),
        "coordinate.getAbsolutePosition" => one(op).and_then(|id| {
            node(g, &id).map(|n| {
                let (x, y) = g.absolute_position_of(n);
                enc_xy(x, y)
            })
        }),
        "getAbsoluteRotation" => {
            one(op).and_then(|id| node(g, &id).map(|n| enc_num(g.absolute_rotation(n))))
        }
        "getAbsolutePositionFull" => one(op).and_then(|id| {
            node(g, &id).map(|n| {
                let p = g.absolute_position_full(n);
                format!(
                    "{{\"x\":{},\"y\":{},\"boundX\":{},\"boundY\":{},\"width\":{},\"height\":{},\"rotation\":{},\"centerX\":{},\"centerY\":{}}}",
                    enc_num(p.x),
                    enc_num(p.y),
                    enc_num(p.bound_x),
                    enc_num(p.bound_y),
                    enc_num(p.width),
                    enc_num(p.height),
                    enc_num(p.rotation),
                    enc_num(p.center_x),
                    enc_num(p.center_y)
                )
            })
        }),
        "getNodeRotationOrigin" => one(op).and_then(|id| {
            node(g, &id).map(|n| {
                let v = node_rotation_origin(n);
                enc_xy(v.x, v.y)
            })
        }),
        "getNodeLocalMatrix" => (|| {
            let n = node(g, &one(op)?)?;
            let placement = scene_graph::scene::coordinate::Placement::of(n);
            let m = match field(op, "position") {
                None => scene_graph::scene::coordinate::node_local_matrix(n),
                Some(_) => {
                    let (x, y) = vector(op, "position")?;
                    placement.local_matrix(x, y)
                }
            };
            Ok(enc_matrix(&m))
        })(),
        "getNodeWorldBounds" => {
            one(op).and_then(|id| node(g, &id).map(|n| enc_bounds(&node_world_bounds(n))))
        }
        "getWorldHandles" => (|| {
            let n = node(g, &one(op)?)?;
            let local = optional_rect(op, "localRect")?;
            let h = g.world_handles(n, local.as_ref());
            let names = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
            let fields: Vec<String> = names
                .iter()
                .zip(h)
                .map(|(name, (x, y))| format!("\"{name}\":{}", enc_xy(x, y)))
                .collect();
            Ok(format!("{{{}}}", fields.join(",")))
        })(),
        "localTransformFromWorld" => (|| {
            let n = node(g, &one(op)?)?;
            let (world, parent) = (matrix(op, "world")?, matrix(op, "parentWorld")?);
            Ok(match local_transform_from_world(n, &world, &parent) {
                None => "null".into(),
                Some(t) => format!(
                    "{{\"rotation\":{},\"flipX\":{},\"flipY\":{},\"x\":{},\"y\":{}}}",
                    enc_num(t.rotation),
                    bool_text(t.flip_x),
                    bool_text(t.flip_y),
                    enc_num(t.x),
                    enc_num(t.y)
                ),
            })
        })(),
        "getParentToContainerMatrix" => one(op)
            .and_then(|id| node(g, &id).map(|n| enc_matrix(&g.parent_to_container_matrix(n)))),
        "computeBounds" => (|| {
            let Some(Json::Arr(items)) = field(op, "rects") else {
                return Err(invalid("\"rects\" must be a list"));
            };
            let keyed: Vec<(Vec<u16>, Json)> = items
                .iter()
                .enumerate()
                .map(|(i, item)| (i.to_string().encode_utf16().collect(), item.clone()))
                .collect();
            let rects = (0..items.len())
                .map(|i| rect(&keyed, &i.to_string()))
                .collect::<R<Vec<_>>>()?;
            Ok(enc_bounds(&compute_bounds(&rects)))
        })(),
        "computeAbsoluteBounds" => node_ids(g, op, "ids")
            .map(|ids| enc_bounds(&g.compute_absolute_bounds(&lookup(g, &ids)))),
        _ => return snap_op(g, name, op),
    })
}

/// The `snap.ts` and `group-bounds.ts` ops.
fn snap_op(g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "computeSnap" => (|| {
            let moving = id_set(op, "movingIds")?;
            let bounds = rect(op, "movingBounds")?;
            let ids = node_ids(g, op, "ids")?;
            let threshold = optional_num(op, "threshold")?.unwrap_or(DEFAULT_SNAP_THRESHOLD);
            let r = compute_snap(&moving, &bounds, &lookup(g, &ids), threshold);
            let guides = enc_list(r.guides.iter().map(|guide| {
                format!(
                    "{{\"axis\":{},\"position\":{},\"from\":{},\"to\":{}}}",
                    enc_str(&guide.axis.to_string()),
                    enc_num(guide.position),
                    enc_num(guide.from),
                    enc_num(guide.to)
                )
            }));
            Ok(format!(
                "{{\"dx\":{},\"dy\":{},\"guides\":{guides}}}",
                enc_num(r.dx),
                enc_num(r.dy)
            ))
        })(),
        "computeSelectionBounds" => node_ids(g, op, "ids").map(|ids| {
            compute_selection_bounds(&lookup(g, &ids))
                .map_or_else(|| "null".to_owned(), |b| enc_bounds(&b))
        }),
        "spacingTargets" => (|| {
            let moving = id_set(op, "movingIds")?;
            let ids = node_ids(g, op, "ids")?;
            let (x, y) = spacing_targets(&moving, &lookup(g, &ids));
            Ok(format!(
                "{{\"x\":{},\"y\":{}}}",
                enc_spans(&x),
                enc_spans(&y)
            ))
        })(),
        "groupBounds" => (|| {
            let ids = node_ids(g, op, "childIds")?;
            let parent = text(op, "parentId")?;
            let origin = vector(op, "origin")?;
            Ok(enc_bounds(&g.group_bounds(
                &lookup(g, &ids),
                &parent,
                origin,
            )))
        })(),
        "fitEnclosingGroups" => (|| {
            let steps = fit_steps(op)?;
            let parents = id_list(op, "parentIds")?;
            let mut fits = GROUP_FITS.get();
            let fit = g.fit_enclosing_groups(&parents, &mut fits);
            GROUP_FITS.set(fits);
            let fit = fit?;
            let result = enc_fit(fit.as_ref());
            if let Some(fit) = &fit {
                for undo in steps {
                    if undo {
                        g.undo_group_fit(fit)?;
                    } else {
                        g.redo_group_fit(fit)?;
                    }
                }
            }
            Ok(result)
        })(),
        "groupFitCount" => Ok(enc_num(GROUP_FITS.get())),
        "resetGroupFitCount" => {
            GROUP_FITS.set(0.0);
            Ok(UNDEFINED.to_owned())
        }
        _ => return None,
    })
}

/// Port of `runSpatialScript` (`spatial.ts:264`).
pub fn run_spatial_script(script: String) -> Result<String, String> {
    GROUP_FITS.set(0.0);
    sg_script::run_graph_script_with(&script, spatial_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results(script: &str) -> String {
        let out = run_spatial_script(script.into()).unwrap_or_default();
        out.split(",\"events\"")
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    #[test]
    fn hit_tests_a_rectangle_in_a_frame() {
        let got = results(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"width":100,"height":100}},{"op":"createNode","type":"RECTANGLE","parent":"0:3","overrides":{"x":10,"y":10,"width":20,"height":20}},{"op":"hitTestDeep","px":15,"py":15},{"op":"hitTest","px":15,"py":15},{"op":"hitTestDeep","px":90,"py":90}]"#,
        );
        assert_eq!(
            got,
            r#"{"results":[{"ok":"0:3"},{"ok":"0:4"},{"ok":"0:4"},{"ok":"0:4"},{"ok":null}]"#
        );
    }

    #[test]
    fn refuses_a_missing_node_and_a_bad_rect() {
        let got = results(
            r#"[{"op":"getWorldMatrix","id":"9:9"},{"op":"computeBounds","rects":[{"x":1}]},{"op":"groupFitCount"}]"#,
        );
        assert_eq!(
            got,
            r#"{"results":[{"error":"InvalidOp: no node \"9:9\""},{"error":"InvalidOp: \"y\" must be a number"},{"ok":0}]"#
        );
    }
}
