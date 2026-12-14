//! Replays the path-op recording `rust/parity/path-ops/capture.ts` against `core-skia-paths`
//! through the engine's own `PathBackend` host (`backend.rs`): the same graphs, the same
//! operations, the same canonical node text and SVG path data. TEXT layers are answered by the
//! renderer's font host, whose glyph outlines the host supplies.
//!
//!     path-ops-parity <cases.jsonl>
//!
//! Every case prints `match`, or the fields that differ; the exit code is 0 only when all match.

mod backend;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use backend::Host;
use core_editor::paths::PathBackend;
use core_skia_paths::to_svg;
use pairdraw_renderer::boolean::make_boolean_operation_path;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, NodePatch, SceneNode, decode_node_patch, encode_node_patch};

/// Creates nodes in the order the case lists them, with the ids the recording uses.
fn graph() -> Result<Graph, String> {
    let counter = Rc::new(RefCell::new(0_u64));
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        let mut next = counter.borrow_mut();
        *next += 1;
        format!("n{next}")
    }));
    Graph::new(ids).map_err(|err| format!("{err:?}"))
}

fn piece_json(kind: &str, props: &NodePatch, children: &[NodePatch]) -> serde_json::Value {
    serde_json::json!({
        "type": kind,
        "props": encode_node_patch(props),
        "children": children.iter().map(encode_node_patch).collect::<Vec<_>>(),
    })
}

fn bounds_json(bounds: &Bounds) -> serde_json::Value {
    serde_json::json!({
        "x": bounds.x,
        "y": bounds.y,
        "width": bounds.width,
        "height": bounds.height,
    })
}

