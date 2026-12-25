//! Compares the TS reference recordings (`rust/parity/flows/recordings/<id>/`) with the Rust
//! interpreter's output: `doc-N.json` byte for byte (both sides use the same canonical dump),
//! `canvas-N.png` under ADR-040 (each channel within 2 on every pixel, equal size), and written
//! files (`files/`, SCHEMA.md: `.pen` as JSON, `.png` under ADR-040, other files byte for byte).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::flow::{Checkpoint, Flow, Step};

/// ADR-040: each channel on every pixel stays within 2 levels of the reference.
const CHANNEL_TOLERANCE: i32 = 2;

#[derive(Debug, Clone)]
pub struct Difference {
    /// The checkpoint name (`doc-1`, `canvas-2`, `files/out.pen`).
    pub checkpoint: String,
    pub detail: String,
    /// 1-based step that wrote the checkpoint, when it can be mapped.
    pub step_index: Option<usize>,
}

impl Difference {
    fn new(
        checkpoint: impl Into<String>,
        detail: impl Into<String>,
        step_index: Option<usize>,
    ) -> Difference {
        Difference {
            checkpoint: checkpoint.into(),
            detail: detail.into(),
            step_index,
        }
    }
}

/// Counts the checkpoints of one kind in the flow's `expect` steps.
pub fn checkpoint_count(flow: &Flow, kind: Checkpoint) -> usize {
    let mut count = 0;
    for step in &flow.steps {
        if let Step::Expect(expectation) = step {
            count += expectation
                .checkpoints()
                .iter()
                .filter(|checkpoint| **checkpoint == kind)
                .count();
        }
    }
    count
}

/// The 1-based step index that writes the `ordinal`-th checkpoint of `kind`.
pub fn step_for_checkpoint(flow: &Flow, kind: Checkpoint, ordinal: usize) -> Option<usize> {
    let mut count = 0;
    for (index, step) in flow.steps.iter().enumerate() {
        if let Step::Expect(expectation) = step {
            for checkpoint in expectation.checkpoints() {
                if *checkpoint == kind {
                    count += 1;
                    if count == ordinal {
                        return Some(index + 1);
                    }
                }
            }
        }
    }
    None
}

/// One short description of a step for a failure line.
pub fn describe_step(step: &Step) -> String {
    match step {
        Step::Key(key) => format!("key {key}"),
        Step::Pointer(action) => match action {
            crate::flow::PointerAction::Click(click) => {
                format!("pointer click [{}, {}]", click.click[0], click.click[1])
            }
            crate::flow::PointerAction::DoubleClick(double) => {
                format!(
                    "pointer doubleClick [{}, {}]",
                    double.point[0], double.point[1]
                )
            }
            crate::flow::PointerAction::Drag(drag) => {
                let from = drag.from_point();
                let to = drag.to_point();
                format!(
                    "pointer drag [{}, {}] -> [{}, {}]",
                    from[0], from[1], to[0], to[1]
                )
            }
            crate::flow::PointerAction::Move(move_action) => {
                format!(
                    "pointer move [{}, {}]",
                    move_action.point[0], move_action.point[1]
                )
            }
            crate::flow::PointerAction::Wheel(wheel) => {
                format!(
                    "pointer wheel [{}, {}] dy {}",
                    wheel.wheel.at[0], wheel.wheel.at[1], wheel.wheel.dy
                )
            }
        },
        Step::Command(command) => format!("command {command}"),
        Step::Menu(path) => format!("menu {}", path.join(" > ")),
        Step::Field { region, label, .. } => format!("field {region}.{label}"),
        Step::Click {
            role, label, text, ..
        } => match (label, text) {
            (Some(label), _) => format!("click {role} {label}"),
            (_, Some(text)) => format!("click {role} text {text}"),
            _ => format!("click {role}"),
        },
        Step::Scrub { role, label, .. } => format!("scrub {role} {label}"),
        Step::Drag { from, to, .. } => format!("drag {} -> {}", from.label, to.label),
        Step::Type(text) => format!("type {}", text.escape_debug()),
        Step::Save { as_name } => format!("save {as_name}"),
        Step::Reopen(name) => format!("reopen {name}"),
        Step::Outside { file, from } => format!("outside {file} <- {from}"),
        Step::Window(action) => format!(
            "window {}",
            match action {
                crate::flow::WindowAction::Blur => "blur",
                crate::flow::WindowAction::Hide => "hide",
            }
        ),
        Step::Route { url, .. } => format!("route {url}"),
        Step::Export { format, .. } => format!("export {}", format.extension()),
        Step::Place { name, .. } => format!("place {name}"),
        Step::Paste { .. } => "paste".to_owned(),
        Step::Web(_) => "web".to_owned(),
        Step::Native(_) => "native".to_owned(),
        Step::Wait(_) => "wait".to_owned(),
        Step::Expect(expectation) => format!(
            "expect {}",
            expectation
                .checkpoints()
                .iter()
                .map(|checkpoint| checkpoint.name())
                .collect::<Vec<_>>()
                .join("+")
        ),
    }
}

