//! JS bindings for `packages/core/src/vector/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `bendSegment`.
#[napi(js_name = "bendSegment")]
pub fn bend_segment(
    network: String,
    segment_index: String,
    t: String,
    delta: String,
    options: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let segment_index = crate::js::from_json(&segment_index)?;
        let t = crate::js::from_json(&t)?;
        let delta = crate::js::from_json(&delta)?;
        let options = crate::js::from_json(&options)?;
        let out = port::bend_segment(network, segment_index, t, delta, options)?;
        crate::js::to_json(&out)
    })
}

/// `splitSegmentAt`.
#[napi(js_name = "splitSegmentAt")]
pub fn split_segment_at(network: String, segment_index: String, t: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let segment_index = crate::js::from_json(&segment_index)?;
        let t = crate::js::from_json(&t)?;
        let out = port::split_segment_at(network, segment_index, t)?;
        crate::js::to_json(&out)
    })
}

/// `removeVertex`.
#[napi(js_name = "removeVertex")]
pub fn remove_vertex(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::remove_vertex(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `deleteVertex`.
#[napi(js_name = "deleteVertex")]
pub fn delete_vertex(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::delete_vertex(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `mirrorHandle`.
#[napi(js_name = "mirrorHandle")]
pub fn mirror_handle(
    handle: String,
    mode: String,
    opposite_length: String,
) -> napi::Result<String> {
    run(move || {
        let handle = crate::js::from_json(&handle)?;
        let mode = crate::js::from_json(&mode)?;
        let opposite_length = crate::js::from_json(&opposite_length)?;
        let out = port::mirror_handle(handle, mode, opposite_length)?;
        crate::js::to_json(&out)
    })
}

/// `findOppositeHandle`.
#[napi(js_name = "findOppositeHandle")]
pub fn find_opposite_handle(
    network: String,
    vertex_index: String,
    segment_index: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let segment_index = crate::js::from_json(&segment_index)?;
        let out = port::find_opposite_handle(network, vertex_index, segment_index)?;
        crate::js::to_json(&out)
    })
}

/// `findAllHandles`.
#[napi(js_name = "findAllHandles")]
pub fn find_all_handles(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::find_all_handles(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `fitCircleArc`.
#[napi(js_name = "fitCircleArc")]
pub fn fit_circle_arc(pts: String) -> napi::Result<String> {
    run(move || {
        let pts = crate::js::from_json(&pts)?;
        let out = port::fit_circle_arc(pts)?;
        crate::js::to_json(&out)
    })
}

/// `isClosedThinCrescent`.
#[napi(js_name = "isClosedThinCrescent")]
pub fn is_closed_thin_crescent(network: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::is_closed_thin_crescent(network)?;
        crate::js::to_json(&out)
    })
}

/// `findConnectedComponents`.
#[napi(js_name = "findConnectedComponents")]
pub fn find_connected_components(network: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::find_connected_components(network)?;
        crate::js::to_json(&out)
    })
}

/// `extractSubNetwork`.
#[napi(js_name = "extractSubNetwork")]
pub fn extract_sub_network(network: String, vertex_indices: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_indices = crate::js::from_json(&vertex_indices)?;
        let out = port::extract_sub_network(network, vertex_indices)?;
        crate::js::to_json(&out)
    })
}

/// `isOpenVectorNetwork`.
#[napi(js_name = "isOpenVectorNetwork")]
pub fn is_open_vector_network(network: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::is_open_vector_network(network)?;
        crate::js::to_json(&out)
    })
}

/// `evalCubic`.
#[napi(js_name = "evalCubic")]
pub fn eval_cubic(
    p0x: String,
    p0y: String,
    p1x: String,
    p1y: String,
    p2x: String,
    p2y: String,
    p3x: String,
    p3y: String,
    t: String,
) -> napi::Result<String> {
    run(move || {
        let p0x = crate::js::from_json(&p0x)?;
        let p0y = crate::js::from_json(&p0y)?;
        let p1x = crate::js::from_json(&p1x)?;
        let p1y = crate::js::from_json(&p1y)?;
        let p2x = crate::js::from_json(&p2x)?;
        let p2y = crate::js::from_json(&p2y)?;
        let p3x = crate::js::from_json(&p3x)?;
        let p3y = crate::js::from_json(&p3y)?;
        let t = crate::js::from_json(&t)?;
        let out = port::eval_cubic(p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y, t)?;
        crate::js::to_json(&out)
    })
}

/// `splitCubicAt`.
#[napi(js_name = "splitCubicAt")]
pub fn split_cubic_at(
    p0: String,
    cp1: String,
    cp2: String,
    p3: String,
    t: String,
) -> napi::Result<String> {
    run(move || {
        let p0 = crate::js::from_json(&p0)?;
        let cp1 = crate::js::from_json(&cp1)?;
        let cp2 = crate::js::from_json(&cp2)?;
        let p3 = crate::js::from_json(&p3)?;
        let t = crate::js::from_json(&t)?;
        let out = port::split_cubic_at(p0, cp1, cp2, p3, t)?;
        crate::js::to_json(&out)
    })
}

/// `segmentToAbsolute`.
#[napi(js_name = "segmentToAbsolute")]
pub fn segment_to_absolute(network: String, segment_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let segment_index = crate::js::from_json(&segment_index)?;
        let out = port::segment_to_absolute(network, segment_index)?;
        crate::js::to_json(&out)
    })
}

/// `isLineSegment`.
#[napi(js_name = "isLineSegment")]
pub fn is_line_segment(seg: String) -> napi::Result<String> {
    run(move || {
        let seg = crate::js::from_json(&seg)?;
        let out = port::is_line_segment(seg)?;
        crate::js::to_json(&out)
    })
}

/// `cubicExtrema`.
#[napi(js_name = "cubicExtrema")]
pub fn cubic_extrema(p0: String, p1: String, p2: String, p3: String) -> napi::Result<String> {
    run(move || {
        let p0 = crate::js::from_json(&p0)?;
        let p1 = crate::js::from_json(&p1)?;
        let p2 = crate::js::from_json(&p2)?;
        let p3 = crate::js::from_json(&p3)?;
        let out = port::cubic_extrema(p0, p1, p2, p3)?;
        crate::js::to_json(&out)
    })
}

/// `computeAccurateBounds`.
#[napi(js_name = "computeAccurateBounds")]
pub fn compute_accurate_bounds(network: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::compute_accurate_bounds(network)?;
        crate::js::to_json(&out)
    })
}

/// `nearestPointOnCubic`.
#[napi(js_name = "nearestPointOnCubic")]
pub fn nearest_point_on_cubic(
    px: String,
    py: String,
    p0: String,
    cp1: String,
    cp2: String,
    p3: String,
    coarse_samples: String,
) -> napi::Result<String> {
    run(move || {
        let px = crate::js::from_json(&px)?;
        let py = crate::js::from_json(&py)?;
        let p0 = crate::js::from_json(&p0)?;
        let cp1 = crate::js::from_json(&cp1)?;
        let cp2 = crate::js::from_json(&cp2)?;
        let p3 = crate::js::from_json(&p3)?;
        let coarse_samples = crate::js::from_json(&coarse_samples)?;
        let out = port::nearest_point_on_cubic(px, py, p0, cp1, cp2, p3, coarse_samples)?;
        crate::js::to_json(&out)
    })
}

/// `nearestPointOnNetwork`.
#[napi(js_name = "nearestPointOnNetwork")]
pub fn nearest_point_on_network(
    px: String,
    py: String,
    network: String,
    threshold: String,
) -> napi::Result<String> {
    run(move || {
        let px = crate::js::from_json(&px)?;
        let py = crate::js::from_json(&py)?;
        let network = crate::js::from_json(&network)?;
        let threshold = crate::js::from_json(&threshold)?;
        let out = port::nearest_point_on_network(px, py, network, threshold)?;
        crate::js::to_json(&out)
    })
}

/// `cutAtVertex`.
#[napi(js_name = "cutAtVertex")]
pub fn cut_at_vertex(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::cut_at_vertex(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `breakAtVertex`.
#[napi(js_name = "breakAtVertex")]
pub fn break_at_vertex(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::break_at_vertex(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `cutSegmentAt`.
#[napi(js_name = "cutSegmentAt")]
pub fn cut_segment_at(network: String, segment_index: String, t: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let segment_index = crate::js::from_json(&segment_index)?;
        let t = crate::js::from_json(&t)?;
        let out = port::cut_segment_at(network, segment_index, t)?;
        crate::js::to_json(&out)
    })
}

/// `joinEndpoints`.
#[napi(js_name = "joinEndpoints")]
pub fn join_endpoints(
    network: String,
    a: String,
    b: String,
    tolerance: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let tolerance = crate::js::from_json(&tolerance)?;
        let out = port::join_endpoints(network, a, b, tolerance)?;
        crate::js::to_json(&out)
    })
}

