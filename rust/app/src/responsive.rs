//! `check_responsive` (`tools/analyze/responsive/`): a copy of a frame laid out and rendered at
//! several widths, and what no longer fits at each.

use base64::Engine as _;
use core_editor::e8::value::{V, obj, s};
use core_editor::e9::subgraph::{Target, extract_export_graph};
use core_editor::e10::Host;
use core_overlaps_graph::OverlapArgs;
use js_value::JsValue;
use pairdraw_renderer::export::RasterFormat;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::doc::{children, id, kind, name, num};
use crate::rpc::js_round;

const DEFAULT_WIDTHS: [f64; 3] = [375.0, 768.0, 1280.0];
/// A layer is outside its frame, or text overflows its box, only past this many pixels.
const TOLERANCE: f64 = 1.0;

struct Warning {
    kind: &'static str,
    severity: String,
    node_id: String,
    node_name: String,
    message: String,
}

fn pixels(length: f64) -> String {
    crate::jsjson::number(js_round(length))
}

fn is_visible(graph: &Graph, node: &SceneNode) -> bool {
    let mut current = Some(node);
    while let Some(node) = current {
        if !node.visible.value().copied().unwrap_or(true) {
            return false;
        }
        let parent = node.parent_id.value().and_then(Option::as_ref);
        current = parent.and_then(|parent| graph.node(parent));
    }
    true
}

/// Text whose measured height no longer fits the box it was given, below `node`.
fn text_warnings(graph: &Graph, node: &SceneNode, found: &mut Vec<Warning>) {
    for child in children(node) {
        let Some(child) = graph.node(child) else {
            continue;
        };
        found.extend(text_warning(child));
        text_warnings(graph, child, found);
    }
}

fn text_warning(node: &SceneNode) -> Option<Warning> {
    if kind(node) != "TEXT" || node.text.value().is_none_or(|text| text.0.is_empty()) {
        return None;
    }
    let resize = node.text_auto_resize.value().map(|resize| resize.as_str());
    if !matches!(resize, Some("NONE" | "TRUNCATE")) {
        return None;
    }
    let truncates = resize == Some("TRUNCATE")
        || node.text_truncation.value().map(|kept| kept.as_str()) == Some("ENDING");
    let width = num(&node.width);
    let height = num(&node.height);
    let (_, measured) = core_editor::e6::measured_text_size(node, Some(width));
    if measured <= height + TOLERANCE {
        return None;
    }
    let (kind, severity, what) = if truncates {
        ("text-truncated", "info", "is truncated")
    } else {
        ("text-overflow", "warning", "overflows its box")
    };
    let (measured, height) = (pixels(measured), pixels(height));
    Some(Warning {
        kind,
        severity: severity.to_owned(),
        node_id: id(node),
        node_name: name(node),
        message: format!("Text {what}: {measured}px of text in a {height}px box"),
    })
}

/// Direct children whose box reaches past the frame's own box.
fn outside_warnings(graph: &Graph, frame: &SceneNode, found: &mut Vec<Warning>) {
    let edges = |node: &SceneNode| {
        let bounds = graph.compute_absolute_bounds(&[node]);
        let (right, bottom) = (bounds.x + bounds.width, bounds.y + bounds.height);
        (bounds.x, bounds.y, right, bottom)
    };
    let (left, top, right, bottom) = edges(frame);
    for child in children(frame) {
        let Some(child) = graph.node(child).filter(|child| is_visible(graph, child)) else {
            continue;
        };
        let (x, y, to_x, to_y) = edges(child);
        let outside = x < left - TOLERANCE
            || y < top - TOLERANCE
            || to_x > right + TOLERANCE
            || to_y > bottom + TOLERANCE;
        if outside {
            found.push(Warning {
                kind: "child-outside-frame",
                severity: "warning".to_owned(),
                node_id: id(child),
                node_name: name(child),
                message: format!(
                    "{} reaches outside the {}px frame",
                    name(child),
                    pixels(num(&frame.width))
                ),
            });
        }
    }
}

fn overlap_warnings(
    graph: &Graph,
    page: &JsString,
    limit: f64,
    found: &mut Vec<Warning>,
) -> Result<(), String> {
    if limit <= 0.0 {
        return Ok(());
    }
    let args = OverlapArgs {
        scope: Some(JsString::from("same-parent")),
        page_id: Some(page.clone()),
        limit: Some(limit),
        ..OverlapArgs::default()
    };
    let result = core_overlaps_graph::compute_overlaps_for_cli(graph, &args)?.json();
    let result = crate::jsjson::parse(&result)?;
    for item in crate::rpc::items(&result["overlaps"]) {
        if item["category"] != "sibling-overlap" {
            continue;
        }
        let side = |side: &str| JsString::from(item[side]["id"].as_str().unwrap_or_default());
        let (a, b) = (side("nodeA"), side("nodeB"));
        let parent = item["nodeA"]["parentId"].as_str().map(JsString::from);
        let parent = parent.and_then(|parent| graph.node(&parent));
        let order =
            |id: &JsString| parent.and_then(|node| children(node).iter().position(|c| c == id));
        let (later, earlier) = if order(&b) >= order(&a) {
            (b, a)
        } else {
            (a, b)
        };
        let named = |id: &JsString| graph.node(id).map_or_else(|| crate::doc::text(id), name);
        found.push(Warning {
            kind: "sibling-overlap",
            severity: item["severity"].as_str().unwrap_or_default().to_owned(),
            node_id: crate::doc::text(&later),
            node_name: named(&later),
            message: format!("{} overlaps {}", named(&later), named(&earlier)),
        });
    }
    Ok(())
}