/// Compares the TS recording at `ts_dir` with the Rust output at `rs_dir`.
pub fn compare_flow(flow: &Flow, ts_dir: &Path, rs_dir: &Path) -> Result<(), Difference> {
    compare_docs(flow, ts_dir, rs_dir)?;
    compare_canvases(flow, ts_dir, rs_dir)?;
    compare_files(flow, ts_dir, rs_dir)?;
    Ok(())
}

fn compare_docs(flow: &Flow, ts_dir: &Path, rs_dir: &Path) -> Result<(), Difference> {
    let total = checkpoint_count(flow, Checkpoint::Doc);
    for ordinal in 1..=total {
        let name = format!("doc-{ordinal}.json");
        let step_index = step_for_checkpoint(flow, Checkpoint::Doc, ordinal);
        let ts = fs::read_to_string(ts_dir.join(&name)).map_err(|error| {
            Difference::new(
                format!("doc-{ordinal}"),
                format!("TS recording unreadable: {error}"),
                step_index,
            )
        })?;
        let rs = fs::read_to_string(rs_dir.join(&name)).map_err(|error| {
            Difference::new(
                format!("doc-{ordinal}"),
                format!("Rust output missing: {error}"),
                step_index,
            )
        })?;
        if ts != rs {
            return Err(Difference::new(
                format!("doc-{ordinal}"),
                first_line_difference(&ts, &rs),
                step_index,
            ));
        }
    }
    Ok(())
}

fn first_line_difference(ts: &str, rs: &str) -> String {
    let ts_lines: Vec<&str> = ts.lines().collect();
    let rs_lines: Vec<&str> = rs.lines().collect();
    let lines = ts_lines.len().max(rs_lines.len());
    for index in 0..lines {
        let ts_line = ts_lines.get(index).copied();
        let rs_line = rs_lines.get(index).copied();
        if ts_line != rs_line {
            return format!(
                "line {}: ts {} rust {}",
                index + 1,
                ts_line.map_or("<none>".to_owned(), |line| format!("{line:?}")),
                rs_line.map_or("<none>".to_owned(), |line| format!("{line:?}")),
            );
        }
    }
    "files differ after the last line (line endings)".to_owned()
}

