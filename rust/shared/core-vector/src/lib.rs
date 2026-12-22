//! The Rust port of `packages/core/src/vector/`.
//!
//! Every export takes its arguments as the JavaScript values the bindings pass, so a malformed
//! network reads, computes and fails as the original does (`port/rt.rs`).

#![forbid(unsafe_code)]

mod bend;
mod bezier;
mod centerline;
mod connectivity;
mod curve;
mod edit;
mod fast;
mod fill;
mod freehand;
mod handles;
mod js;
mod paths;
mod rebase;
mod region_hit;
mod regions;
mod rt;
mod transform;

use serde_json::Value;

/// Runs a port over the decoded arguments and encodes its result.
fn call(args: &[&Value], f: fn(&[rt::V]) -> rt::R<rt::V>) -> Result<Value, String> {
    let values = args
        .iter()
        .map(|a| rt::from_wire(a))
        .collect::<Result<Vec<_>, _>>()?;
    rt::to_wire(&f(&values)?)
}

/// Port of `bendSegment` (`packages/core/src/vector/bend.ts:56`).
pub fn bend_segment(
    network: serde_json::Value,
    segment_index: serde_json::Value,
    t: serde_json::Value,
    delta: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &segment_index, &t, &delta, &options],
        bend::bend_segment,
    )
}

/// Port of `splitSegmentAt` (`packages/core/src/vector/bezier.ts:51`).
pub fn split_segment_at(
    network: serde_json::Value,
    segment_index: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &segment_index, &t], bezier::split_segment_at)
}

/// Port of `removeVertex` (`packages/core/src/vector/bezier.ts:280`).
pub fn remove_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], bezier::remove_vertex)
}

/// Port of `deleteVertex` (`packages/core/src/vector/bezier.ts:326`).
pub fn delete_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], bezier::delete_vertex)
}

/// Port of `mirrorHandle` (`packages/core/src/vector/bezier.ts:436`).
pub fn mirror_handle(
    handle: serde_json::Value,
    mode: serde_json::Value,
    opposite_length: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&handle, &mode, &opposite_length], bezier::mirror_handle)
}

/// Port of `findOppositeHandle` (`packages/core/src/vector/bezier.ts:462`).
pub fn find_opposite_handle(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
    segment_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &vertex_index, &segment_index],
        bezier::find_opposite_handle,
    )
}

/// Port of `findAllHandles` (`packages/core/src/vector/bezier.ts:481`).
pub fn find_all_handles(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], bezier::find_all_handles)
}

/// Port of `fitCircleArc` (`packages/core/src/vector/centerline.ts:8`).
pub fn fit_circle_arc(pts: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&pts], centerline::fit_circle_arc)
}

/// Port of `isClosedThinCrescent` (`packages/core/src/vector/centerline.ts:48`).
pub fn is_closed_thin_crescent(network: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&network], centerline::is_closed_thin_crescent)
}

/// Port of `findConnectedComponents` (`packages/core/src/vector/connectivity.ts:8`).
pub fn find_connected_components(network: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&network], connectivity::find_connected_components)
}

/// Port of `extractSubNetwork` (`packages/core/src/vector/connectivity.ts:52`).
pub fn extract_sub_network(
    network: serde_json::Value,
    vertex_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &vertex_indices],
        connectivity::extract_sub_network,
    )
}

/// Port of `isOpenVectorNetwork` (`packages/core/src/vector/connectivity.ts:97`).
pub fn is_open_vector_network(network: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&network], connectivity::is_open_vector_network)
}

/// Port of `evalCubic` (`packages/core/src/vector/curve-math.ts:27`).
pub fn eval_cubic(
    p0x: serde_json::Value,
    p0y: serde_json::Value,
    p1x: serde_json::Value,
    p1y: serde_json::Value,
    p2x: serde_json::Value,
    p2y: serde_json::Value,
    p3x: serde_json::Value,
    p3y: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&p0x, &p0y, &p1x, &p1y, &p2x, &p2y, &p3x, &p3y, &t],
        curve::eval_cubic,
    )
}