/// `straightenSegment`.
#[napi(js_name = "straightenSegment")]
pub fn straighten_segment(network: String, segment_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let segment_index = crate::js::from_json(&segment_index)?;
        let out = port::straighten_segment(network, segment_index)?;
        crate::js::to_json(&out)
    })
}

/// `isSmoothVertex`.
#[napi(js_name = "isSmoothVertex")]
pub fn is_smooth_vertex(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::is_smooth_vertex(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `toggleVertexSmooth`.
#[napi(js_name = "toggleVertexSmooth")]
pub fn toggle_vertex_smooth(network: String, vertex_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_index = crate::js::from_json(&vertex_index)?;
        let out = port::toggle_vertex_smooth(network, vertex_index)?;
        crate::js::to_json(&out)
    })
}

/// `regenerateFillGeometry`.
#[napi(js_name = "regenerateFillGeometry")]
pub fn regenerate_fill_geometry(
    network: String,
    existing: String,
    corner_radius: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let existing = crate::js::from_json(&existing)?;
        let corner_radius = crate::js::from_json(&corner_radius)?;
        let out = port::regenerate_fill_geometry(network, existing, corner_radius)?;
        crate::js::to_json(&out)
    })
}

/// `simplifyFreehand`.
#[napi(js_name = "simplifyFreehand")]
pub fn simplify_freehand(
    points: String,
    tolerance: String,
    closed: String,
) -> napi::Result<String> {
    run(move || {
        let points = crate::js::from_json(&points)?;
        let tolerance = crate::js::from_json(&tolerance)?;
        let closed = crate::js::from_json(&closed)?;
        let out = port::simplify_freehand(points, tolerance, closed)?;
        crate::js::to_json(&out)
    })
}

/// `freehandNetwork`.
#[napi(js_name = "freehandNetwork")]
pub fn freehand_network(controls: String, closed: String) -> napi::Result<String> {
    run(move || {
        let controls = crate::js::from_json(&controls)?;
        let closed = crate::js::from_json(&closed)?;
        let out = port::freehand_network(controls, closed)?;
        crate::js::to_json(&out)
    })
}

/// `vectorHandleId`.
#[napi(js_name = "vectorHandleId")]
pub fn vector_handle_id(segment_index: String, tangent_field: String) -> napi::Result<String> {
    run(move || {
        let segment_index = crate::js::from_json(&segment_index)?;
        let tangent_field = crate::js::from_json(&tangent_field)?;
        let out = port::vector_handle_id(segment_index, tangent_field)?;
        crate::js::to_json(&out)
    })
}

/// `vectorHandleParts`.
#[napi(js_name = "vectorHandleParts")]
pub fn vector_handle_parts(handle_id: String) -> napi::Result<String> {
    run(move || {
        let handle_id = crate::js::from_json(&handle_id)?;
        let out = port::vector_handle_parts(handle_id)?;
        crate::js::to_json(&out)
    })
}

/// `findChainStart`.
#[napi(js_name = "findChainStart")]
pub fn find_chain_start(chain: String, segments: String) -> napi::Result<String> {
    run(move || {
        let chain = crate::js::from_json(&chain)?;
        let segments = crate::js::from_json(&segments)?;
        let out = port::find_chain_start(chain, segments)?;
        crate::js::to_json(&out)
    })
}

/// `buildChains`.
#[napi(js_name = "buildChains")]
pub fn build_chains(segments: String) -> napi::Result<String> {
    run(move || {
        let segments = crate::js::from_json(&segments)?;
        let out = port::build_chains(segments)?;
        crate::js::to_json(&out)
    })
}

/// `strokeRuns`.
#[napi(js_name = "strokeRuns")]
pub fn stroke_runs(segments: String) -> napi::Result<String> {
    run(move || {
        let segments = crate::js::from_json(&segments)?;
        let out = port::stroke_runs(segments)?;
        crate::js::to_json(&out)
    })
}

/// `transformBoxPoints`.
#[napi(js_name = "transformBoxPoints")]
pub fn transform_box_points(
    network: String,
    vertex_indices: String,
    segment_indices: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_indices = crate::js::from_json(&vertex_indices)?;
        let segment_indices = crate::js::from_json(&segment_indices)?;
        let out = port::transform_box_points(network, vertex_indices, segment_indices)?;
        crate::js::to_json(&out)
    })
}

/// `vectorPointsBox`.
#[napi(js_name = "vectorPointsBox")]
pub fn vector_points_box(vertices: String, points: String) -> napi::Result<String> {
    run(move || {
        let vertices = crate::js::from_json(&vertices)?;
        let points = crate::js::from_json(&points)?;
        let out = port::vector_points_box(vertices, points)?;
        crate::js::to_json(&out)
    })
}

/// `boxCorners`.
#[napi(js_name = "boxCorners")]
pub fn box_corners(r#box: String, matrix: String) -> napi::Result<String> {
    run(move || {
        let r#box = crate::js::from_json(&r#box)?;
        let matrix = crate::js::from_json(&matrix)?;
        let out = port::box_corners(r#box, matrix)?;
        crate::js::to_json(&out)
    })
}

/// `rotationAbout`.
#[napi(js_name = "rotationAbout")]
pub fn rotation_about(
    center: String,
    from: String,
    to: String,
    snap_degrees: String,
) -> napi::Result<String> {
    run(move || {
        let center = crate::js::from_json(&center)?;
        let from = crate::js::from_json(&from)?;
        let to = crate::js::from_json(&to)?;
        let snap_degrees = crate::js::from_json(&snap_degrees)?;
        let out = port::rotation_about(center, from, to, snap_degrees)?;
        crate::js::to_json(&out)
    })
}

/// `rotateBoxMatrix`.
#[napi(js_name = "rotateBoxMatrix")]
pub fn rotate_box_matrix(center: String, angle: String) -> napi::Result<String> {
    run(move || {
        let center = crate::js::from_json(&center)?;
        let angle = crate::js::from_json(&angle)?;
        let out = port::rotate_box_matrix(center, angle)?;
        crate::js::to_json(&out)
    })
}

/// `transformVectorPoints`.
#[napi(js_name = "transformVectorPoints")]
pub fn transform_vector_points(
    network: String,
    points: String,
    matrix: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let points = crate::js::from_json(&points)?;
        let matrix = crate::js::from_json(&matrix)?;
        let out = port::transform_vector_points(network, points, matrix)?;
        crate::js::to_json(&out)
    })
}

/// `scalesBox`.
#[napi(js_name = "scalesBox")]
pub fn scales_box(r#box: String, handle: String) -> napi::Result<String> {
    run(move || {
        let r#box = crate::js::from_json(&r#box)?;
        let handle = crate::js::from_json(&handle)?;
        let out = port::scales_box(r#box, handle)?;
        crate::js::to_json(&out)
    })
}

/// `scaleBoxMatrix`.
#[napi(js_name = "scaleBoxMatrix")]
pub fn scale_box_matrix(
    r#box: String,
    handle: String,
    offset: String,
    options: String,
) -> napi::Result<String> {
    run(move || {
        let r#box = crate::js::from_json(&r#box)?;
        let handle = crate::js::from_json(&handle)?;
        let offset = crate::js::from_json(&offset)?;
        let options = crate::js::from_json(&options)?;
        let out = port::scale_box_matrix(r#box, handle, offset, options)?;
        crate::js::to_json(&out)
    })
}

/// `deleteVectorParts`.
#[napi(js_name = "deleteVectorParts")]
pub fn delete_vector_parts(
    network: String,
    segment_indices: String,
    vertex_indices: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let segment_indices = crate::js::from_json(&segment_indices)?;
        let vertex_indices = crate::js::from_json(&vertex_indices)?;
        let out = port::delete_vector_parts(network, segment_indices, vertex_indices)?;
        crate::js::to_json(&out)
    })
}

/// `duplicateVectorParts`.
#[napi(js_name = "duplicateVectorParts")]
pub fn duplicate_vector_parts(
    network: String,
    vertex_indices: String,
    segment_indices: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let vertex_indices = crate::js::from_json(&vertex_indices)?;
        let segment_indices = crate::js::from_json(&segment_indices)?;
        let out = port::duplicate_vector_parts(network, vertex_indices, segment_indices)?;
        crate::js::to_json(&out)
    })
}

