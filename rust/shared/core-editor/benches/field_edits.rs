//! Design-panel field edits on `gold-preview.fig` (lane CE6): the core-editor part of one
//! keystroke for `x`, `width`, `radius`, `font-size` and `fill-opacity:0`, on the same nodes
//! `rust/desktop/src/main.rs` `panel_check_step` picks.
//!
//! `width` runs the desktop's sequence: `collect_resize_descendants` and
//! `compute_constrained_resize_changes` (scene-graph) then `preview_update` for the target and
//! each constrained descendant, and `commit_preview`. `--stages` prints that sequence's parts.
//!
//! ```sh
//! RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR="$PWD/rust/target/ra" \
//!   sh rust/tools/build-slot.sh cargo bench --manifest-path rust/shared/core-editor/Cargo.toml
//! ```

use std::time::Instant;

use core_editor::Editor;
use core_editor::layout::{State, compute_all_layouts};
use scene_graph::scene::layout::enforced_aspect_ratio;
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../parity/fixtures/gold-preview.fig"
);
const SAMPLES: usize = 12;

fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

struct Doc {
    g: scene_graph::scene::Graph,
    editor: Editor,
    page_id: JsString,
}

/// Opens the first page as the desktop document does: a full layout pass under
/// `applyDerivedLayoutDuring`, then an editor over the laid-out graph.
fn open() -> Doc {
    let bytes = std::fs::read(FIXTURE).expect("read gold-preview.fig");
    let (mut session, _info) =
        core_editor::e9::open_session_with_info(&bytes, fig_session::Populate::FirstPage)
            .expect("open gold-preview.fig");
    let mut layout = State::default();
    let _ = session
        .graph
        .apply_derived_layout_during(|g| compute_all_layouts(&mut layout, g, None));
    let page_id = session
        .graph
        .get_pages(false)
        .into_iter()
        .next()
        .expect("page");
    let mut layout = State::default();
    let _ = session
        .graph
        .apply_derived_layout_during(|g| compute_all_layouts(&mut layout, g, Some(&page_id)));
    let editor = Editor::new(&session.graph).expect("editor");
    Doc {
        g: session.graph,
        editor,
        page_id,
    }
}

fn first_child(g: &scene_graph::scene::Graph, page_id: &JsString) -> JsString {
    g.get_children(page_id)
        .first()
        .cloned()
        .expect("first child")
}

fn first_text(g: &scene_graph::scene::Graph, page_id: &JsString) -> JsString {
    let mut stack: Vec<JsString> = g.get_children(page_id).to_vec();
    while let Some(id) = stack.pop() {
        if let Some(node) = g.node(&id) {
            if kind(node) == "TEXT" {
                return id;
            }
            if let Some(children) = node.child_ids.value() {
                stack.extend(children.iter().cloned());
            }
        }
    }
    panic!("no TEXT node");
}

fn first_fill(g: &scene_graph::scene::Graph, page_id: &JsString) -> JsString {
    let mut stack: Vec<JsString> = g.get_children(page_id).to_vec();
    while let Some(id) = stack.pop() {
        if let Some(node) = g.node(&id) {
            if node.fills.value().is_some_and(|f| !f.is_empty()) {
                return id;
            }
            if let Some(children) = node.child_ids.value() {
                stack.extend(children.iter().cloned());
            }
        }
    }
    panic!("no node with fills");
}

#[derive(Default)]
struct Stages {
    patch: f64,
    collect: f64,
    constrained: f64,
    target: f64,
    children: f64,
    commit: f64,
}

fn edit_x(doc: &mut Doc, sample: usize) -> Result<Stages, String> {
    let id = first_child(&doc.g, &doc.page_id);
    let value = 100.0 + (sample as f64) * 7.0;
    let patch = NodePatch(vec![
        NodeField::X(Slot::Value(value)),
        NodeField::Y(Slot::Value(0.0)),
    ]);
    doc.editor
        .begin_node_preview(&mut doc.g, JsString::from("Change x"))?;
    doc.editor.preview_update(&mut doc.g, &id, patch)?;
    doc.editor.commit_preview(&mut doc.g)?;
    Ok(Stages::default())
}

fn edit_width(doc: &mut Doc, sample: usize) -> Result<Stages, String> {
    let id = first_child(&doc.g, &doc.page_id);
    let value = 200.0 + (sample as f64) * 9.0;
    let mut stages = Stages::default();
    let t = Instant::now();
    let Some(node) = doc.g.node(&id).cloned() else {
        return Ok(stages);
    };
    let mut patch = if doc.g.layout_sizing(&node, "HORIZONTAL") == "FIXED" {
        NodePatch::default()
    } else {
        doc.g.layout_sizing_updates(&node, "HORIZONTAL", "FIXED")
    };
    let (w, h) = (num(&node.width), num(&node.height));
    let size = match enforced_aspect_ratio(&node) {
        Some(ratio) => (value, value / ratio),
        None => (value, h),
    };
    patch.0.push(NodeField::Width(Slot::Value(size.0)));
    patch.0.push(NodeField::Height(Slot::Value(size.1)));
    stages.patch = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let originals = doc.g.collect_resize_descendants(&id).ok().flatten();
    stages.collect = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let placed = originals
        .as_ref()
        .and_then(|o| {
            doc.g
                .compute_constrained_resize_changes(&id, (w, h), size, o)
                .ok()
        })
        .unwrap_or_default();
    stages.constrained = t.elapsed().as_secs_f64() * 1000.0;
    doc.editor
        .begin_node_preview(&mut doc.g, JsString::from("Change width"))?;
    let t = Instant::now();
    doc.editor.preview_update(&mut doc.g, &id, patch)?;
    stages.target = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    for (child, changes) in &placed {
        doc.editor
            .preview_update(&mut doc.g, child, changes.clone())?;
    }
    stages.children = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    doc.editor.commit_preview(&mut doc.g)?;
    stages.commit = t.elapsed().as_secs_f64() * 1000.0;
    Ok(stages)
}

