//! The Rust port of `packages/core/src/vector/`: a thin layer over `rust/shared/core-vector`,
//! which holds the port itself. Every export takes its arguments as the JavaScript values the
//! bindings pass, so a malformed network reads, computes and fails as the original does.

#![forbid(unsafe_code)]

/// Port of `bendSegment` (`packages/core/src/vector/bend.ts:56`).
pub fn bend_segment(
    network: serde_json::Value,
    segment_index: serde_json::Value,
    t: serde_json::Value,
    delta: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::bend_segment(network, segment_index, t, delta, options)
}

/// Port of `splitSegmentAt` (`packages/core/src/vector/bezier.ts:51`).
pub fn split_segment_at(
    network: serde_json::Value,
    segment_index: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::split_segment_at(network, segment_index, t)
}

/// Port of `removeVertex` (`packages/core/src/vector/bezier.ts:280`).
pub fn remove_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::remove_vertex(network, vertex_index)
}

/// Port of `deleteVertex` (`packages/core/src/vector/bezier.ts:326`).
pub fn delete_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::delete_vertex(network, vertex_index)
}

/// Port of `mirrorHandle` (`packages/core/src/vector/bezier.ts:436`).
pub fn mirror_handle(
    handle: serde_json::Value,
    mode: serde_json::Value,
    opposite_length: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::mirror_handle(handle, mode, opposite_length)
}

/// Port of `findOppositeHandle` (`packages/core/src/vector/bezier.ts:462`).
pub fn find_opposite_handle(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
    segment_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::find_opposite_handle(network, vertex_index, segment_index)
}

/// Port of `findAllHandles` (`packages/core/src/vector/bezier.ts:481`).
pub fn find_all_handles(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::find_all_handles(network, vertex_index)
}

/// Port of `fitCircleArc` (`packages/core/src/vector/centerline.ts:8`).
pub fn fit_circle_arc(pts: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::fit_circle_arc(pts)
}

/// Port of `isClosedThinCrescent` (`packages/core/src/vector/centerline.ts:48`).
pub fn is_closed_thin_crescent(network: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::is_closed_thin_crescent(network)
}

/// Port of `findConnectedComponents` (`packages/core/src/vector/connectivity.ts:8`).
pub fn find_connected_components(network: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::find_connected_components(network)
}

/// Port of `extractSubNetwork` (`packages/core/src/vector/connectivity.ts:52`).
pub fn extract_sub_network(
    network: serde_json::Value,
    vertex_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::extract_sub_network(network, vertex_indices)
}

/// Port of `isOpenVectorNetwork` (`packages/core/src/vector/connectivity.ts:97`).
pub fn is_open_vector_network(network: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::is_open_vector_network(network)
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
    core_vector::eval_cubic(p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y, t)
}

/// Port of `splitCubicAt` (`packages/core/src/vector/curve-math.ts:56`).
pub fn split_cubic_at(
    p0: serde_json::Value,
    cp1: serde_json::Value,
    cp2: serde_json::Value,
    p3: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::split_cubic_at(p0, cp1, cp2, p3, t)
}

/// Port of `segmentToAbsolute` (`packages/core/src/vector/curve-math.ts:104`).
pub fn segment_to_absolute(
    network: serde_json::Value,
    segment_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::segment_to_absolute(network, segment_index)
}

/// Port of `isLineSegment` (`packages/core/src/vector/curve-math.ts:117`).
pub fn is_line_segment(seg: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::is_line_segment(seg)
}

/// Port of `cubicExtrema` (`packages/core/src/vector/curve-math.ts:139`).
pub fn cubic_extrema(
    p0: serde_json::Value,
    p1: serde_json::Value,
    p2: serde_json::Value,
    p3: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::cubic_extrema(p0, p1, p2, p3)
}