/// `rebaseVectorNetwork`.
#[napi(js_name = "rebaseVectorNetwork")]
pub fn rebase_vector_network(network: String, empty: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let empty = crate::js::from_json(&empty)?;
        let out = port::rebase_vector_network(network, empty)?;
        crate::js::to_json(&out)
    })
}

/// `regionAtPoint`.
#[napi(js_name = "regionAtPoint")]
pub fn region_at_point(network: String, point: String, tolerance: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let point = crate::js::from_json(&point)?;
        let tolerance = crate::js::from_json(&tolerance)?;
        let out = port::region_at_point(network, point, tolerance)?;
        crate::js::to_json(&out)
    })
}

/// `regionVertexIndices`.
#[napi(js_name = "regionVertexIndices")]
pub fn region_vertex_indices(network: String, region_index: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let region_index = crate::js::from_json(&region_index)?;
        let out = port::region_vertex_indices(network, region_index)?;
        crate::js::to_json(&out)
    })
}

/// `regionHatchPeriod`.
#[napi(js_name = "regionHatchPeriod")]
pub fn region_hatch_period(zoom: String) -> napi::Result<String> {
    run(move || {
        let zoom = crate::js::from_json(&zoom)?;
        let out = port::region_hatch_period(zoom)?;
        crate::js::to_json(&out)
    })
}

/// `remapRegions`.
#[napi(js_name = "remapRegions")]
pub fn remap_regions(regions: String, index_map: String) -> napi::Result<String> {
    run(move || {
        let regions = crate::js::from_json(&regions)?;
        let index_map = crate::js::from_json(&index_map)?;
        let out = port::remap_regions(regions, index_map)?;
        crate::js::to_json(&out)
    })
}

/// `reindexRegionLoops`.
#[napi(js_name = "reindexRegionLoops")]
pub fn reindex_region_loops(
    regions: String,
    old_seg_index: String,
    new_seg_indices: String,
    segments: String,
) -> napi::Result<String> {
    run(move || {
        let regions = crate::js::from_json(&regions)?;
        let old_seg_index = crate::js::from_json(&old_seg_index)?;
        let new_seg_indices = crate::js::from_json(&new_seg_indices)?;
        let segments = crate::js::from_json(&segments)?;
        let out = port::reindex_region_loops(regions, old_seg_index, new_seg_indices, segments)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_BEND_SEGMENT_0: wire::Schema = wire::Schema::Dyn;
static S_BEND_SEGMENT_1: wire::Schema = wire::Schema::Dyn;
static S_BEND_SEGMENT_2: wire::Schema = wire::Schema::Dyn;
static S_BEND_SEGMENT_3: wire::Schema = wire::Schema::Dyn;
static S_BEND_SEGMENT_4: wire::Schema = wire::Schema::Dyn;
static S_BEND_SEGMENT_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `bendSegment` over the binary wire.
#[napi(js_name = "bendSegmentWire")]
pub fn bend_segment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_BEND_SEGMENT_0)?;
        let segment_index: serde_json::Value = wire::read_value(r, &S_BEND_SEGMENT_1)?;
        let t: serde_json::Value = wire::read_value(r, &S_BEND_SEGMENT_2)?;
        let delta: serde_json::Value = wire::read_value(r, &S_BEND_SEGMENT_3)?;
        let options: serde_json::Value = wire::read_value(r, &S_BEND_SEGMENT_4)?;
        let out = &port::bend_segment(network, segment_index, t, delta, options)?;
        wire::write_value(w, out, &S_BEND_SEGMENT_OUT)?;
        Ok(())
    })
}

static S_SPLIT_SEGMENT_AT_0: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_SEGMENT_AT_1: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_SEGMENT_AT_2: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_SEGMENT_AT_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "network",
        wire::Schema::Obj(&[
            (
                "vertices",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("x", wire::Schema::Num),
                    ("y", wire::Schema::Num),
                    ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
                    ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
                    ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
                    ("handleMirroring", wire::Schema::Dyn),
                ])),
            ),
            (
                "segments",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("start", wire::Schema::Num),
                    ("end", wire::Schema::Num),
                    ("tangentStart", wire::Schema::Dyn),
                    ("tangentEnd", wire::Schema::Dyn),
                ])),
            ),
            (
                "regions",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("windingRule", wire::Schema::Dyn),
                    ("loops", wire::Schema::List(&wire::Schema::Dyn)),
                ])),
            ),
        ]),
    ),
    ("newVertexIndex", wire::Schema::Num),
]);

/// `splitSegmentAt` over the binary wire.
#[napi(js_name = "splitSegmentAtWire")]
pub fn split_segment_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_SPLIT_SEGMENT_AT_0)?;
        let segment_index: serde_json::Value = wire::read_value(r, &S_SPLIT_SEGMENT_AT_1)?;
        let t: serde_json::Value = wire::read_value(r, &S_SPLIT_SEGMENT_AT_2)?;
        let out = &port::split_segment_at(network, segment_index, t)?;
        wire::write_value(w, out, &S_SPLIT_SEGMENT_AT_OUT)?;
        Ok(())
    })
}

static S_REMOVE_VERTEX_0: wire::Schema = wire::Schema::Dyn;
static S_REMOVE_VERTEX_1: wire::Schema = wire::Schema::Dyn;
static S_REMOVE_VERTEX_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::Dyn),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            ("tangentStart", wire::Schema::Dyn),
            ("tangentEnd", wire::Schema::Dyn),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Dyn),
            ("loops", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
]));

/// `removeVertex` over the binary wire.
#[napi(js_name = "removeVertexWire")]
pub fn remove_vertex_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_REMOVE_VERTEX_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_REMOVE_VERTEX_1)?;
        let out = &port::remove_vertex(network, vertex_index)?;
        wire::write_value(w, out, &S_REMOVE_VERTEX_OUT)?;
        Ok(())
    })
}

static S_DELETE_VERTEX_0: wire::Schema = wire::Schema::Dyn;
static S_DELETE_VERTEX_1: wire::Schema = wire::Schema::Dyn;
static S_DELETE_VERTEX_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::Dyn),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            ("tangentStart", wire::Schema::Dyn),
            ("tangentEnd", wire::Schema::Dyn),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Dyn),
            ("loops", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
]));

/// `deleteVertex` over the binary wire.
#[napi(js_name = "deleteVertexWire")]
pub fn delete_vertex_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_DELETE_VERTEX_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_DELETE_VERTEX_1)?;
        let out = &port::delete_vertex(network, vertex_index)?;
        wire::write_value(w, out, &S_DELETE_VERTEX_OUT)?;
        Ok(())
    })
}

static S_MIRROR_HANDLE_0: wire::Schema = wire::Schema::Dyn;
static S_MIRROR_HANDLE_1: wire::Schema = wire::Schema::Dyn;
static S_MIRROR_HANDLE_2: wire::Schema = wire::Schema::Dyn;
static S_MIRROR_HANDLE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
]));

/// `mirrorHandle` over the binary wire.
#[napi(js_name = "mirrorHandleWire")]
pub fn mirror_handle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handle: serde_json::Value = wire::read_value(r, &S_MIRROR_HANDLE_0)?;
        let mode: serde_json::Value = wire::read_value(r, &S_MIRROR_HANDLE_1)?;
        let opposite_length: serde_json::Value = wire::read_value(r, &S_MIRROR_HANDLE_2)?;
        let out = &port::mirror_handle(handle, mode, opposite_length)?;
        wire::write_value(w, out, &S_MIRROR_HANDLE_OUT)?;
        Ok(())
    })
}

static S_FIND_OPPOSITE_HANDLE_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_OPPOSITE_HANDLE_1: wire::Schema = wire::Schema::Dyn;
static S_FIND_OPPOSITE_HANDLE_2: wire::Schema = wire::Schema::Dyn;
static S_FIND_OPPOSITE_HANDLE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("segmentIndex", wire::Schema::Num),
    ("tangentField", wire::Schema::Str16),
]));

/// `findOppositeHandle` over the binary wire.
#[napi(js_name = "findOppositeHandleWire")]
pub fn find_opposite_handle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_FIND_OPPOSITE_HANDLE_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_FIND_OPPOSITE_HANDLE_1)?;
        let segment_index: serde_json::Value = wire::read_value(r, &S_FIND_OPPOSITE_HANDLE_2)?;
        let out = &port::find_opposite_handle(network, vertex_index, segment_index)?;
        wire::write_value(w, out, &S_FIND_OPPOSITE_HANDLE_OUT)?;
        Ok(())
    })
}