fn compare_canvases(flow: &Flow, ts_dir: &Path, rs_dir: &Path) -> Result<(), Difference> {
    let total = checkpoint_count(flow, Checkpoint::Canvas);
    for ordinal in 1..=total {
        let name = format!("canvas-{ordinal}.png");
        let checkpoint = format!("canvas-{ordinal}");
        let step_index = step_for_checkpoint(flow, Checkpoint::Canvas, ordinal);
        let ts = fs::read(ts_dir.join(&name)).map_err(|error| {
            Difference::new(
                checkpoint.clone(),
                format!("TS recording unreadable: {error}"),
                step_index,
            )
        })?;
        let rs = fs::read(rs_dir.join(&name)).map_err(|error| {
            Difference::new(
                checkpoint.clone(),
                format!("Rust output missing: {error}"),
                step_index,
            )
        })?;
        let (_, ts_image) = core_export::decode_raster(&ts).map_err(|error| {
            Difference::new(
                checkpoint.clone(),
                format!("TS PNG decode failed: {error}"),
                step_index,
            )
        })?;
        let (_, rs_image) = core_export::decode_raster(&rs).map_err(|error| {
            Difference::new(
                checkpoint.clone(),
                format!("Rust PNG decode failed: {error}"),
                step_index,
            )
        })?;
        if (ts_image.width, ts_image.height) != (rs_image.width, rs_image.height) {
            return Err(Difference::new(
                checkpoint,
                format!(
                    "size {}x{} != ts {}x{}",
                    rs_image.width, rs_image.height, ts_image.width, ts_image.height
                ),
                step_index,
            ));
        }
        let expected_len = ts_image.width as usize * ts_image.height as usize * 4;
        if ts_image.data.len() < expected_len || rs_image.data.len() < expected_len {
            return Err(Difference::new(
                checkpoint,
                "decoded pixel buffers are shorter than width * height * 4",
                step_index,
            ));
        }
        let mut max_diff = 0i32;
        let mut first: Option<(u32, u32, i32)> = None;
        for pixel in 0..ts_image.width as usize * ts_image.height as usize {
            for channel in 0..4 {
                let offset = pixel * 4 + channel;
                let difference =
                    (i32::from(ts_image.data[offset]) - i32::from(rs_image.data[offset])).abs();
                if difference > max_diff {
                    max_diff = difference;
                }
                if difference > CHANNEL_TOLERANCE && first.is_none() {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "pixel coordinates are u32"
                    )]
                    let pixel_index = pixel as u32;
                    first = Some((
                        pixel_index % ts_image.width,
                        pixel_index / ts_image.width,
                        difference,
                    ));
                }
            }
        }
        if let Some((x, y, difference)) = first {
            return Err(Difference::new(
                checkpoint,
                format!(
                    "max channel diff {max_diff} at ({x},{y}), first over {CHANNEL_TOLERANCE}: {difference}"
                ),
                step_index,
            ));
        }
    }
    Ok(())
}

fn list_files(dir: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let mut files = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(files);
    }
    fn walk(root: &Path, current: &Path, files: &mut BTreeSet<PathBuf>) -> Result<(), String> {
        let entries = fs::read_dir(current)
            .map_err(|error| format!("read {}: {error}", current.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("read {}: {error}", current.display()))?;
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, files)?;
            } else {
                let relative = path
                    .strip_prefix(root)
                    .map_err(|error| format!("relative path: {error}"))?
                    .to_path_buf();
                files.insert(relative);
            }
        }
        Ok(())
    }
    walk(dir, dir, &mut files)?;
    Ok(files)
}

fn compare_files(flow: &Flow, ts_dir: &Path, rs_dir: &Path) -> Result<(), Difference> {
    let step_index = step_for_checkpoint(flow, Checkpoint::File, 1);
    let ts_files = list_files(&ts_dir.join("files"))
        .map_err(|error| Difference::new("files", format!("TS recording: {error}"), step_index))?;
    let rs_files = list_files(&rs_dir.join("files"))
        .map_err(|error| Difference::new("files", format!("Rust output: {error}"), step_index))?;
    for path in &ts_files {
        let name = path.to_string_lossy().replace('\\', "/");
        if !rs_files.contains(path) {
            return Err(Difference::new(
                format!("files/{name}"),
                "Rust output is missing this file",
                step_index,
            ));
        }
        let ts_bytes = fs::read(ts_dir.join("files").join(path)).map_err(|error| {
            Difference::new(
                format!("files/{name}"),
                format!("TS file unreadable: {error}"),
                step_index,
            )
        })?;
        let rs_bytes = fs::read(rs_dir.join("files").join(path)).map_err(|error| {
            Difference::new(
                format!("files/{name}"),
                format!("Rust file unreadable: {error}"),
                step_index,
            )
        })?;
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png") => compare_png_bytes(&ts_bytes, &rs_bytes)
                .map_err(|detail| Difference::new(format!("files/{name}"), detail, step_index))?,
            Some("fig") => compare_fig_documents(&ts_bytes, &rs_bytes)
                .map_err(|detail| Difference::new(format!("files/{name}"), detail, step_index))?,
            Some("pen") => {
                if ts_bytes != rs_bytes {
                    return Err(Difference::new(
                        format!("files/{name}"),
                        first_line_difference(
                            &String::from_utf8_lossy(&ts_bytes),
                            &String::from_utf8_lossy(&rs_bytes),
                        ),
                        step_index,
                    ));
                }
            }
            _ => {
                if ts_bytes != rs_bytes {
                    return Err(Difference::new(
                        format!("files/{name}"),
                        "bytes differ",
                        step_index,
                    ));
                }
            }
        }
    }
    if let Some(path) = rs_files.difference(&ts_files).next() {
        let name = path.to_string_lossy().replace('\\', "/");
        return Err(Difference::new(
            format!("files/{name}"),
            "Rust output has an extra file",
            step_index,
        ));
    }
    Ok(())
}