/// Port of `computeAccurateBounds` (`packages/core/src/vector/curve-math.ts:168`).
pub fn compute_accurate_bounds(network: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::compute_accurate_bounds(network)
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
    core_vector::nearest_point_on_cubic(px, py, p0, cp1, cp2, p3, coarse_samples)
}

/// Port of `nearestPointOnNetwork` (`packages/core/src/vector/curve-math.ts:292`).
pub fn nearest_point_on_network(
    px: serde_json::Value,
    py: serde_json::Value,
    network: serde_json::Value,
    threshold: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::nearest_point_on_network(px, py, network, threshold)
}

/// Port of `cutAtVertex` (`packages/core/src/vector/edit.ts:54`).
pub fn cut_at_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::cut_at_vertex(network, vertex_index)
}

/// Port of `breakAtVertex` (`packages/core/src/vector/edit.ts:76`).
pub fn break_at_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::break_at_vertex(network, vertex_index)
}

/// Port of `cutSegmentAt` (`packages/core/src/vector/edit.ts:84`).
pub fn cut_segment_at(
    network: serde_json::Value,
    segment_index: serde_json::Value,
    t: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::cut_segment_at(network, segment_index, t)
}

/// Port of `joinEndpoints` (`packages/core/src/vector/edit.ts:124`).
pub fn join_endpoints(
    network: serde_json::Value,
    a: serde_json::Value,
    b: serde_json::Value,
    tolerance: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::join_endpoints(network, a, b, tolerance)
}

/// Port of `straightenSegment` (`packages/core/src/vector/edit.ts:247`).
pub fn straighten_segment(
    network: serde_json::Value,
    segment_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::straighten_segment(network, segment_index)
}

/// Port of `isSmoothVertex` (`packages/core/src/vector/edit.ts:260`).
pub fn is_smooth_vertex(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::is_smooth_vertex(network, vertex_index)
}

/// Port of `toggleVertexSmooth` (`packages/core/src/vector/edit.ts:273`).
pub fn toggle_vertex_smooth(
    network: serde_json::Value,
    vertex_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::toggle_vertex_smooth(network, vertex_index)
}

/// Port of `regenerateFillGeometry` (`packages/core/src/vector/fill-geometry.ts:54`).
pub fn regenerate_fill_geometry(
    network: serde_json::Value,
    existing: serde_json::Value,
    corner_radius: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::regenerate_fill_geometry(network, existing, corner_radius)
}

/// Port of `simplifyFreehand` (`packages/core/src/vector/freehand.ts:45`).
pub fn simplify_freehand(
    points: serde_json::Value,
    tolerance: serde_json::Value,
    closed: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::simplify_freehand(points, tolerance, closed)
}

/// Port of `freehandNetwork` (`packages/core/src/vector/freehand.ts:98`).
pub fn freehand_network(
    controls: serde_json::Value,
    closed: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::freehand_network(controls, closed)
}

/// Port of `vectorHandleId` (`packages/core/src/vector/handle-selection.ts:3`).
pub fn vector_handle_id(
    segment_index: serde_json::Value,
    tangent_field: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::vector_handle_id(segment_index, tangent_field)
}

/// Port of `vectorHandleParts` (`packages/core/src/vector/handle-selection.ts:7`).
pub fn vector_handle_parts(handle_id: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::vector_handle_parts(handle_id)
}

/// Port of `findChainStart` (`packages/core/src/vector/path-helpers.ts:33`).
pub fn find_chain_start(
    chain: serde_json::Value,
    segments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::find_chain_start(chain, segments)
}

/// Port of `buildChains` (`packages/core/src/vector/path-helpers.ts:233`).
pub fn build_chains(segments: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::build_chains(segments)
}

/// Port of `strokeRuns` (`packages/core/src/vector/path-helpers.ts:294`).
pub fn stroke_runs(segments: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::stroke_runs(segments)
}

/// Port of `transformBoxPoints` (`packages/core/src/vector/point-transform.ts:34`).
pub fn transform_box_points(
    network: serde_json::Value,
    vertex_indices: serde_json::Value,
    segment_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::transform_box_points(network, vertex_indices, segment_indices)
}