static S_FIND_ALL_HANDLES_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_ALL_HANDLES_1: wire::Schema = wire::Schema::Dyn;
static S_FIND_ALL_HANDLES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("segmentIndex", wire::Schema::Num),
    ("tangentField", wire::Schema::Str16),
    ("neighborIndex", wire::Schema::Num),
]));

/// `findAllHandles` over the binary wire.
#[napi(js_name = "findAllHandlesWire")]
pub fn find_all_handles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_FIND_ALL_HANDLES_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_FIND_ALL_HANDLES_1)?;
        let out = &port::find_all_handles(network, vertex_index)?;
        wire::write_value(w, out, &S_FIND_ALL_HANDLES_OUT)?;
        Ok(())
    })
}

static S_FIT_CIRCLE_ARC_0: wire::Schema = wire::Schema::Dyn;
static S_FIT_CIRCLE_ARC_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("cx", wire::Schema::Num),
    ("cy", wire::Schema::Num),
    ("r", wire::Schema::Num),
    ("startAngleDeg", wire::Schema::Num),
    ("sweepDeg", wire::Schema::Num),
]));

/// `fitCircleArc` over the binary wire.
#[napi(js_name = "fitCircleArcWire")]
pub fn fit_circle_arc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pts: serde_json::Value = wire::read_value(r, &S_FIT_CIRCLE_ARC_0)?;
        let out = &port::fit_circle_arc(pts)?;
        wire::write_value(w, out, &S_FIT_CIRCLE_ARC_OUT)?;
        Ok(())
    })
}

static S_IS_CLOSED_THIN_CRESCENT_0: wire::Schema = wire::Schema::Dyn;
static S_IS_CLOSED_THIN_CRESCENT_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[(
    "ordered",
    wire::Schema::List(&wire::Schema::Num),
)]));

/// `isClosedThinCrescent` over the binary wire.
#[napi(js_name = "isClosedThinCrescentWire")]
pub fn is_closed_thin_crescent_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_IS_CLOSED_THIN_CRESCENT_0)?;
        let out = &port::is_closed_thin_crescent(network)?;
        wire::write_value(w, out, &S_IS_CLOSED_THIN_CRESCENT_OUT)?;
        Ok(())
    })
}

static S_FIND_CONNECTED_COMPONENTS_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_CONNECTED_COMPONENTS_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::List(&wire::Schema::Num));

/// `findConnectedComponents` over the binary wire.
#[napi(js_name = "findConnectedComponentsWire")]
pub fn find_connected_components_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_FIND_CONNECTED_COMPONENTS_0)?;
        let out = &port::find_connected_components(network)?;
        wire::write_value(w, out, &S_FIND_CONNECTED_COMPONENTS_OUT)?;
        Ok(())
    })
}

static S_EXTRACT_SUB_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_SUB_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_SUB_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `extractSubNetwork` over the binary wire.
#[napi(js_name = "extractSubNetworkWire")]
pub fn extract_sub_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_EXTRACT_SUB_NETWORK_0)?;
        let vertex_indices: serde_json::Value = wire::read_value(r, &S_EXTRACT_SUB_NETWORK_1)?;
        let out = &port::extract_sub_network(network, vertex_indices)?;
        wire::write_value(w, out, &S_EXTRACT_SUB_NETWORK_OUT)?;
        Ok(())
    })
}

static S_IS_OPEN_VECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_IS_OPEN_VECTOR_NETWORK_OUT: wire::Schema = wire::Schema::Bool;

/// `isOpenVectorNetwork` over the binary wire.
#[napi(js_name = "isOpenVectorNetworkWire")]
pub fn is_open_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_IS_OPEN_VECTOR_NETWORK_0)?;
        let out = &port::is_open_vector_network(network)?;
        wire::write_value(w, out, &S_IS_OPEN_VECTOR_NETWORK_OUT)?;
        Ok(())
    })
}

static S_EVAL_CUBIC_0: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_1: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_2: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_3: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_4: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_5: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_6: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_7: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_8: wire::Schema = wire::Schema::Dyn;
static S_EVAL_CUBIC_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `evalCubic` over the binary wire.
#[napi(js_name = "evalCubicWire")]
pub fn eval_cubic_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let p0x: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_0)?;
        let p0y: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_1)?;
        let p1x: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_2)?;
        let p1y: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_3)?;
        let p2x: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_4)?;
        let p2y: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_5)?;
        let p3x: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_6)?;
        let p3y: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_7)?;
        let t: serde_json::Value = wire::read_value(r, &S_EVAL_CUBIC_8)?;
        let out = &port::eval_cubic(p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y, t)?;
        wire::write_value(w, out, &S_EVAL_CUBIC_OUT)?;
        Ok(())
    })
}

static S_SPLIT_CUBIC_AT_0: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_CUBIC_AT_1: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_CUBIC_AT_2: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_CUBIC_AT_3: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_CUBIC_AT_4: wire::Schema = wire::Schema::Dyn;
static S_SPLIT_CUBIC_AT_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "left",
        wire::Schema::Obj(&[
            (
                "p0",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
            (
                "cp1",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
            (
                "cp2",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
            (
                "p3",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
        ]),
    ),
    (
        "right",
        wire::Schema::Obj(&[
            (
                "p0",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
            (
                "cp1",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
            (
                "cp2",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
            (
                "p3",
                wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
            ),
        ]),
    ),
]);

/// `splitCubicAt` over the binary wire.
#[napi(js_name = "splitCubicAtWire")]
pub fn split_cubic_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let p0: serde_json::Value = wire::read_value(r, &S_SPLIT_CUBIC_AT_0)?;
        let cp1: serde_json::Value = wire::read_value(r, &S_SPLIT_CUBIC_AT_1)?;
        let cp2: serde_json::Value = wire::read_value(r, &S_SPLIT_CUBIC_AT_2)?;
        let p3: serde_json::Value = wire::read_value(r, &S_SPLIT_CUBIC_AT_3)?;
        let t: serde_json::Value = wire::read_value(r, &S_SPLIT_CUBIC_AT_4)?;
        let out = &port::split_cubic_at(p0, cp1, cp2, p3, t)?;
        wire::write_value(w, out, &S_SPLIT_CUBIC_AT_OUT)?;
        Ok(())
    })
}

static S_SEGMENT_TO_ABSOLUTE_0: wire::Schema = wire::Schema::Dyn;
static S_SEGMENT_TO_ABSOLUTE_1: wire::Schema = wire::Schema::Dyn;
static S_SEGMENT_TO_ABSOLUTE_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "p0",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "cp1",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "cp2",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "p3",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]);

/// `segmentToAbsolute` over the binary wire.
#[napi(js_name = "segmentToAbsoluteWire")]
pub fn segment_to_absolute_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_SEGMENT_TO_ABSOLUTE_0)?;
        let segment_index: serde_json::Value = wire::read_value(r, &S_SEGMENT_TO_ABSOLUTE_1)?;
        let out = &port::segment_to_absolute(network, segment_index)?;
        wire::write_value(w, out, &S_SEGMENT_TO_ABSOLUTE_OUT)?;
        Ok(())
    })
}

static S_IS_LINE_SEGMENT_0: wire::Schema = wire::Schema::Dyn;
static S_IS_LINE_SEGMENT_OUT: wire::Schema = wire::Schema::Bool;

/// `isLineSegment` over the binary wire.
#[napi(js_name = "isLineSegmentWire")]
pub fn is_line_segment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let seg: serde_json::Value = wire::read_value(r, &S_IS_LINE_SEGMENT_0)?;
        let out = &port::is_line_segment(seg)?;
        wire::write_value(w, out, &S_IS_LINE_SEGMENT_OUT)?;
        Ok(())
    })
}

static S_CUBIC_EXTREMA_0: wire::Schema = wire::Schema::Dyn;
static S_CUBIC_EXTREMA_1: wire::Schema = wire::Schema::Dyn;
static S_CUBIC_EXTREMA_2: wire::Schema = wire::Schema::Dyn;
static S_CUBIC_EXTREMA_3: wire::Schema = wire::Schema::Dyn;
static S_CUBIC_EXTREMA_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `cubicExtrema` over the binary wire.
#[napi(js_name = "cubicExtremaWire")]
pub fn cubic_extrema_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let p0: serde_json::Value = wire::read_value(r, &S_CUBIC_EXTREMA_0)?;
        let p1: serde_json::Value = wire::read_value(r, &S_CUBIC_EXTREMA_1)?;
        let p2: serde_json::Value = wire::read_value(r, &S_CUBIC_EXTREMA_2)?;
        let p3: serde_json::Value = wire::read_value(r, &S_CUBIC_EXTREMA_3)?;
        let out = &port::cubic_extrema(p0, p1, p2, p3)?;
        wire::write_value(w, out, &S_CUBIC_EXTREMA_OUT)?;
        Ok(())
    })
}