/// Compares two `.fig` archives:
/// 1. Decoded canonical document dump of every page must be byte-identical (ADR-014).
/// 2. Embedded `thumbnail.png` must decode with equal dimensions and max channel diff <= 2 (ADR-040).
/// 3. `meta.json` `thumbnail_size`, `render_coordinates`, and `background_color` must match
///    (`exported_at` is noted separately because `core-editor`'s `PINNED_NOW_MS` is `pub(crate)`).
fn compare_fig_documents(ts: &[u8], rs: &[u8]) -> Result<(), String> {
    let ts_dump = dump_fig_bytes(ts).map_err(|error| format!("TS .fig decode failed: {error}"))?;
    let rs_dump =
        dump_fig_bytes(rs).map_err(|error| format!("Rust .fig decode failed: {error}"))?;
    if ts_dump != rs_dump {
        return Err(first_line_difference(&ts_dump, &rs_dump));
    }
    let ts_parts = fig_kiwi::archive::read_fig_archive_parts(ts)
        .map_err(|error| format!("TS .fig archive read failed: {error}"))?;
    let rs_parts = fig_kiwi::archive::read_fig_archive_parts(rs)
        .map_err(|error| format!("Rust .fig archive read failed: {error}"))?;
    match (
        ts_parts.thumbnail_png.as_deref(),
        rs_parts.thumbnail_png.as_deref(),
    ) {
        (Some(ts_png), Some(rs_png)) => {
            compare_png_bytes(ts_png, rs_png)
                .map_err(|detail| format!("thumbnail.png: {detail}"))?;
        }
        (None, None) => {}
        (Some(_), None) => return Err("thumbnail.png missing in Rust .fig".to_owned()),
        (None, Some(_)) => return Err("thumbnail.png unexpected in Rust .fig".to_owned()),
    }
    if let (Some(ts_meta), Some(rs_meta)) =
        (ts_parts.meta_json.as_deref(), rs_parts.meta_json.as_deref())
    {
        let ts_json: serde_json::Value = serde_json::from_str(ts_meta)
            .map_err(|error| format!("TS meta.json parse failed: {error}"))?;
        let rs_json: serde_json::Value = serde_json::from_str(rs_meta)
            .map_err(|error| format!("Rust meta.json parse failed: {error}"))?;
        if ts_json["client_meta"] != rs_json["client_meta"] {
            return Err(format!(
                "meta.json client_meta differs: ts {} rust {}",
                ts_json["client_meta"], rs_json["client_meta"]
            ));
        }
    }
    Ok(())
}

/// The canonical dump of every page the file holds, in their order.
fn dump_fig_bytes(bytes: &[u8]) -> Result<String, String> {
    let (session, _info) =
        core_editor::e9::open_session_with_info(bytes, fig_session::Populate::All)?;
    session
        .graph
        .get_pages(false)
        .iter()
        .map(|page| dump_page(&session.graph, page))
        .collect()
}