/// Port of `splitCubicAt` (`packages/core/src/vector/curve-math.ts:56`).
pub fn split_cubic_at(
    p0: serde_json::Value,
    cp1: serde_json::Value,
    cp2: serde_json::Value,
    p3: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&p0, &cp1, &cp2, &p3, &t], curve::split_cubic_at)
}

/// Port of `segmentToAbsolute` (`packages/core/src/vector/curve-math.ts:104`).
pub fn segment_to_absolute(
    network: serde_json::Value,
    segment_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &segment_index], curve::segment_to_absolute)
}

/// Port of `isLineSegment` (`packages/core/src/vector/curve-math.ts:117`).
pub fn is_line_segment(seg: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&seg], curve::is_line_segment)
}

/// Port of `cubicExtrema` (`packages/core/src/vector/curve-math.ts:139`).
pub fn cubic_extrema(
    p0: serde_json::Value,
    p1: serde_json::Value,
    p2: serde_json::Value,
    p3: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&p0, &p1, &p2, &p3], curve::cubic_extrema)
}

/// Port of `computeAccurateBounds` (`packages/core/src/vector/curve-math.ts:168`).
pub fn compute_accurate_bounds(network: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&network], curve::compute_accurate_bounds)
}

/// Port of `nearestPointOnCubic` (`packages/core/src/vector/curve-math.ts:215`).
pub fn nearest_point_on_cubic(
    px: serde_json::Value,
    py: serde_json::Value,
    p0: serde_json::Value,
    cp1: serde_json::Value,
    cp2: serde_json::Value,
    p3: serde_json::Value,
    coarse_samples: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&px, &py, &p0, &cp1, &cp2, &p3, &coarse_samples],
        curve::nearest_point_on_cubic,
    )
}

/// Port of `nearestPointOnNetwork` (`packages/core/src/vector/curve-math.ts:292`).
pub fn nearest_point_on_network(
    px: serde_json::Value,
    py: serde_json::Value,
    network: serde_json::Value,
    threshold: serde_json::Value,
) -> Result<serde_json::Value, String> {
    nearest_point_on_network_ref(&px, &py, &network, &threshold)
}

/// `nearestPointOnNetwork` over borrowed arguments: a typed fast path for a well-formed network
/// parsed as JSON, the general JavaScript-values path for anything else.
pub fn nearest_point_on_network_ref(
    px: &serde_json::Value,
    py: &serde_json::Value,
    network: &serde_json::Value,
    threshold: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    match fast::nearest_point_on_network(px, py, network, threshold) {
        Some(result) => result,
        None => call(
            &[px, py, network, threshold],
            curve::nearest_point_on_network,
        ),
    }
}

/// Port of `cutAtVertex` (`packages/core/src/vector/edit.ts:54`).
pub fn cut_at_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], edit::cut_at_vertex)
}

/// Port of `breakAtVertex` (`packages/core/src/vector/edit.ts:76`).
pub fn break_at_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], edit::break_at_vertex)
}

/// Port of `cutSegmentAt` (`packages/core/src/vector/edit.ts:84`).
pub fn cut_segment_at(
    network: serde_json::Value,
    segment_index: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &segment_index, &t], edit::cut_segment_at)
}

/// Port of `joinEndpoints` (`packages/core/src/vector/edit.ts:124`).
pub fn join_endpoints(
    network: serde_json::Value,
    a: serde_json::Value,
    b: serde_json::Value,
    tolerance: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &a, &b, &tolerance], edit::join_endpoints)
}

/// Port of `straightenSegment` (`packages/core/src/vector/edit.ts:247`).
pub fn straighten_segment(
    network: serde_json::Value,
    segment_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &segment_index], edit::straighten_segment)
}