static S_COMPUTE_ACCURATE_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_COMPUTE_ACCURATE_BOUNDS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]);

/// `computeAccurateBounds` over the binary wire.
#[napi(js_name = "computeAccurateBoundsWire")]
pub fn compute_accurate_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_COMPUTE_ACCURATE_BOUNDS_0)?;
        let out = &port::compute_accurate_bounds(network)?;
        wire::write_value(w, out, &S_COMPUTE_ACCURATE_BOUNDS_OUT)?;
        Ok(())
    })
}

static S_NEAREST_POINT_ON_CUBIC_0: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_1: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_2: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_3: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_4: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_5: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_6: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_CUBIC_OUT: wire::Schema = wire::Schema::Obj(&[
    ("t", wire::Schema::Num),
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("distance", wire::Schema::Num),
]);

/// `nearestPointOnCubic` over the binary wire.
#[napi(js_name = "nearestPointOnCubicWire")]
pub fn nearest_point_on_cubic_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let px: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_0)?;
        let py: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_1)?;
        let p0: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_2)?;
        let cp1: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_3)?;
        let cp2: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_4)?;
        let p3: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_5)?;
        let coarse_samples: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_CUBIC_6)?;
        let out = &port::nearest_point_on_cubic(px, py, p0, cp1, cp2, p3, coarse_samples)?;
        wire::write_value(w, out, &S_NEAREST_POINT_ON_CUBIC_OUT)?;
        Ok(())
    })
}

static S_NEAREST_POINT_ON_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_NETWORK_2: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_NETWORK_3: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_POINT_ON_NETWORK_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[("segmentIndex", wire::Schema::Num)]));

/// `nearestPointOnNetwork` over the binary wire.
#[napi(js_name = "nearestPointOnNetworkWire")]
pub fn nearest_point_on_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let px: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_NETWORK_0)?;
        let py: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_NETWORK_1)?;
        let network: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_NETWORK_2)?;
        let threshold: serde_json::Value = wire::read_value(r, &S_NEAREST_POINT_ON_NETWORK_3)?;
        let out = &port::nearest_point_on_network(px, py, network, threshold)?;
        wire::write_value(w, out, &S_NEAREST_POINT_ON_NETWORK_OUT)?;
        Ok(())
    })
}

static S_CUT_AT_VERTEX_0: wire::Schema = wire::Schema::Dyn;
static S_CUT_AT_VERTEX_1: wire::Schema = wire::Schema::Dyn;
static S_CUT_AT_VERTEX_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "network",
        wire::Schema::Obj(&[
            (
                "vertices",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("x", wire::Schema::Dyn),
                    ("y", wire::Schema::Dyn),
                    ("strokeCap", wire::Schema::Dyn),
                    ("strokeJoin", wire::Schema::Dyn),
                    ("cornerRadius", wire::Schema::Dyn),
                    ("handleMirroring", wire::Schema::Dyn),
                ])),
            ),
            (
                "segments",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("start", wire::Schema::Dyn),
                    ("end", wire::Schema::Dyn),
                    ("tangentStart", wire::Schema::Dyn),
                    ("tangentEnd", wire::Schema::Dyn),
                ])),
            ),
            (
                "regions",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("windingRule", wire::Schema::Dyn),
                    ("loops", wire::Schema::Dyn),
                ])),
            ),
        ]),
    ),
    ("vertexIndices", wire::Schema::List(&wire::Schema::Num)),
]);

/// `cutAtVertex` over the binary wire.
#[napi(js_name = "cutAtVertexWire")]
pub fn cut_at_vertex_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_CUT_AT_VERTEX_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_CUT_AT_VERTEX_1)?;
        let out = &port::cut_at_vertex(network, vertex_index)?;
        wire::write_value(w, out, &S_CUT_AT_VERTEX_OUT)?;
        Ok(())
    })
}

static S_BREAK_AT_VERTEX_0: wire::Schema = wire::Schema::Dyn;
static S_BREAK_AT_VERTEX_1: wire::Schema = wire::Schema::Dyn;
static S_BREAK_AT_VERTEX_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `breakAtVertex` over the binary wire.
#[napi(js_name = "breakAtVertexWire")]
pub fn break_at_vertex_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_BREAK_AT_VERTEX_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_BREAK_AT_VERTEX_1)?;
        let out = &port::break_at_vertex(network, vertex_index)?;
        wire::write_value(w, out, &S_BREAK_AT_VERTEX_OUT)?;
        Ok(())
    })
}

static S_CUT_SEGMENT_AT_0: wire::Schema = wire::Schema::Dyn;
static S_CUT_SEGMENT_AT_1: wire::Schema = wire::Schema::Dyn;
static S_CUT_SEGMENT_AT_2: wire::Schema = wire::Schema::Dyn;
static S_CUT_SEGMENT_AT_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "network",
        wire::Schema::Obj(&[
            (
                "vertices",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("x", wire::Schema::Dyn),
                    ("y", wire::Schema::Dyn),
                    ("strokeCap", wire::Schema::Dyn),
                    ("strokeJoin", wire::Schema::Dyn),
                    ("cornerRadius", wire::Schema::Dyn),
                    ("handleMirroring", wire::Schema::Dyn),
                ])),
            ),
            (
                "segments",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("start", wire::Schema::Dyn),
                    ("end", wire::Schema::Dyn),
                    ("tangentStart", wire::Schema::Dyn),
                    ("tangentEnd", wire::Schema::Dyn),
                ])),
            ),
            (
                "regions",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("windingRule", wire::Schema::Dyn),
                    ("loops", wire::Schema::Dyn),
                ])),
            ),
        ]),
    ),
    ("vertexIndices", wire::Schema::List(&wire::Schema::Num)),
]);

/// `cutSegmentAt` over the binary wire.
#[napi(js_name = "cutSegmentAtWire")]
pub fn cut_segment_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_CUT_SEGMENT_AT_0)?;
        let segment_index: serde_json::Value = wire::read_value(r, &S_CUT_SEGMENT_AT_1)?;
        let t: serde_json::Value = wire::read_value(r, &S_CUT_SEGMENT_AT_2)?;
        let out = &port::cut_segment_at(network, segment_index, t)?;
        wire::write_value(w, out, &S_CUT_SEGMENT_AT_OUT)?;
        Ok(())
    })
}

static S_JOIN_ENDPOINTS_0: wire::Schema = wire::Schema::Dyn;
static S_JOIN_ENDPOINTS_1: wire::Schema = wire::Schema::Dyn;
static S_JOIN_ENDPOINTS_2: wire::Schema = wire::Schema::Dyn;
static S_JOIN_ENDPOINTS_3: wire::Schema = wire::Schema::Dyn;
static S_JOIN_ENDPOINTS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "network",
        wire::Schema::Obj(&[
            ("vertices", wire::Schema::List(&wire::Schema::Dyn)),
            ("segments", wire::Schema::List(&wire::Schema::Dyn)),
            ("regions", wire::Schema::List(&wire::Schema::Dyn)),
        ]),
    ),
    ("vertexIndices", wire::Schema::List(&wire::Schema::Num)),
]));

/// `joinEndpoints` over the binary wire.
#[napi(js_name = "joinEndpointsWire")]
pub fn join_endpoints_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_JOIN_ENDPOINTS_0)?;
        let a: serde_json::Value = wire::read_value(r, &S_JOIN_ENDPOINTS_1)?;
        let b: serde_json::Value = wire::read_value(r, &S_JOIN_ENDPOINTS_2)?;
        let tolerance: serde_json::Value = wire::read_value(r, &S_JOIN_ENDPOINTS_3)?;
        let out = &port::join_endpoints(network, a, b, tolerance)?;
        wire::write_value(w, out, &S_JOIN_ENDPOINTS_OUT)?;
        Ok(())
    })
}