fn edit_radius(doc: &mut Doc, sample: usize) -> Result<Stages, String> {
    let id = first_child(&doc.g, &doc.page_id);
    let v = 4.0 + (sample as f64) * 3.0;
    let patch = NodePatch(vec![
        NodeField::Cornerradius(Slot::Value(v)),
        NodeField::Topleftradius(Slot::Value(v)),
        NodeField::Toprightradius(Slot::Value(v)),
        NodeField::Bottomleftradius(Slot::Value(v)),
        NodeField::Bottomrightradius(Slot::Value(v)),
    ]);
    doc.editor
        .begin_node_preview(&mut doc.g, JsString::from("Change cornerRadius"))?;
    doc.editor.preview_update(&mut doc.g, &id, patch)?;
    doc.editor.commit_preview(&mut doc.g)?;
    Ok(Stages::default())
}

fn edit_font_size(doc: &mut Doc, sample: usize) -> Result<Stages, String> {
    let id = first_text(&doc.g, &doc.page_id);
    let value = 14.0 + (sample as f64) * 2.0;
    let patch = NodePatch(vec![NodeField::Fontsize(Slot::Value(value))]);
    let label = JsString::from("Change fontSize");
    let changes = doc.editor.layer_changes(&doc.g, &id, &patch);
    doc.editor.run_batch(&mut doc.g, &label.clone(), |e, g| {
        e.update_node_with_undo(g, &id, &changes, label.clone())
    })?;
    core_editor::e6::size_auto_resizing_text(&mut doc.g, &id, false)?;
    Ok(Stages::default())
}

fn edit_fill_opacity(doc: &mut Doc, sample: usize) -> Result<Stages, String> {
    let id = first_fill(&doc.g, &doc.page_id);
    let opacity = (60.0 + (sample as f64) * 10.0) / 100.0;
    let Some(mut list) = doc.g.node(&id).and_then(|n| n.fills.value().cloned()) else {
        return Ok(Stages::default());
    };
    if let Some(paint) = list.get_mut(0) {
        paint.opacity = opacity;
    }
    let label = JsString::from("Change fills");
    let patch = NodePatch(vec![NodeField::Fills(Slot::Value(list))]);
    doc.editor.run_batch(&mut doc.g, &label.clone(), |e, g| {
        e.update_node_with_undo(g, &id, &patch, label.clone())
    })?;
    Ok(Stages::default())
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn measure(name: &str, edit: fn(&mut Doc, usize) -> Result<Stages, String>, show_stages: bool) {
    let mut per_sample = Vec::new();
    let mut stages: Option<Stages> = None;
    for _ in 0..3 {
        let mut doc = open();
        for sample in 0..SAMPLES {
            let start = Instant::now();
            let parts = edit(&mut doc, sample).expect("edit");
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            per_sample.push(ms);
            if show_stages && sample == SAMPLES - 1 {
                stages = Some(parts);
            }
        }
    }
    per_sample.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    println!(
        "FIELD {name:<16} p50 {:9.3} ms  p95 {:9.3} ms  max {:9.3} ms  ({} samples)",
        percentile(&per_sample, 0.5),
        percentile(&per_sample, 0.95),
        per_sample[per_sample.len() - 1],
        per_sample.len()
    );
    if let Some(s) = stages {
        println!(
            "  width core-editor part (target+children+commit): {:.3} ms; scene-graph prep (collect+constrained): {:.3} ms; stages: patch {:.3}, collect {:.3}, constrained {:.3}, target {:.3}, children {:.3}, commit {:.3}",
            s.target + s.children + s.commit,
            s.collect + s.constrained,
            s.patch,
            s.collect,
            s.constrained,
            s.target,
            s.children,
            s.commit
        );
    }
}

fn main() {
    let stages = std::env::args().any(|a| a == "--stages");
    let doc = open();
    println!(
        "gold-preview first page {}: targets x/width/radius={}, font-size={}, fill-opacity={}",
        doc.page_id.spelled(),
        first_child(&doc.g, &doc.page_id).spelled(),
        first_text(&doc.g, &doc.page_id).spelled(),
        first_fill(&doc.g, &doc.page_id).spelled()
    );
    measure("x", edit_x, false);
    measure("width", edit_width, stages);
    measure("radius", edit_radius, false);
    measure("font-size", edit_font_size, false);
    measure("fill-opacity:0", edit_fill_opacity, false);
}
