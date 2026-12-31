//! What the import of a page holds: the page once, however many elements lie around it.
#![cfg(target_os = "linux")]

use std::cell::RefCell;
use std::rc::Rc;

use core_html_import::{Options, design_document_to_scene_graph};
use scene_graph::scene::{Graph, IdGen};

/// The most memory the process has held so far, in MB.
fn peak() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("the status of the process");
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let kilobytes = line.and_then(|line| line.trim().strip_suffix(" kB"));
    let kilobytes = kilobytes.and_then(|number| number.trim().parse::<usize>().ok());
    kilobytes.expect("the peak") / 1024
}

fn import(around: usize, inside: usize) {
    let html = format!(
        "{}{}{}",
        "<div style=\"padding:1px\">".repeat(around),
        "<div style=\"width:9px;height:9px;background:red\"></div>".repeat(inside),
        "</div>".repeat(around)
    );
    let styled = dom_css_import::html_to_design_document(&html, None);
    let mut count = 0;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        count += 1;
        format!("9:{count}")
    }));
    let options = Options {
        page_name: None,
        available_families: None,
    };
    let graph = design_document_to_scene_graph(&styled, &options, ids).expect("the layers");
    assert!(graph.nodes().len() > inside);
}

#[test]
fn elements_around_a_page_hold_no_copies_of_it() {
    import(1, 3_000);
    let flat = peak();
    import(100, 3_000);
    let nested = peak();
    assert!(
        nested < flat * 2,
        "{flat} MB flat, {nested} MB in 100 elements"
    );
}