/// Port of `isSmoothVertex` (`packages/core/src/vector/edit.ts:260`).
pub fn is_smooth_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], edit::is_smooth_vertex)
}

/// Port of `toggleVertexSmooth` (`packages/core/src/vector/edit.ts:273`).
pub fn toggle_vertex_smooth(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &vertex_index], edit::toggle_vertex_smooth)
}

/// Port of `regenerateFillGeometry` (`packages/core/src/vector/fill-geometry.ts:54`).
pub fn regenerate_fill_geometry(
    network: serde_json::Value,
    existing: serde_json::Value,
    corner_radius: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &existing, &corner_radius],
        fill::regenerate_fill_geometry,
    )
}

/// Port of `simplifyFreehand` (`packages/core/src/vector/freehand.ts:45`).
pub fn simplify_freehand(
    points: serde_json::Value,
    tolerance: serde_json::Value,
    closed: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&points, &tolerance, &closed], freehand::simplify_freehand)
}

/// Port of `freehandNetwork` (`packages/core/src/vector/freehand.ts:98`).
pub fn freehand_network(
    controls: serde_json::Value,
    closed: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&controls, &closed], freehand::freehand_network)
}

/// Port of `vectorHandleId` (`packages/core/src/vector/handle-selection.ts:3`).
pub fn vector_handle_id(
    segment_index: serde_json::Value,
    tangent_field: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&segment_index, &tangent_field], handles::vector_handle_id)
}

/// Port of `vectorHandleParts` (`packages/core/src/vector/handle-selection.ts:7`).
pub fn vector_handle_parts(handle_id: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&handle_id], handles::vector_handle_parts)
}

/// Port of `findChainStart` (`packages/core/src/vector/path-helpers.ts:33`).
pub fn find_chain_start(
    chain: serde_json::Value,
    segments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&chain, &segments], paths::find_chain_start)
}

/// Port of `buildChains` (`packages/core/src/vector/path-helpers.ts:233`).
pub fn build_chains(segments: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&segments], paths::build_chains)
}

/// Port of `strokeRuns` (`packages/core/src/vector/path-helpers.ts:294`).
pub fn stroke_runs(segments: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&segments], paths::stroke_runs)
}

/// Port of `transformBoxPoints` (`packages/core/src/vector/point-transform.ts:34`).
pub fn transform_box_points(
    network: serde_json::Value,
    vertex_indices: serde_json::Value,
    segment_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &vertex_indices, &segment_indices],
        transform::transform_box_points,
    )
}

/// Port of `vectorPointsBox` (`packages/core/src/vector/point-transform.ts:47`).
pub fn vector_points_box(
    vertices: serde_json::Value,
    points: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&vertices, &points], transform::vector_points_box)
}

/// Port of `boxCorners` (`packages/core/src/vector/point-transform.ts:67`).
pub fn box_corners(
    r#box: serde_json::Value,
    matrix: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&r#box, &matrix], transform::box_corners)
}

/// Port of `rotationAbout` (`packages/core/src/vector/point-transform.ts:175`).
pub fn rotation_about(
    center: serde_json::Value,
    from: serde_json::Value,
    to: serde_json::Value,
    snap_degrees: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&center, &from, &to, &snap_degrees],
        transform::rotation_about,
    )
}

/// Port of `rotateBoxMatrix` (`packages/core/src/vector/point-transform.ts:184`).
pub fn rotate_box_matrix(
    center: serde_json::Value,
    angle: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&center, &angle], transform::rotate_box_matrix)
}

/// Port of `transformVectorPoints` (`packages/core/src/vector/point-transform.ts:86`).
pub fn transform_vector_points(
    network: serde_json::Value,
    points: serde_json::Value,
    matrix: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &points, &matrix],
        transform::transform_vector_points,
    )
}

/// Port of `scalesBox` (`packages/core/src/vector/point-transform.ts:131`).
pub fn scales_box(
    r#box: serde_json::Value,
    handle: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&r#box, &handle], transform::scales_box)
}

