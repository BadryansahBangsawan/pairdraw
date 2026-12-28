//! A session of 500 steps on `gold-preview.fig`: every moment checked is the document as it was,
//! and in a release build the time and memory of opening and jumping are measured
//! (`cargo test --release --test long_session -- --nocapture`).

mod common;

use std::time::{Duration, Instant};

use app_agent_steps::{Moment, Playback, back_to, undo_steps};
use common::*;
use core_editor::e9::open_session_with_fonts;
use core_editor::layout::compute_all_layouts;
use fig_session::Populate;
use scene_graph::scene::Graph;
use scene_graph::scene::checkpoint::capture_graph_checkpoint;
use scene_graph::scene::fields::{FIELD_NAMES, get};
use scene_graph::scene::reading_copy::ReadingCopy;
use scene_graph::types::{JsString, SceneNode};

const STEPS: usize = 500;
const EVERY: usize = 20;

fn gold_preview() -> Document {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../parity/fixtures/gold-preview.fig"
    ))
    .expect("the fixture");
    let (session, _, _) = open_session_with_fonts(&bytes, Populate::All).expect("opens");
    let checkpoint = capture_graph_checkpoint(&session.graph);
    let mut g = recorded_graph("step");
    checkpoint.restore(&mut g).expect("restores");
    g.images = session.graph.images.clone();
    Document::of(g)
}

/// The resident memory of this process in MB, as `ps` gives it, or PowerShell on Windows.
fn memory() -> f64 {
    let pid = std::process::id().to_string();
    let out = if cfg!(windows) {
        let asked = format!("(Get-Process -Id {pid}).WorkingSet64 / 1KB");
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &asked])
            .output()
    } else {
        std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid])
            .output()
    }
    .expect("the system tells");
    let kilobytes: f64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("a number");
    kilobytes / 1024.0
}

/// Layers an agent may work on: on a page, not part of an instance.
fn free_layers(g: &Graph) -> Vec<JsString> {
    let id = |node: &SceneNode| node.id.value().expect("an id").clone();
    let mut found = Vec::new();
    let mut open: Vec<JsString> = g.get_pages(false);
    while let Some(parent) = open.pop() {
        for child in children(g, &parent) {
            let node = g.node(&child).expect("the child");
            found.push(id(node));
            if node
                .type_
                .value()
                .is_some_and(|kind| kind.as_str() == "FRAME")
            {
                open.push(child);
            }
        }
    }
    found
}

fn work(g: &mut Graph, layers: &[JsString], page: &JsString, at: usize) {
    let layer = layers[at * 7 % layers.len()].clone();
    if g.node(&layer).is_none() {
        make(g, "FRAME", page, "Instead");
        return;
    }
    match at % 6 {
        0 => {
            let frame = make(g, "FRAME", page, "Section");
            for _ in 0..12 {
                make(g, "RECTANGLE", &frame, "Item");
            }
        }
        1 => set_opacity(g, &layer, 0.1 + at as f64 / 1000.0),
        2 => set_x(g, &layer, at as f64),
        3 => rename(g, &layer, &format!("Renamed {at}")),
        4 => {
            for layer in layers.iter().cycle().skip(at).take(40) {
                if g.node(layer).is_some() {
                    set_opacity(g, layer, 0.2 + at as f64 / 1000.0);
                }
            }
        }
        _ if at % 4 == 1 => g.delete_node(&layer).expect("deletes"),
        _ => rename(g, &layer, &format!("Again {at}")),
    }
}