static S_STRAIGHTEN_SEGMENT_0: wire::Schema = wire::Schema::Dyn;
static S_STRAIGHTEN_SEGMENT_1: wire::Schema = wire::Schema::Dyn;
static S_STRAIGHTEN_SEGMENT_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `straightenSegment` over the binary wire.
#[napi(js_name = "straightenSegmentWire")]
pub fn straighten_segment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_STRAIGHTEN_SEGMENT_0)?;
        let segment_index: serde_json::Value = wire::read_value(r, &S_STRAIGHTEN_SEGMENT_1)?;
        let out = &port::straighten_segment(network, segment_index)?;
        wire::write_value(w, out, &S_STRAIGHTEN_SEGMENT_OUT)?;
        Ok(())
    })
}

static S_IS_SMOOTH_VERTEX_0: wire::Schema = wire::Schema::Dyn;
static S_IS_SMOOTH_VERTEX_1: wire::Schema = wire::Schema::Dyn;
static S_IS_SMOOTH_VERTEX_OUT: wire::Schema = wire::Schema::Bool;

/// `isSmoothVertex` over the binary wire.
#[napi(js_name = "isSmoothVertexWire")]
pub fn is_smooth_vertex_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_IS_SMOOTH_VERTEX_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_IS_SMOOTH_VERTEX_1)?;
        let out = &port::is_smooth_vertex(network, vertex_index)?;
        wire::write_value(w, out, &S_IS_SMOOTH_VERTEX_OUT)?;
        Ok(())
    })
}

static S_TOGGLE_VERTEX_SMOOTH_0: wire::Schema = wire::Schema::Dyn;
static S_TOGGLE_VERTEX_SMOOTH_1: wire::Schema = wire::Schema::Dyn;
static S_TOGGLE_VERTEX_SMOOTH_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `toggleVertexSmooth` over the binary wire.
#[napi(js_name = "toggleVertexSmoothWire")]
pub fn toggle_vertex_smooth_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_TOGGLE_VERTEX_SMOOTH_0)?;
        let vertex_index: serde_json::Value = wire::read_value(r, &S_TOGGLE_VERTEX_SMOOTH_1)?;
        let out = &port::toggle_vertex_smooth(network, vertex_index)?;
        wire::write_value(w, out, &S_TOGGLE_VERTEX_SMOOTH_OUT)?;
        Ok(())
    })
}

static S_REGENERATE_FILL_GEOMETRY_0: wire::Schema = wire::Schema::Dyn;
static S_REGENERATE_FILL_GEOMETRY_1: wire::Schema = wire::Schema::Dyn;
static S_REGENERATE_FILL_GEOMETRY_2: wire::Schema = wire::Schema::Dyn;
static S_REGENERATE_FILL_GEOMETRY_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("windingRule", wire::Schema::Str16),
    ("commandsBlob", wire::Schema::Dyn),
    (
        "fills",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("type", wire::Schema::Dyn),
            ("color", wire::Schema::Dyn),
            ("opacity", wire::Schema::Num),
            ("visible", wire::Schema::Bool),
            ("blendMode", wire::Schema::Dyn),
            (
                "gradientStops",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
            ("gradientTransform", wire::Schema::Dyn),
            ("meshColumns", wire::Schema::OptJs(&wire::Schema::Num)),
            ("meshRows", wire::Schema::OptJs(&wire::Schema::Num)),
            (
                "meshPoints",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
            ("imageHash", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("imageScaleMode", wire::Schema::Dyn),
            ("imageTransform", wire::Schema::Dyn),
            ("imageRotation", wire::Schema::OptJs(&wire::Schema::Num)),
            ("filters", wire::Schema::Dyn),
            ("sourceNodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("scale", wire::Schema::OptJs(&wire::Schema::Num)),
            ("spacing", wire::Schema::OptJs(&wire::Schema::Num)),
            ("patternSpacing", wire::Schema::Dyn),
            ("patternTileType", wire::Schema::Dyn),
            ("verticalAlignment", wire::Schema::Dyn),
            ("horizontalAlignment", wire::Schema::Dyn),
            ("noiseType", wire::Schema::Dyn),
            ("density", wire::Schema::OptJs(&wire::Schema::Num)),
            ("noiseSize", wire::Schema::Dyn),
            ("customEffectId", wire::Schema::OptJs(&wire::Schema::Str16)),
        ]))),
    ),
    ("fillStyleId", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `regenerateFillGeometry` over the binary wire.
#[napi(js_name = "regenerateFillGeometryWire")]
pub fn regenerate_fill_geometry_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_REGENERATE_FILL_GEOMETRY_0)?;
        let existing: serde_json::Value = wire::read_value(r, &S_REGENERATE_FILL_GEOMETRY_1)?;
        let corner_radius: serde_json::Value = wire::read_value(r, &S_REGENERATE_FILL_GEOMETRY_2)?;
        let out = &port::regenerate_fill_geometry(network, existing, corner_radius)?;
        wire::write_value(w, out, &S_REGENERATE_FILL_GEOMETRY_OUT)?;
        Ok(())
    })
}

static S_SIMPLIFY_FREEHAND_0: wire::Schema = wire::Schema::Dyn;
static S_SIMPLIFY_FREEHAND_1: wire::Schema = wire::Schema::Dyn;
static S_SIMPLIFY_FREEHAND_2: wire::Schema = wire::Schema::Dyn;
static S_SIMPLIFY_FREEHAND_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
]));

/// `simplifyFreehand` over the binary wire.
#[napi(js_name = "simplifyFreehandWire")]
pub fn simplify_freehand_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let points: serde_json::Value = wire::read_value(r, &S_SIMPLIFY_FREEHAND_0)?;
        let tolerance: serde_json::Value = wire::read_value(r, &S_SIMPLIFY_FREEHAND_1)?;
        let closed: serde_json::Value = wire::read_value(r, &S_SIMPLIFY_FREEHAND_2)?;
        let out = &port::simplify_freehand(points, tolerance, closed)?;
        wire::write_value(w, out, &S_SIMPLIFY_FREEHAND_OUT)?;
        Ok(())
    })
}

static S_FREEHAND_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_FREEHAND_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_FREEHAND_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `freehandNetwork` over the binary wire.
#[napi(js_name = "freehandNetworkWire")]
pub fn freehand_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let controls: serde_json::Value = wire::read_value(r, &S_FREEHAND_NETWORK_0)?;
        let closed: serde_json::Value = wire::read_value(r, &S_FREEHAND_NETWORK_1)?;
        let out = &port::freehand_network(controls, closed)?;
        wire::write_value(w, out, &S_FREEHAND_NETWORK_OUT)?;
        Ok(())
    })
}

static S_VECTOR_HANDLE_ID_0: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_HANDLE_ID_1: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_HANDLE_ID_OUT: wire::Schema = wire::Schema::Num;

/// `vectorHandleId` over the binary wire.
#[napi(js_name = "vectorHandleIdWire")]
pub fn vector_handle_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let segment_index: serde_json::Value = wire::read_value(r, &S_VECTOR_HANDLE_ID_0)?;
        let tangent_field: serde_json::Value = wire::read_value(r, &S_VECTOR_HANDLE_ID_1)?;
        let out = &port::vector_handle_id(segment_index, tangent_field)?;
        wire::write_value(w, out, &S_VECTOR_HANDLE_ID_OUT)?;
        Ok(())
    })
}

static S_VECTOR_HANDLE_PARTS_0: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_HANDLE_PARTS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("segmentIndex", wire::Schema::Num),
    ("tangentField", wire::Schema::Str16),
]));

/// `vectorHandleParts` over the binary wire.
#[napi(js_name = "vectorHandlePartsWire")]
pub fn vector_handle_parts_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handle_id: serde_json::Value = wire::read_value(r, &S_VECTOR_HANDLE_PARTS_0)?;
        let out = &port::vector_handle_parts(handle_id)?;
        wire::write_value(w, out, &S_VECTOR_HANDLE_PARTS_OUT)?;
        Ok(())
    })
}

static S_FIND_CHAIN_START_0: wire::Schema = wire::Schema::Dyn;
static S_FIND_CHAIN_START_1: wire::Schema = wire::Schema::Dyn;
static S_FIND_CHAIN_START_OUT: wire::Schema = wire::Schema::Num;

/// `findChainStart` over the binary wire.
#[napi(js_name = "findChainStartWire")]
pub fn find_chain_start_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let chain: serde_json::Value = wire::read_value(r, &S_FIND_CHAIN_START_0)?;
        let segments: serde_json::Value = wire::read_value(r, &S_FIND_CHAIN_START_1)?;
        let out = &port::find_chain_start(chain, segments)?;
        wire::write_value(w, out, &S_FIND_CHAIN_START_OUT)?;
        Ok(())
    })
}