/// Port of `scaleBoxMatrix` (`packages/core/src/vector/point-transform.ts:142`).
pub fn scale_box_matrix(
    r#box: serde_json::Value,
    handle: serde_json::Value,
    offset: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&r#box, &handle, &offset, &options],
        transform::scale_box_matrix,
    )
}

/// Port of `deleteVectorParts` (`packages/core/src/vector/bezier.ts:364`).
pub fn delete_vector_parts(
    network: serde_json::Value,
    segment_indices: serde_json::Value,
    vertex_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &segment_indices, &vertex_indices],
        bezier::delete_vector_parts,
    )
}

/// Port of `duplicateVectorParts` (`packages/core/src/vector/edit.ts:181`).
pub fn duplicate_vector_parts(
    network: serde_json::Value,
    vertex_indices: serde_json::Value,
    segment_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &vertex_indices, &segment_indices],
        edit::duplicate_vector_parts,
    )
}

/// Port of `rebaseVectorNetwork` (`packages/core/src/vector/rebase.ts:18`).
pub fn rebase_vector_network(
    network: serde_json::Value,
    empty: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&network, &empty], rebase::rebase_vector_network)
}

/// Port of `regionAtPoint` (`packages/core/src/vector/region-hit.ts:103`).
pub fn region_at_point(
    network: serde_json::Value,
    point: serde_json::Value,
    tolerance: serde_json::Value,
) -> Result<serde_json::Value, String> {
    region_at_point_ref(&network, &point, &tolerance)
}

/// `regionAtPoint` over borrowed arguments: a typed fast path for a well-formed network parsed as
/// JSON, the general JavaScript-values path for anything else.
pub fn region_at_point_ref(
    network: &serde_json::Value,
    point: &serde_json::Value,
    tolerance: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    match fast::region_at_point(network, point, tolerance) {
        Some(result) => result,
        None => call(&[network, point, tolerance], region_hit::region_at_point),
    }
}

/// Port of `regionVertexIndices` (`packages/core/src/vector/region-hit.ts:118`).
pub fn region_vertex_indices(
    network: serde_json::Value,
    region_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&network, &region_index],
        region_hit::region_vertex_indices,
    )
}

/// Port of `regionHatchPeriod` (`packages/core/src/vector/region-hit.ts:135`).
pub fn region_hatch_period(zoom: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&zoom], region_hit::region_hatch_period)
}

/// Port of `remapRegions` (`packages/core/src/vector/regions.ts:3`).
pub fn remap_regions(
    regions: serde_json::Value,
    index_map: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&regions, &index_map], regions::remap_regions)
}

