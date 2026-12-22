//! Release bench for every public `core-vector` function that takes a vector network.
//!
//! Run with `cargo bench --bench vector -- --sizes 100,1000,5000`. Each call receives a fresh
//! `network.clone()`, as the canvas-input callers pass an owned network today. Times are
//! milliseconds per call; `err` means the function returned an error for that shape.

use core_vector as cv;
use serde_json::{Value, json};
use std::time::Instant;

/// A path of `n` points on a circle of radius 100: open (`n - 1` segments) or closed (`n`).
/// Straight segments have zero tangents; curved ones carry circle-approximating tangents.
fn path(n: usize, closed: bool, curved: bool) -> Value {
    let tau = std::f64::consts::TAU;
    let r = 100.0;
    let mut vertices = Vec::with_capacity(n);
    for i in 0..n {
        let a = tau * i as f64 / n as f64;
        vertices.push(json!({ "x": r * a.cos(), "y": r * a.sin() }));
    }
    let count = if closed { n } else { n - 1 };
    let handle = r * tau / (3.0 * n as f64);
    let mut segments = Vec::with_capacity(count);
    for i in 0..count {
        let j = (i + 1) % n;
        let (ts, te) = if curved {
            let ai = tau * i as f64 / n as f64;
            let aj = tau * j as f64 / n as f64;
            (
                json!({ "x": -ai.sin() * handle, "y": ai.cos() * handle }),
                json!({ "x": aj.sin() * handle, "y": -aj.cos() * handle }),
            )
        } else {
            (json!({ "x": 0.0, "y": 0.0 }), json!({ "x": 0.0, "y": 0.0 }))
        };
        segments.push(json!({
            "start": i,
            "end": j,
            "tangentStart": ts,
            "tangentEnd": te,
        }));
    }
    let regions = if closed {
        let loop_indices: Vec<Value> = (0..n).map(|i| json!(i)).collect();
        json!([{ "windingRule": "NONZERO", "loops": [loop_indices] }])
    } else {
        json!([])
    };
    json!({ "vertices": vertices, "segments": segments, "regions": regions })
}

fn all_indices(n: usize) -> Value {
    Value::Array((0..n).map(|i| json!(i)).collect())
}

fn empty_network() -> Value {
    json!({ "vertices": [], "segments": [], "regions": [] })
}

type Case<'a> = (&'a str, Box<dyn Fn(&Value, usize) -> Result<Value, String>>);