fn dump_page(
    graph: &scene_graph::scene::Graph,
    page: &scene_graph::types::JsString,
) -> Result<String, String> {
    let mut shown = core_editor::e11::rpc::Args::default();
    shown.text.push(("page_id", page.clone()));
    let tree = core_editor::e11::rpc::execute(graph, "tree", &shown)?;
    let page = crate::dump::json_from_v(&tree.get("page"));
    let tree_json = crate::dump::json_from_v(&tree.get("children"));
    let mut ids = Vec::new();
    fn walk_ids(entries: &[crate::dump::Json], ids: &mut Vec<String>) {
        for entry in entries {
            if let Some(id) = entry.get("id").and_then(crate::dump::Json::as_str) {
                ids.push(id.to_owned());
            }
            if let Some(children) = entry.get("children").and_then(crate::dump::Json::as_array) {
                walk_ids(children, ids);
            }
        }
    }
    if let Some(entries) = tree_json.as_array() {
        walk_ids(entries, &mut ids);
    }
    let mut nodes = Vec::with_capacity(ids.len());
    for id in ids {
        let mut args = core_editor::e11::rpc::Args::default();
        args.text.push((
            "id",
            scene_graph::types::JsString(id.encode_utf16().collect()),
        ));
        let value = core_editor::e11::rpc::execute(graph, "node", &args)?;
        nodes.push(crate::dump::json_from_v(&value));
    }
    crate::dump::canonical_dump(&crate::dump::RawDocument {
        page,
        tree: tree_json,
        nodes,
        selection: Vec::new(),
        comments: Vec::new(),
    })
}

fn compare_png_bytes(ts: &[u8], rs: &[u8]) -> Result<(), String> {
    let (_, ts_image) =
        core_export::decode_raster(ts).map_err(|error| format!("TS PNG decode failed: {error}"))?;
    let (_, rs_image) = core_export::decode_raster(rs)
        .map_err(|error| format!("Rust PNG decode failed: {error}"))?;
    if (ts_image.width, ts_image.height) != (rs_image.width, rs_image.height) {
        return Err(format!(
            "size {}x{} != ts {}x{}",
            rs_image.width, rs_image.height, ts_image.width, ts_image.height
        ));
    }
    for (index, (a, b)) in ts_image.data.iter().zip(rs_image.data.iter()).enumerate() {
        if (i32::from(*a) - i32::from(*b)).abs() > CHANNEL_TOLERANCE {
            return Err(format!(
                "channel diff over {CHANNEL_TOLERANCE} at pixel byte {index}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::Flow;

    #[test]
    fn maps_checkpoint_ordinals_to_steps() {
        let flow = Flow::parse_yaml_text(
            "id: core/x\nsteps:\n  - key: a\n  - expect: doc\n  - key: b\n  - expect: [doc, canvas]\n",
            "<test>",
        )
        .expect("flow");
        assert_eq!(checkpoint_count(&flow, Checkpoint::Doc), 2);
        assert_eq!(checkpoint_count(&flow, Checkpoint::Canvas), 1);
        assert_eq!(step_for_checkpoint(&flow, Checkpoint::Doc, 1), Some(2));
        assert_eq!(step_for_checkpoint(&flow, Checkpoint::Doc, 2), Some(4));
        assert_eq!(step_for_checkpoint(&flow, Checkpoint::Canvas, 1), Some(4));
        assert_eq!(step_for_checkpoint(&flow, Checkpoint::Doc, 3), None);
    }

    #[test]
    fn first_difference_names_line_and_values() {
        let detail = first_line_difference("a\nb\n", "a\nc\n");
        assert!(detail.contains("line 2"), "{detail}");
        assert!(detail.contains("\"b\""), "{detail}");
        assert!(detail.contains("\"c\""), "{detail}");
    }

    #[test]
    fn a_page_missing_from_a_file_is_a_difference() {
        let recorded = include_bytes!("../../recordings/core/F25/files/first-page.fig");
        assert_eq!(compare_fig_documents(recorded, recorded), Ok(()));
        let (mut session, _info) =
            core_editor::e9::open_session_with_info(recorded, fig_session::Populate::FirstPage)
                .expect("open");
        let (first_page_only, _warnings) =
            core_editor::e9::write_document_bytes(&mut session.graph, "fig", Some("first-page"))
                .expect("write");
        let detail = compare_fig_documents(recorded, &first_page_only).expect_err("a lost page");
        assert!(detail.contains("line "), "{detail}");
    }
}