/// Port of `reindexRegionLoops` (`packages/core/src/vector/regions.ts:32`).
pub fn reindex_region_loops(
    regions: serde_json::Value,
    old_seg_index: serde_json::Value,
    new_seg_indices: serde_json::Value,
    segments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(
        &[&regions, &old_seg_index, &new_seg_indices, &segments],
        regions::reindex_region_loops,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn evaluates_a_cubic_at_its_middle() {
        let p = eval_cubic(
            json!(0),
            json!(0),
            json!(0),
            json!(1),
            json!(1),
            json!(1),
            json!(1),
            json!(0),
            json!(0.5),
        );
        assert_eq!(p, Ok(json!({"x": 0.5, "y": 0.75})));
    }

    #[test]
    fn handle_ids_round_trip() {
        assert_eq!(
            vector_handle_id(json!(3), json!("tangentEnd")),
            Ok(json!(7))
        );
        assert_eq!(
            vector_handle_parts(json!(7)),
            Ok(json!({"segmentIndex": 3, "tangentField": "tangentEnd"}))
        );
        assert_eq!(vector_handle_parts(json!(-1)), Ok(json!(null)));
    }

    #[test]
    fn reading_a_missing_network_throws_a_type_error() {
        let err = find_all_handles(json!(null), json!(0));
        assert!(err.is_err_and(|e| e.starts_with("TypeError: Cannot read properties of null")));
    }

    fn next_random(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    fn nan_marker() -> serde_json::Value {
        json!({ "$num": "NaN" })
    }

    fn undefined_marker() -> serde_json::Value {
        json!({ "$undefined": true })
    }

    fn pick_random(state: &mut u64, items: &[serde_json::Value]) -> serde_json::Value {
        items[(next_random(state) % items.len() as u64) as usize].clone()
    }

    fn bad_index(state: &mut u64) -> serde_json::Value {
        pick_random(
            state,
            &[
                json!(-1),
                json!(999),
                json!(0.5),
                json!(3.25),
                json!("0"),
                json!(null),
                nan_marker(),
                json!(-100),
            ],
        )
    }

    fn set_segment_field(
        state: &mut u64,
        network: &mut serde_json::Value,
        field: &str,
        value: serde_json::Value,
    ) {
        let Some(serde_json::Value::Array(segments)) = network
            .as_object_mut()
            .and_then(|object| object.get_mut("segments"))
        else {
            return;
        };
        if segments.is_empty() {
            return;
        }
        let i = (next_random(state) % segments.len() as u64) as usize;
        if let Some(segment) = segments[i].as_object_mut() {
            segment.insert(field.to_owned(), value);
        } else {
            segments[i] = json!(null);
        }
    }

    fn damage(state: &mut u64, network: &mut serde_json::Value) {
        match next_random(state) % 18 {
            0 => {
                if let Some(object) = network.as_object_mut() {
                    object.remove("vertices");
                }
            }
            1 => {
                if let Some(object) = network.as_object_mut() {
                    object.remove("segments");
                }
            }
            2 => {
                if let Some(object) = network.as_object_mut() {
                    object.remove("regions");
                }
            }
            3 => {
                if let Some(object) = network.as_object_mut() {
                    object.insert(
                        "vertices".into(),
                        pick_random(state, &[json!(null), json!("no"), json!(7), json!({})]),
                    );
                }
            }
            4 => {
                if let Some(object) = network.as_object_mut() {
                    object.insert(
                        "segments".into(),
                        pick_random(
                            state,
                            &[
                                json!(null),
                                json!("s"),
                                json!(3),
                                json!({}),
                                json!([null, 4]),
                            ],
                        ),
                    );
                }
            }
            5 => {
                if let Some(object) = network.as_object_mut() {
                    object.insert(
                        "regions".into(),
                        pick_random(state, &[json!(null), json!("r"), json!(0), json!({})]),
                    );
                }
            }
            6 => {
                let index = bad_index(state);
                set_segment_field(state, network, "start", index);
            }
            7 => {
                let index = bad_index(state);
                set_segment_field(state, network, "end", index);
            }
            8 => {
                let field = if next_random(state).is_multiple_of(2) {
                    "tangentStart"
                } else {
                    "tangentEnd"
                };
                let tangent = pick_random(
                    state,
                    &[
                        json!(null),
                        json!({}),
                        json!({ "x": "a", "y": 1 }),
                        json!({ "x": nan_marker(), "y": 0 }),
                        json!({ "x": 0, "y": 0 }),
                    ],
                );
                set_segment_field(state, network, field, tangent);
            }
            9 => {
                let Some(serde_json::Value::Array(vertices)) = network
                    .as_object_mut()
                    .and_then(|object| object.get_mut("vertices"))
                else {
                    return;
                };
                if vertices.is_empty() {
                    return;
                }
                let i = (next_random(state) % vertices.len() as u64) as usize;
                if let Some(vertex) = vertices[i].as_object_mut() {
                    if next_random(state).is_multiple_of(3) {
                        vertex.remove("x");
                    } else {
                        vertex.insert(
                            "x".into(),
                            pick_random(
                                state,
                                &[nan_marker(), json!("0"), json!(null), undefined_marker()],
                            ),
                        );
                    }
                } else {
                    vertices[i] = json!(null);
                }
            }
            10 => {
                if let Some(serde_json::Value::Array(segments)) = network
                    .as_object_mut()
                    .and_then(|object| object.get_mut("segments"))
                {
                    segments.push(pick_random(
                        state,
                        &[
                            json!(null),
                            json!(3),
                            json!({}),
                            json!({ "start": 0, "end": 0 }),
                        ],
                    ));
                }
            }
            11 => {
                if let Some(serde_json::Value::Array(vertices)) = network
                    .as_object_mut()
                    .and_then(|object| object.get_mut("vertices"))
                {
                    vertices.push(pick_random(
                        state,
                        &[json!(null), json!(3), json!([]), json!({ "x": 1 })],
                    ));
                }
            }
            12 => {
                let Some(serde_json::Value::Array(regions)) = network
                    .as_object_mut()
                    .and_then(|object| object.get_mut("regions"))
                else {
                    return;
                };
                if regions.is_empty() {
                    return;
                }
                let i = (next_random(state) % regions.len() as u64) as usize;
                if let Some(region) = regions[i].as_object_mut() {
                    match next_random(state) % 4 {
                        0 => {
                            region.insert("loops".into(), json!(null));
                        }
                        1 => {
                            region.insert("loops".into(), json!("no"));
                        }
                        2 => {
                            region.insert("windingRule".into(), json!(null));
                        }
                        _ => {
                            region.insert(
                                "loops".into(),
                                json!([[0, 999, "1"], [-1, 0.5, nan_marker()]]),
                            );
                        }
                    }
                } else {
                    regions[i] = json!({});
                }
            }
            13 => {
                if let Some(serde_json::Value::Array(regions)) = network
                    .as_object_mut()
                    .and_then(|object| object.get_mut("regions"))
                {
                    regions.push(pick_random(
                        state,
                        &[json!(null), json!({}), json!({ "loops": null })],
                    ));
                }
            }
            14 => {
                if let Some(object) = network.as_object_mut() {
                    object.insert("vertices".into(), json!([]));
                    object.insert("segments".into(), json!([]));
                    object.insert("regions".into(), json!([]));
                }
            }
            15 => set_segment_field(state, network, "start", json!(0.5)),
            16 => set_segment_field(state, network, "end", json!("0")),
            _ => {
                if let Some(object) = network.as_object_mut() {
                    object.insert(
                        "regions".into(),
                        json!([{ "windingRule": "EVENODD", "loops": [[0]] }]),
                    );
                }
            }
        }
    }

    fn random_network(state: &mut u64, damaged: bool) -> serde_json::Value {
        let n = (next_random(state) % 12) as usize;
        let closed = next_random(state).is_multiple_of(2);
        let curved = next_random(state).is_multiple_of(2);
        let mut vertices = Vec::new();
        for i in 0..n {
            let angle = i as f64 * 0.7 + (next_random(state) % 7) as f64 * 0.05;
            let radius = 30.0 + (next_random(state) % 50) as f64;
            vertices.push(json!({
                "x": angle.cos() * radius,
                "y": angle.sin() * radius,
            }));
        }
        let segment_count = if closed { n } else { n.saturating_sub(1) };
        let mut segments = Vec::new();
        for i in 0..segment_count {
            let end = if closed && i + 1 == n { 0 } else { i + 1 };
            let (tangent_start, tangent_end) = if curved {
                (
                    json!({ "x": 1.5, "y": -2.5 }),
                    json!({ "x": -0.5, "y": 3.0 }),
                )
            } else {
                (json!({ "x": 0, "y": 0 }), json!({ "x": 0, "y": 0 }))
            };
            segments.push(json!({
                "start": i,
                "end": end,
                "tangentStart": tangent_start,
                "tangentEnd": tangent_end,
            }));
        }
        let mut regions = Vec::new();
        if segment_count > 0 && !next_random(state).is_multiple_of(3) {
            let all: Vec<serde_json::Value> = (0..segment_count).map(|i| json!(i)).collect();
            let rule = if next_random(state).is_multiple_of(2) {
                "NONZERO"
            } else {
                "EVENODD"
            };
            let loop_indices = if next_random(state).is_multiple_of(5) {
                vec![json!(next_random(state) % segment_count as u64)]
            } else {
                all
            };
            regions.push(json!({ "windingRule": rule, "loops": [loop_indices] }));
        }
        let mut network = json!({
            "vertices": vertices,
            "segments": segments,
            "regions": regions,
        });
        if damaged {
            let mutations = 1 + next_random(state) % 3;
            for _ in 0..mutations {
                damage(state, &mut network);
            }
        }
        network
    }

    fn random_scalar(state: &mut u64) -> serde_json::Value {
        match next_random(state) % 10 {
            0 => nan_marker(),
            1 => json!("12.5"),
            2 => json!(null),
            3 => undefined_marker(),
            _ => json!((next_random(state) % 400) as f64 / 2.0 - 100.0),
        }
    }

    fn random_point(state: &mut u64) -> serde_json::Value {
        if next_random(state).is_multiple_of(12) {
            return pick_random(
                state,
                &[
                    json!(null),
                    json!(3),
                    json!({}),
                    json!({ "x": "1", "y": 2 }),
                    json!({ "x": nan_marker(), "y": 0 }),
                ],
            );
        }
        json!({
            "x": (next_random(state) % 400) as f64 / 2.0 - 100.0,
            "y": (next_random(state) % 400) as f64 / 2.0 - 100.0,
        })
    }

    #[test]
    fn fast_paths_match_the_general_path_on_generated_networks() {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut fast_nearest = 0usize;
        let mut fast_region = 0usize;
        for case in 0..2_000 {
            let damaged = case % 2 == 1;
            let network = random_network(&mut state, damaged);
            let px = random_scalar(&mut state);
            let py = random_scalar(&mut state);
            let threshold = if next_random(&mut state).is_multiple_of(4) {
                pick_random(
                    &mut state,
                    &[
                        json!(1e9),
                        json!(5.0),
                        json!(0.0),
                        nan_marker(),
                        undefined_marker(),
                        json!("10"),
                    ],
                )
            } else {
                json!(1e9)
            };
            let nearest = nearest_point_on_network_ref(&px, &py, &network, &threshold);
            let general = call(
                &[&px, &py, &network, &threshold],
                curve::nearest_point_on_network,
            );
            assert_eq!(
                nearest, general,
                "nearest case {case} on {network} at ({px}, {py}) threshold {threshold}"
            );
            if !damaged && fast::nearest_point_on_network(&px, &py, &network, &threshold).is_some()
            {
                fast_nearest += 1;
            }
            let point = random_point(&mut state);
            let tolerance = if next_random(&mut state).is_multiple_of(5) {
                pick_random(
                    &mut state,
                    &[
                        json!(0.25),
                        json!(0.0),
                        json!(-0.5),
                        json!("0.25"),
                        nan_marker(),
                        undefined_marker(),
                    ],
                )
            } else {
                json!(0.25)
            };
            let region = region_at_point_ref(&network, &point, &tolerance);
            let general_region = call(&[&network, &point, &tolerance], region_hit::region_at_point);
            assert_eq!(
                region, general_region,
                "region case {case} on {network} at {point} tolerance {tolerance}"
            );
            if !damaged && fast::region_at_point(&network, &point, &tolerance).is_some() {
                fast_region += 1;
            }
        }
        assert!(fast_nearest > 200, "fast nearest hit only {fast_nearest}");
        assert!(fast_region > 200, "fast region hit only {fast_region}");
    }
}