/// `layoutFrameAtWidth`: a copy holding only the frame's subtree, laid out at `width`.
fn frame_at_width(
    source: &Graph,
    frame: &JsString,
    width: f64,
) -> Result<Option<(Graph, Option<JsString>)>, String> {
    let extracted = extract_export_graph(source, &Target::Node(frame.clone()))?;
    let mut copy = extracted.graph;
    if copy.node(frame).is_none() {
        return Ok(None);
    }
    let patch = NodePatch(vec![NodeField::Width(Slot::Value(width))]);
    copy.update_node(frame, patch)?;
    core_editor::e9::size_auto_resizing_text(&mut copy, frame, false)?;
    let mut layout = core_editor::layout::State::default();
    core_editor::layout::compute_layout(&mut layout, &mut copy, frame)?;
    Ok(Some((copy, extracted.page_id)))
}

/// The tool: every width's picture and warnings.
pub fn check(host: &mut Host<'_>, input: &JsValue) -> Result<V, String> {
    host.fresh()?;
    let asked = crate::diff_patch::text(input, "id");
    let frame = JsString::from(asked.as_str());
    let refuse = |message: String| Ok(obj(vec![("error", s(&message))]));
    let Some(node) = host.g.node(&frame) else {
        return refuse(format!("Node \"{asked}\" not found"));
    };
    let node_kind = kind(node);
    if !matches!(node_kind.as_str(), "FRAME" | "COMPONENT" | "INSTANCE") {
        return refuse(format!(
            "Node \"{asked}\" is a {node_kind}; check_responsive needs a frame"
        ));
    }
    let node_name = name(node);
    let widths = match crate::diff_patch::arg(input, "widths") {
        Some(JsValue::Array(widths)) => widths
            .iter()
            .filter_map(|width| match width {
                JsValue::Number(width) => Some(*width),
                _ => None,
            })
            .collect(),
        _ => DEFAULT_WIDTHS.to_vec(),
    };
    let most = crate::diff_patch::number(input, "max_warnings", 20.0);
    let scale = crate::diff_patch::number(input, "scale", 1.0);
    let max_edge = crate::diff_patch::number(input, "maxEdge", 1280.0);
    let page = host.current_page()?;
    let mut results = Vec::new();
    let mut warning_count = 0.0;
    for width in widths {
        let width = js_round(width).max(1.0);
        let Some((mut copy, copy_page)) = frame_at_width(host.g, &frame, width)? else {
            continue;
        };
        let copy_page = copy_page.unwrap_or_else(|| page.clone());
        let Some(target) = copy.node(&frame) else {
            continue;
        };
        let mut found = Vec::new();
        outside_warnings(&copy, target, &mut found);
        text_warnings(&copy, target, &mut found);
        overlap_warnings(&copy, &copy_page, most, &mut found)?;
        let (frame_width, height) = (num(&target.width), num(&target.height));
        let scale = core_export::bounded_raster_scale(frame_width, height, scale, max_edge);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "0 to 200"
        )]
        let kept = found.len().min(most as usize);
        let dropped = found.len() - kept;
        found.truncate(kept);
        let ids = [frame.clone()];
        let options = pairdraw_renderer::export::RenderOptions {
            scale,
            format: RasterFormat::Png,
            quality: None,
            trim_transparent: false,
        };
        let image = core_export::render_selection(&mut copy, &copy_page, &ids, &options)?;
        let Some(bytes) = image.filter(|bytes| !bytes.is_empty()) else {
            let width = crate::jsjson::number(width);
            return refuse(format!("Width {width} could not be rendered"));
        };
        warning_count += kept as f64;
        let warnings = found.iter().map(|warning| {
            obj(vec![
                ("kind", s(warning.kind)),
                ("severity", s(&warning.severity)),
                ("node_id", s(&warning.node_id)),
                ("node_name", s(&warning.node_name)),
                ("message", s(&warning.message)),
            ])
        });
        let base64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let mut result = vec![
            ("width", V::Num(width)),
            ("height", V::Num(js_round(height))),
            ("mimeType", s("image/png")),
            ("base64", s(&base64)),
            ("byteLength", V::Num(bytes.len() as f64)),
            ("warnings", V::Arr(warnings.collect())),
        ];
        if dropped > 0 {
            result.push(("dropped_warnings", V::Num(dropped as f64)));
        }
        results.push(obj(result));
    }
    Ok(obj(vec![
        ("id", s(&asked)),
        ("name", s(&node_name)),
        ("widths", V::Arr(results)),
        ("warningCount", V::Num(warning_count)),
    ]))
}