/// Port of `vectorPointsBox` (`packages/core/src/vector/point-transform.ts:47`).
pub fn vector_points_box(
    vertices: serde_json::Value,
    points: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::vector_points_box(vertices, points)
}

/// Port of `boxCorners` (`packages/core/src/vector/point-transform.ts:67`).
pub fn box_corners(
    r#box: serde_json::Value,
    matrix: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::box_corners(r#box, matrix)
}

/// Port of `rotationAbout` (`packages/core/src/vector/point-transform.ts:175`).
pub fn rotation_about(
    center: serde_json::Value,
    from: serde_json::Value,
    to: serde_json::Value,
    snap_degrees: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::rotation_about(center, from, to, snap_degrees)
}

/// Port of `rotateBoxMatrix` (`packages/core/src/vector/point-transform.ts:184`).
pub fn rotate_box_matrix(
    center: serde_json::Value,
    angle: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::rotate_box_matrix(center, angle)
}

/// Port of `transformVectorPoints` (`packages/core/src/vector/point-transform.ts:86`).
pub fn transform_vector_points(
    network: serde_json::Value,
    points: serde_json::Value,
    matrix: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::transform_vector_points(network, points, matrix)
}

/// Port of `scalesBox` (`packages/core/src/vector/point-transform.ts:131`).
pub fn scales_box(
    r#box: serde_json::Value,
    handle: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::scales_box(r#box, handle)
}

/// Port of `scaleBoxMatrix` (`packages/core/src/vector/point-transform.ts:142`).
pub fn scale_box_matrix(
    r#box: serde_json::Value,
    handle: serde_json::Value,
    offset: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::scale_box_matrix(r#box, handle, offset, options)
}

/// Port of `deleteVectorParts` (`packages/core/src/vector/bezier.ts:364`).
pub fn delete_vector_parts(
    network: serde_json::Value,
    segment_indices: serde_json::Value,
    vertex_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::delete_vector_parts(network, segment_indices, vertex_indices)
}

/// Port of `duplicateVectorParts` (`packages/core/src/vector/edit.ts:181`).
pub fn duplicate_vector_parts(
    network: serde_json::Value,
    vertex_indices: serde_json::Value,
    segment_indices: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::duplicate_vector_parts(network, vertex_indices, segment_indices)
}

/// Port of `rebaseVectorNetwork` (`packages/core/src/vector/rebase.ts:18`).
pub fn rebase_vector_network(
    network: serde_json::Value,
    empty: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::rebase_vector_network(network, empty)
}

/// Port of `regionAtPoint` (`packages/core/src/vector/region-hit.ts:103`).
pub fn region_at_point(
    network: serde_json::Value,
    point: serde_json::Value,
    tolerance: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::region_at_point(network, point, tolerance)
}

/// Port of `regionVertexIndices` (`packages/core/src/vector/region-hit.ts:118`).
pub fn region_vertex_indices(
    network: serde_json::Value,
    region_index: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::region_vertex_indices(network, region_index)
}

/// Port of `regionHatchPeriod` (`packages/core/src/vector/region-hit.ts:135`).
pub fn region_hatch_period(zoom: serde_json::Value) -> Result<serde_json::Value, String> {
    core_vector::region_hatch_period(zoom)
}

/// Port of `remapRegions` (`packages/core/src/vector/regions.ts:3`).
pub fn remap_regions(
    regions: serde_json::Value,
    index_map: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::remap_regions(regions, index_map)
}

/// Port of `reindexRegionLoops` (`packages/core/src/vector/regions.ts:32`).
pub fn reindex_region_loops(
    regions: serde_json::Value,
    old_seg_index: serde_json::Value,
    new_seg_indices: serde_json::Value,
    segments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    core_vector::reindex_region_loops(regions, old_seg_index, new_seg_indices, segments)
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
}