fn cases() -> Vec<Case<'static>> {
    vec![
        (
            "bendSegment",
            Box::new(|net, n| {
                cv::bend_segment(
                    net.clone(),
                    json!(n / 2),
                    json!(0.3),
                    json!({ "x": 2.0, "y": 3.0 }),
                    json!({}),
                )
            }),
        ),
        (
            "splitSegmentAt",
            Box::new(|net, n| cv::split_segment_at(net.clone(), json!(n / 2), json!(0.5))),
        ),
        (
            "removeVertex",
            Box::new(|net, _| cv::remove_vertex(net.clone(), json!(1))),
        ),
        (
            "deleteVertex",
            Box::new(|net, _| cv::delete_vertex(net.clone(), json!(1))),
        ),
        (
            "findOppositeHandle",
            Box::new(|net, _| cv::find_opposite_handle(net.clone(), json!(1), json!(0))),
        ),
        (
            "findAllHandles",
            Box::new(|net, _| cv::find_all_handles(net.clone(), json!(1))),
        ),
        (
            "isClosedThinCrescent",
            Box::new(|net, _| cv::is_closed_thin_crescent(net.clone())),
        ),
        (
            "findConnectedComponents",
            Box::new(|net, _| cv::find_connected_components(net.clone())),
        ),
        (
            "extractSubNetwork",
            Box::new(|net, n| cv::extract_sub_network(net.clone(), all_indices(n))),
        ),
        (
            "isOpenVectorNetwork",
            Box::new(|net, _| cv::is_open_vector_network(net.clone())),
        ),
        (
            "segmentToAbsolute",
            Box::new(|net, n| cv::segment_to_absolute(net.clone(), json!(n / 2))),
        ),
        (
            "computeAccurateBounds",
            Box::new(|net, _| cv::compute_accurate_bounds(net.clone())),
        ),
        (
            "nearestPointOnNetwork",
            Box::new(|net, _| {
                cv::nearest_point_on_network(json!(0.0), json!(0.0), net.clone(), json!(1e9))
            }),
        ),
        (
            "nearestPointOnNetworkRef",
            Box::new(|net, _| {
                cv::nearest_point_on_network_ref(&json!(0.0), &json!(0.0), net, &json!(1e9))
            }),
        ),
        (
            "cutAtVertex",
            Box::new(|net, _| cv::cut_at_vertex(net.clone(), json!(1))),
        ),
        (
            "breakAtVertex",
            Box::new(|net, _| cv::break_at_vertex(net.clone(), json!(1))),
        ),
        (
            "cutSegmentAt",
            Box::new(|net, n| cv::cut_segment_at(net.clone(), json!(n / 2), json!(0.5))),
        ),
        (
            "joinEndpoints",
            Box::new(|net, n| cv::join_endpoints(net.clone(), json!(0), json!(n - 1), json!(1e-9))),
        ),
        (
            "straightenSegment",
            Box::new(|net, n| cv::straighten_segment(net.clone(), json!(n / 2))),
        ),
        (
            "isSmoothVertex",
            Box::new(|net, _| cv::is_smooth_vertex(net.clone(), json!(1))),
        ),
        (
            "toggleVertexSmooth",
            Box::new(|net, _| cv::toggle_vertex_smooth(net.clone(), json!(1))),
        ),
        (
            "regenerateFillGeometry",
            Box::new(|net, _| {
                let existing = json!([{ "windingRule": "NONZERO", "commandsBlob": "" }]);
                cv::regenerate_fill_geometry(net.clone(), existing, json!(0.0))
            }),
        ),
        (
            "transformBoxPoints",
            Box::new(|net, n| {
                cv::transform_box_points(net.clone(), all_indices(n), all_indices(n))
            }),
        ),
        (
            "transformVectorPoints",
            Box::new(|net, n| {
                cv::transform_vector_points(
                    net.clone(),
                    all_indices(n),
                    json!([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
                )
            }),
        ),
        (
            "deleteVectorParts",
            Box::new(|net, n| cv::delete_vector_parts(net.clone(), json!([n / 2]), all_indices(n))),
        ),
        (
            "duplicateVectorParts",
            Box::new(|net, _| {
                cv::duplicate_vector_parts(net.clone(), json!([0, 1]), json!([0, 1]))
            }),
        ),
        (
            "rebaseVectorNetwork",
            Box::new(|net, _| cv::rebase_vector_network(net.clone(), empty_network())),
        ),
        (
            "regionAtPoint",
            Box::new(|net, _| {
                cv::region_at_point(net.clone(), json!({ "x": 0.0, "y": 0.0 }), json!(0.25))
            }),
        ),
        (
            "regionAtPointRef",
            Box::new(|net, _| {
                cv::region_at_point_ref(net, &json!({ "x": 0.0, "y": 0.0 }), &json!(0.25))
            }),
        ),
        (
            "regionVertexIndices",
            Box::new(|net, _| cv::region_vertex_indices(net.clone(), json!(0))),
        ),
        (
            "buildChains",
            Box::new(|net, _| cv::build_chains(net.get("segments").cloned().unwrap_or(json!([])))),
        ),
        (
            "strokeRuns",
            Box::new(|net, _| cv::stroke_runs(net.get("segments").cloned().unwrap_or(json!([])))),
        ),
    ]
}

fn measure(f: &dyn Fn(&Value, usize) -> Result<Value, String>, net: &Value, n: usize) -> String {
    let mut reps = 1u32;
    loop {
        let start = Instant::now();
        let mut result = Ok(Value::Null);
        for _ in 0..reps {
            result = f(net, n);
            if result.is_err() {
                break;
            }
        }
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        if let Err(err) = &result {
            let short: String = err.chars().take(40).collect();
            return format!("err({short})");
        }
        let per = elapsed / f64::from(reps);
        if elapsed >= 50.0 || reps >= 64 {
            return format!("{per:.3}");
        }
        reps *= 2;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut sizes = vec![100usize, 1000, 5000];
    let mut filter: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--sizes" {
            i += 1;
            sizes = args[i].split(',').filter_map(|s| s.parse().ok()).collect();
        } else if args[i] == "--only" {
            i += 1;
            filter = Some(args[i].clone());
        }
        i += 1;
    }
    let variants = [
        ("open-straight", false, false),
        ("open-curved", false, true),
        ("closed-straight", true, false),
        ("closed-curved", true, true),
    ];
    for &n in &sizes {
        let nets: Vec<Value> = variants.iter().map(|(_, c, k)| path(n, *c, *k)).collect();
        println!("\n### n = {n} (ms per call)\n");
        println!("| function | open-straight | open-curved | closed-straight | closed-curved |");
        println!("|---|---:|---:|---:|---:|");
        for (name, f) in cases() {
            if let Some(only) = &filter
                && !name.contains(only.as_str())
            {
                continue;
            }
            let mut row = format!("| {name} |");
            for (k, net) in nets.iter().enumerate() {
                let _ = k;
                row.push_str(&format!(" {} |", measure(&*f, net, n)));
            }
            println!("{row}");
        }
    }
}