static S_BUILD_CHAINS_0: wire::Schema = wire::Schema::Dyn;
static S_BUILD_CHAINS_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::List(&wire::Schema::Num));

/// `buildChains` over the binary wire.
#[napi(js_name = "buildChainsWire")]
pub fn build_chains_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let segments: serde_json::Value = wire::read_value(r, &S_BUILD_CHAINS_0)?;
        let out = &port::build_chains(segments)?;
        wire::write_value(w, out, &S_BUILD_CHAINS_OUT)?;
        Ok(())
    })
}

static S_STROKE_RUNS_0: wire::Schema = wire::Schema::Dyn;
static S_STROKE_RUNS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("start", wire::Schema::Num),
    ("segments", wire::Schema::List(&wire::Schema::Num)),
    ("closed", wire::Schema::Bool),
]));

/// `strokeRuns` over the binary wire.
#[napi(js_name = "strokeRunsWire")]
pub fn stroke_runs_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let segments: serde_json::Value = wire::read_value(r, &S_STROKE_RUNS_0)?;
        let out = &port::stroke_runs(segments)?;
        wire::write_value(w, out, &S_STROKE_RUNS_OUT)?;
        Ok(())
    })
}

static S_TRANSFORM_BOX_POINTS_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_BOX_POINTS_1: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_BOX_POINTS_2: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_BOX_POINTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `transformBoxPoints` over the binary wire.
#[napi(js_name = "transformBoxPointsWire")]
pub fn transform_box_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_TRANSFORM_BOX_POINTS_0)?;
        let vertex_indices: serde_json::Value = wire::read_value(r, &S_TRANSFORM_BOX_POINTS_1)?;
        let segment_indices: serde_json::Value = wire::read_value(r, &S_TRANSFORM_BOX_POINTS_2)?;
        let out = &port::transform_box_points(network, vertex_indices, segment_indices)?;
        wire::write_value(w, out, &S_TRANSFORM_BOX_POINTS_OUT)?;
        Ok(())
    })
}

static S_VECTOR_POINTS_BOX_0: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_POINTS_BOX_1: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_POINTS_BOX_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]));

/// `vectorPointsBox` over the binary wire.
#[napi(js_name = "vectorPointsBoxWire")]
pub fn vector_points_box_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let vertices: serde_json::Value = wire::read_value(r, &S_VECTOR_POINTS_BOX_0)?;
        let points: serde_json::Value = wire::read_value(r, &S_VECTOR_POINTS_BOX_1)?;
        let out = &port::vector_points_box(vertices, points)?;
        wire::write_value(w, out, &S_VECTOR_POINTS_BOX_OUT)?;
        Ok(())
    })
}

static S_BOX_CORNERS_0: wire::Schema = wire::Schema::Dyn;
static S_BOX_CORNERS_1: wire::Schema = wire::Schema::Dyn;
static S_BOX_CORNERS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
]));

/// `boxCorners` over the binary wire.
#[napi(js_name = "boxCornersWire")]
pub fn box_corners_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#box: serde_json::Value = wire::read_value(r, &S_BOX_CORNERS_0)?;
        let matrix: serde_json::Value = wire::read_value(r, &S_BOX_CORNERS_1)?;
        let out = &port::box_corners(r#box, matrix)?;
        wire::write_value(w, out, &S_BOX_CORNERS_OUT)?;
        Ok(())
    })
}

static S_ROTATION_ABOUT_0: wire::Schema = wire::Schema::Dyn;
static S_ROTATION_ABOUT_1: wire::Schema = wire::Schema::Dyn;
static S_ROTATION_ABOUT_2: wire::Schema = wire::Schema::Dyn;
static S_ROTATION_ABOUT_3: wire::Schema = wire::Schema::Dyn;
static S_ROTATION_ABOUT_OUT: wire::Schema = wire::Schema::Num;

/// `rotationAbout` over the binary wire.
#[napi(js_name = "rotationAboutWire")]
pub fn rotation_about_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let center: serde_json::Value = wire::read_value(r, &S_ROTATION_ABOUT_0)?;
        let from: serde_json::Value = wire::read_value(r, &S_ROTATION_ABOUT_1)?;
        let to: serde_json::Value = wire::read_value(r, &S_ROTATION_ABOUT_2)?;
        let snap_degrees: serde_json::Value = wire::read_value(r, &S_ROTATION_ABOUT_3)?;
        let out = &port::rotation_about(center, from, to, snap_degrees)?;
        wire::write_value(w, out, &S_ROTATION_ABOUT_OUT)?;
        Ok(())
    })
}

static S_ROTATE_BOX_MATRIX_0: wire::Schema = wire::Schema::Dyn;
static S_ROTATE_BOX_MATRIX_1: wire::Schema = wire::Schema::Dyn;
static S_ROTATE_BOX_MATRIX_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `rotateBoxMatrix` over the binary wire.
#[napi(js_name = "rotateBoxMatrixWire")]
pub fn rotate_box_matrix_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let center: serde_json::Value = wire::read_value(r, &S_ROTATE_BOX_MATRIX_0)?;
        let angle: serde_json::Value = wire::read_value(r, &S_ROTATE_BOX_MATRIX_1)?;
        let out = &port::rotate_box_matrix(center, angle)?;
        wire::write_value(w, out, &S_ROTATE_BOX_MATRIX_OUT)?;
        Ok(())
    })
}

static S_TRANSFORM_VECTOR_POINTS_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_VECTOR_POINTS_1: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_VECTOR_POINTS_2: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_VECTOR_POINTS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `transformVectorPoints` over the binary wire.
#[napi(js_name = "transformVectorPointsWire")]
pub fn transform_vector_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_TRANSFORM_VECTOR_POINTS_0)?;
        let points: serde_json::Value = wire::read_value(r, &S_TRANSFORM_VECTOR_POINTS_1)?;
        let matrix: serde_json::Value = wire::read_value(r, &S_TRANSFORM_VECTOR_POINTS_2)?;
        let out = &port::transform_vector_points(network, points, matrix)?;
        wire::write_value(w, out, &S_TRANSFORM_VECTOR_POINTS_OUT)?;
        Ok(())
    })
}

static S_SCALES_BOX_0: wire::Schema = wire::Schema::Dyn;
static S_SCALES_BOX_1: wire::Schema = wire::Schema::Dyn;
static S_SCALES_BOX_OUT: wire::Schema = wire::Schema::Bool;

/// `scalesBox` over the binary wire.
#[napi(js_name = "scalesBoxWire")]
pub fn scales_box_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#box: serde_json::Value = wire::read_value(r, &S_SCALES_BOX_0)?;
        let handle: serde_json::Value = wire::read_value(r, &S_SCALES_BOX_1)?;
        let out = &port::scales_box(r#box, handle)?;
        wire::write_value(w, out, &S_SCALES_BOX_OUT)?;
        Ok(())
    })
}

static S_SCALE_BOX_MATRIX_0: wire::Schema = wire::Schema::Dyn;
static S_SCALE_BOX_MATRIX_1: wire::Schema = wire::Schema::Dyn;
static S_SCALE_BOX_MATRIX_2: wire::Schema = wire::Schema::Dyn;
static S_SCALE_BOX_MATRIX_3: wire::Schema = wire::Schema::Dyn;
static S_SCALE_BOX_MATRIX_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `scaleBoxMatrix` over the binary wire.
#[napi(js_name = "scaleBoxMatrixWire")]
pub fn scale_box_matrix_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#box: serde_json::Value = wire::read_value(r, &S_SCALE_BOX_MATRIX_0)?;
        let handle: serde_json::Value = wire::read_value(r, &S_SCALE_BOX_MATRIX_1)?;
        let offset: serde_json::Value = wire::read_value(r, &S_SCALE_BOX_MATRIX_2)?;
        let options: serde_json::Value = wire::read_value(r, &S_SCALE_BOX_MATRIX_3)?;
        let out = &port::scale_box_matrix(r#box, handle, offset, options)?;
        wire::write_value(w, out, &S_SCALE_BOX_MATRIX_OUT)?;
        Ok(())
    })
}