/// Runs one case and answers the recording's `result` shape.
fn run(text: &str) -> Result<serde_json::Value, String> {
    let case: serde_json::Value =
        serde_json::from_str(text).map_err(|err| format!("case is not JSON: {err}"))?;
    let mut g = graph()?;
    let pages = g.get_children(&g.root_id().clone());
    let page = pages.first().cloned().unwrap_or_default();
    let mut made_ids: Vec<JsString> = Vec::new();
    let Some(nodes) = case["nodes"].as_array() else {
        return Err("case has no nodes".to_owned());
    };
    for spec in nodes {
        let parent = spec["parent"].as_str().unwrap_or("@page");
        let parent = if parent == "@page" {
            page.clone()
        } else {
            made_ids
                .get(
                    parent
                        .trim_start_matches('n')
                        .parse::<usize>()
                        .map_err(|err| format!("bad parent {parent}: {err}"))?
                        .saturating_sub(1),
                )
                .cloned()
                .unwrap_or_default()
        };
        let props = decode_node_patch(&spec["props"].to_string())?;
        let made_id = g
            .create_node(
                spec["type"].as_str().unwrap_or("RECTANGLE"),
                &parent,
                &props,
            )
            .map_err(|err| format!("create: {err:?}"))?;
        let next = g
            .node(&parent)
            .map(|node| node.child_ids.value().map_or(0.0, |ids| ids.len() as f64))
            .unwrap_or(0.0);
        g.insert_child_at(&made_id, &parent, next)
            .map_err(|err| format!("insert: {err:?}"))?;
        made_ids.push(made_id.clone());
    }
    let names = case["targets"]
        .as_array()
        .map(|list| list.iter().filter_map(|t| t.as_str()).collect::<Vec<_>>())
        .unwrap_or_default();
    let target = |name: &str| -> Result<&SceneNode, String> {
        let index = name
            .trim_start_matches('n')
            .parse::<usize>()
            .map_err(|err| format!("bad target {name}: {err}"))?;
        let id = made_ids
            .get(index.saturating_sub(1))
            .ok_or_else(|| format!("no node for {name}"))?;
        g.node(id).ok_or_else(|| format!("no node for {name}"))
    };
    let host = Rc::new(Host::new()?);
    let backend: Rc<dyn PathBackend> = host.clone();
    let command = case["command"].as_str().unwrap_or("");
    core_editor::paths::with(backend, || {
        Ok(match command {
            "flatten-layer" => host
                .flatten_layer(&g, target(names[0])?)
                .map(|props| serde_json::Value::from(encode_node_patch(&props)))
                .unwrap_or(serde_json::Value::Null),
            "flatten-nodes" => {
                let nodes: Result<Vec<SceneNode>, String> =
                    names.iter().map(|name| target(name).cloned()).collect();
                host.flatten_nodes(&g, &nodes?)
                    .map(|props| serde_json::Value::from(encode_node_patch(&props)))
                    .unwrap_or(serde_json::Value::Null)
            }
            "outline-layer" => match host.outline_stroke(&g, target(names[0])?) {
                Some(outlined) => serde_json::json!({
                    "fill": outlined.fill.as_ref().map(|piece| piece_json(&piece.kind, &piece.props, &piece.children)),
                    "stroke": piece_json(&outlined.stroke.kind, &outlined.stroke.props, &outlined.stroke.children),
                }),
                None => serde_json::Value::Null,
            },
            "layers-to-outline" => {
                let selected: Result<Vec<SceneNode>, String> =
                    names.iter().map(|name| target(name).cloned()).collect();
                let found = host.layers_to_outline(&g, &selected?);
                serde_json::Value::from(
                    found
                        .iter()
                        .filter_map(|node| {
                            made_ids
                                .iter()
                                .position(|seen| node.id.value() == Some(seen))
                        })
                        .collect::<Vec<_>>(),
                )
            }
            "boolean-path" => {
                if std::env::var("PATH_OPS_DEBUG").is_ok() {
                    let node = target(names[0])?;
                    let ids = node.child_ids.value().cloned().unwrap_or_default();
                    eprintln!("boolean {ids:?} visible {:?}", node.visible.value());
                }
                let mut state = host.state();
                make_boolean_operation_path(&mut state, target(names[0])?, &g)
                    .map(|path| serde_json::Value::from(to_svg(&path)))
                    .unwrap_or(serde_json::Value::Null)
            }
            "boolean-bounds" => host
                .boolean_result_bounds(&g, target(names[0])?)
                .map(|bounds| bounds_json(&bounds))
                .unwrap_or(serde_json::Value::Null),
            "can-outline" => serde_json::json!({
                "outline": host.can_outline_stroke(target(names[0])?),
                "source": host.can_make_boolean_source_node(&g, target(names[0])?).unwrap_or(false),
            }),
            other => return Err(format!("unknown command {other}")),
        })
    })
}

/// Numbers compare as the doubles they are: a JSON `5` and an `f64` `5.0` are the same box.
fn normalize(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => {
            serde_json::Value::from(number.as_f64().unwrap_or(f64::NAN))
        }
        serde_json::Value::Array(list) => list.iter().map(normalize).collect::<Vec<_>>().into(),
        serde_json::Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), normalize(value)))
            .collect::<serde_json::Map<String, serde_json::Value>>()
            .into(),
        other => other.clone(),
    }
}

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: path-ops-parity <cases.jsonl>");
        return ExitCode::from(2);
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("cannot read {path}");
        return ExitCode::from(2);
    };
    let (mut matched, mut failed) = (0_u32, 0_u32);
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let expected: serde_json::Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(err) => {
                eprintln!("case is not JSON: {err}");
                failed += 1;
                continue;
            }
        };
        let name = expected["name"].as_str().unwrap_or("?");
        match run(line) {
            Ok(actual) if normalize(&actual) == normalize(&expected["result"]) => matched += 1,
            Ok(actual) => {
                failed += 1;
                eprintln!(
                    "{name}: mismatch\n  expected {}\n  actual   {}",
                    expected["result"], actual
                );
            }
            Err(err) => {
                failed += 1;
                eprintln!("{name}: {err}");
            }
        }
    }
    println!("{matched} match / {failed} mismatch");
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