#[test]
fn five_hundred_steps_open_and_jump_at_once() {
    let mut doc = gold_preview();
    let page = doc.page();
    let layers_at_start = free_layers(&doc.g);
    let at_start = doc.g.nodes().len();
    let before = memory();
    let mut moments = vec![(Moment::Start, layers(&doc.g))];
    let mut steps = Vec::new();
    let mut watching = Duration::ZERO;
    doc.log.begin(&doc.g);
    let with_log = memory();
    for at in 0..STEPS {
        let (step, ()) = doc.agent(|g| work(g, &layers_at_start, &page, at));
        steps.push(step);
        let start = Instant::now();
        doc.log.begin(&doc.g);
        watching += start.elapsed();
        if (at + 1) % EVERY == 0 {
            moments.push((Moment::Step(step), layers(&doc.g)));
        }
    }
    assert_eq!(doc.log.steps().count(), STEPS);

    let at_end = doc.g.nodes().len();
    let before_open = memory();
    let start = Instant::now();
    let mut copy = ReadingCopy::start(&doc.g);
    while !copy.take(&doc.g, Duration::from_millis(8)) {}
    let mut playback = Playback::open(&mut doc.log, &doc.g, copy);
    let opening = start.elapsed();
    let after_open = memory();

    let mut slowest = Duration::ZERO;
    let mut total = Duration::ZERO;
    let mut jumps = 0;
    // Near and far, both ways: each is followed by one a third of the session away.
    for at in 0..moments.len() * 2 {
        let (moment, expected) = &moments[at * 9 % moments.len()];
        let start = Instant::now();
        playback.show(&doc.log, *moment).expect("a moment");
        let took = start.elapsed();
        slowest = slowest.max(took);
        total += took;
        jumps += 1;
        assert!(layers(playback.graph()) == *expected, "{moment:?} differs");
    }
    for moment in [Moment::Start, Moment::Now, Moment::Start] {
        let start = Instant::now();
        playback.show(&doc.log, moment).expect("a moment");
        slowest = slowest.max(start.elapsed());
    }

    // The app lays out after every edit, the edits above do not: do it once for all of them, so
    // that going back and forth has a settled document to come back to.
    let mut layout = core_editor::layout::State::default();
    let mut passes = 0;
    let mut now = layers(&doc.g);
    loop {
        doc.person(|g| {
            g.apply_derived_layout_during(|g| compute_all_layouts(&mut layout, g, None))
                .expect("lays out");
        });
        passes += 1;
        let next = layers(&doc.g);
        let settled = next == now;
        now = next;
        if settled || passes == 6 {
            break;
        }
    }
    println!("the document settles after {passes} layout passes");
    let start = Instant::now();
    let middle = moments[moments.len() / 2].clone();
    back_to(
        &mut doc.log,
        &mut doc.editor,
        &mut doc.g,
        middle.0,
        "Back to here",
    )
    .expect("goes back");
    let back = start.elapsed();
    let differs = layers(&doc.g)
        .iter()
        .zip(&middle.1)
        .filter(|(a, b)| a != b)
        .count();
    doc.editor.undo_or_redo(&mut doc.g, false).expect("undoes");
    let again = layers(&doc.g);
    assert_eq!(again.len(), now.len());
    let unlike: Vec<String> = again
        .iter()
        .zip(&now)
        .filter(|(a, b)| a != b)
        .map(|(a, b)| {
            let fields = FIELD_NAMES
                .iter()
                .filter(|name| get(&a.1, name) != get(&b.1, name));
            format!("{} {:?}", a.0, fields.collect::<Vec<_>>())
        })
        .collect();
    assert!(
        unlike.is_empty(),
        "undo leaves {} layers: {:?}",
        unlike.len(),
        &unlike[..unlike.len().min(12)]
    );

    let start = Instant::now();
    let undone = undo_steps(
        &mut doc.log,
        &mut doc.editor,
        &mut doc.g,
        &steps,
        "Undo all",
    )
    .expect("undoes");
    let all = start.elapsed();

    println!(
        "gold-preview: {at_start} layers at the start, {} after {STEPS} steps\n\
         watching a call: {:.2} ms\n\
         opening: {:.1} ms; jump: {:.1} ms on average, {:.1} ms at most\n\
         back to here: {:.1} ms, {differs} layers laid out anew; undo of all steps: {:.1} ms, {} kept\n\
         memory: the log's first copy {:.1} MB, playback {:.1} MB",
        at_end,
        watching.as_secs_f64() * 1000.0 / STEPS as f64,
        opening.as_secs_f64() * 1000.0,
        total.as_secs_f64() * 1000.0 / f64::from(jumps),
        slowest.as_secs_f64() * 1000.0,
        back.as_secs_f64() * 1000.0,
        all.as_secs_f64() * 1000.0,
        undone.kept.len(),
        with_log - before,
        after_open - before_open,
    );
    if !cfg!(debug_assertions) {
        assert!(
            slowest < Duration::from_millis(100),
            "a jump took {slowest:?}"
        );
    }
}