static S_DELETE_VECTOR_PARTS_0: wire::Schema = wire::Schema::Dyn;
static S_DELETE_VECTOR_PARTS_1: wire::Schema = wire::Schema::Dyn;
static S_DELETE_VECTOR_PARTS_2: wire::Schema = wire::Schema::Dyn;
static S_DELETE_VECTOR_PARTS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `deleteVectorParts` over the binary wire.
#[napi(js_name = "deleteVectorPartsWire")]
pub fn delete_vector_parts_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_DELETE_VECTOR_PARTS_0)?;
        let segment_indices: serde_json::Value = wire::read_value(r, &S_DELETE_VECTOR_PARTS_1)?;
        let vertex_indices: serde_json::Value = wire::read_value(r, &S_DELETE_VECTOR_PARTS_2)?;
        let out = &port::delete_vector_parts(network, segment_indices, vertex_indices)?;
        wire::write_value(w, out, &S_DELETE_VECTOR_PARTS_OUT)?;
        Ok(())
    })
}

static S_DUPLICATE_VECTOR_PARTS_0: wire::Schema = wire::Schema::Dyn;
static S_DUPLICATE_VECTOR_PARTS_1: wire::Schema = wire::Schema::Dyn;
static S_DUPLICATE_VECTOR_PARTS_2: wire::Schema = wire::Schema::Dyn;
static S_DUPLICATE_VECTOR_PARTS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "network",
        wire::Schema::Obj(&[
            (
                "vertices",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("x", wire::Schema::Dyn),
                    ("y", wire::Schema::Dyn),
                    ("strokeCap", wire::Schema::Dyn),
                    ("strokeJoin", wire::Schema::Dyn),
                    ("cornerRadius", wire::Schema::Dyn),
                    ("handleMirroring", wire::Schema::Dyn),
                ])),
            ),
            (
                "segments",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("start", wire::Schema::Dyn),
                    ("end", wire::Schema::Dyn),
                    ("tangentStart", wire::Schema::Dyn),
                    ("tangentEnd", wire::Schema::Dyn),
                ])),
            ),
            (
                "regions",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("windingRule", wire::Schema::Dyn),
                    ("loops", wire::Schema::Dyn),
                ])),
            ),
        ]),
    ),
    ("vertices", wire::Schema::Dyn),
    ("segments", wire::Schema::Dyn),
    ("regions", wire::Schema::Dyn),
]);

/// `duplicateVectorParts` over the binary wire.
#[napi(js_name = "duplicateVectorPartsWire")]
pub fn duplicate_vector_parts_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_DUPLICATE_VECTOR_PARTS_0)?;
        let vertex_indices: serde_json::Value = wire::read_value(r, &S_DUPLICATE_VECTOR_PARTS_1)?;
        let segment_indices: serde_json::Value = wire::read_value(r, &S_DUPLICATE_VECTOR_PARTS_2)?;
        let out = &port::duplicate_vector_parts(network, vertex_indices, segment_indices)?;
        wire::write_value(w, out, &S_DUPLICATE_VECTOR_PARTS_OUT)?;
        Ok(())
    })
}

static S_REBASE_VECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_REBASE_VECTOR_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_REBASE_VECTOR_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
    (
        "vectorNetwork",
        wire::Schema::Obj(&[
            (
                "vertices",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("x", wire::Schema::Dyn),
                    ("y", wire::Schema::Dyn),
                    ("strokeCap", wire::Schema::Dyn),
                    ("strokeJoin", wire::Schema::Dyn),
                    ("cornerRadius", wire::Schema::Dyn),
                    ("handleMirroring", wire::Schema::Dyn),
                ])),
            ),
            (
                "segments",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("start", wire::Schema::Dyn),
                    ("end", wire::Schema::Dyn),
                    ("tangentStart", wire::Schema::Dyn),
                    ("tangentEnd", wire::Schema::Dyn),
                ])),
            ),
            (
                "regions",
                wire::Schema::List(&wire::Schema::Obj(&[
                    ("windingRule", wire::Schema::Dyn),
                    ("loops", wire::Schema::Dyn),
                ])),
            ),
        ]),
    ),
]);

/// `rebaseVectorNetwork` over the binary wire.
#[napi(js_name = "rebaseVectorNetworkWire")]
pub fn rebase_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_REBASE_VECTOR_NETWORK_0)?;
        let empty: serde_json::Value = wire::read_value(r, &S_REBASE_VECTOR_NETWORK_1)?;
        let out = &port::rebase_vector_network(network, empty)?;
        wire::write_value(w, out, &S_REBASE_VECTOR_NETWORK_OUT)?;
        Ok(())
    })
}

static S_REGION_AT_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_REGION_AT_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_REGION_AT_POINT_2: wire::Schema = wire::Schema::Dyn;
static S_REGION_AT_POINT_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `regionAtPoint` over the binary wire.
#[napi(js_name = "regionAtPointWire")]
pub fn region_at_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_REGION_AT_POINT_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_REGION_AT_POINT_1)?;
        let tolerance: serde_json::Value = wire::read_value(r, &S_REGION_AT_POINT_2)?;
        let out = &port::region_at_point(network, point, tolerance)?;
        wire::write_value(w, out, &S_REGION_AT_POINT_OUT)?;
        Ok(())
    })
}

static S_REGION_VERTEX_INDICES_0: wire::Schema = wire::Schema::Dyn;
static S_REGION_VERTEX_INDICES_1: wire::Schema = wire::Schema::Dyn;
static S_REGION_VERTEX_INDICES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `regionVertexIndices` over the binary wire.
#[napi(js_name = "regionVertexIndicesWire")]
pub fn region_vertex_indices_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_REGION_VERTEX_INDICES_0)?;
        let region_index: serde_json::Value = wire::read_value(r, &S_REGION_VERTEX_INDICES_1)?;
        let out = &port::region_vertex_indices(network, region_index)?;
        wire::write_value(w, out, &S_REGION_VERTEX_INDICES_OUT)?;
        Ok(())
    })
}

static S_REGION_HATCH_PERIOD_0: wire::Schema = wire::Schema::Dyn;
static S_REGION_HATCH_PERIOD_OUT: wire::Schema = wire::Schema::Num;

/// `regionHatchPeriod` over the binary wire.
#[napi(js_name = "regionHatchPeriodWire")]
pub fn region_hatch_period_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let zoom: serde_json::Value = wire::read_value(r, &S_REGION_HATCH_PERIOD_0)?;
        let out = &port::region_hatch_period(zoom)?;
        wire::write_value(w, out, &S_REGION_HATCH_PERIOD_OUT)?;
        Ok(())
    })
}

static S_REMAP_REGIONS_0: wire::Schema = wire::Schema::Dyn;
static S_REMAP_REGIONS_1: wire::Schema = wire::Schema::Dyn;
static S_REMAP_REGIONS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("windingRule", wire::Schema::Str16),
    (
        "loops",
        wire::Schema::List(&wire::Schema::List(&wire::Schema::Num)),
    ),
]));

/// `remapRegions` over the binary wire.
#[napi(js_name = "remapRegionsWire")]
pub fn remap_regions_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let regions: serde_json::Value = wire::read_value(r, &S_REMAP_REGIONS_0)?;
        let index_map: serde_json::Value = wire::read_value(r, &S_REMAP_REGIONS_1)?;
        let out = &port::remap_regions(regions, index_map)?;
        wire::write_value(w, out, &S_REMAP_REGIONS_OUT)?;
        Ok(())
    })
}

static S_REINDEX_REGION_LOOPS_0: wire::Schema = wire::Schema::Dyn;
static S_REINDEX_REGION_LOOPS_1: wire::Schema = wire::Schema::Dyn;
static S_REINDEX_REGION_LOOPS_2: wire::Schema = wire::Schema::Dyn;
static S_REINDEX_REGION_LOOPS_3: wire::Schema = wire::Schema::Dyn;
static S_REINDEX_REGION_LOOPS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("windingRule", wire::Schema::Str16),
    (
        "loops",
        wire::Schema::List(&wire::Schema::List(&wire::Schema::Num)),
    ),
]));

/// `reindexRegionLoops` over the binary wire.
#[napi(js_name = "reindexRegionLoopsWire")]
pub fn reindex_region_loops_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let regions: serde_json::Value = wire::read_value(r, &S_REINDEX_REGION_LOOPS_0)?;
        let old_seg_index: serde_json::Value = wire::read_value(r, &S_REINDEX_REGION_LOOPS_1)?;
        let new_seg_indices: serde_json::Value = wire::read_value(r, &S_REINDEX_REGION_LOOPS_2)?;
        let segments: serde_json::Value = wire::read_value(r, &S_REINDEX_REGION_LOOPS_3)?;
        let out = &port::reindex_region_loops(regions, old_seg_index, new_seg_indices, segments)?;
        wire::write_value(w, out, &S_REINDEX_REGION_LOOPS_OUT)?;
        Ok(())
    })
}
