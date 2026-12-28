//! The commands of `cases/*.jsonl` print and send what the TypeScript CLI did (`record.ts`).

mod support;

use serde_json::Value;

fn replay(group: &str) {
    let file = format!("{}/tests/cases/{group}.jsonl", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&file).expect("a recording");
    let mut differ = Vec::new();
    for line in text.lines() {
        let case: Value = serde_json::from_str(line).expect("a recorded case");
        if let Err(difference) = support::replay(&case) {
            differ.push(difference);
        }
    }
    let total = text.lines().count();
    assert!(total > 0, "{group} has no case");
    assert!(
        differ.is_empty(),
        "{} of {total} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

#[test]
fn info_names_what_the_reader_could_not_use() {
    replay("info");
}

#[test]
fn analyze_prints_text() {
    replay("analyze");
}

#[test]
fn lint_lists_rules_and_runs_one() {
    replay("lint");
}

#[test]
fn design_memory_is_reported() {
    replay("design-memory");
}

#[test]
fn diff_compares_and_patches_layers() {
    replay("diff");
}

#[test]
fn commands_reach_the_running_app() {
    replay("app");
}

#[test]
fn a_library_reads_the_images_beside_it() {
    replay("pen");
}

#[test]
fn tailwind_styles_html_and_images_become_files() {
    replay("html");
}

/// Renders at each width, the design memory against a base revision, and the settings file.
#[test]
fn check() {
    replay("check");
}

#[test]
fn tools_run_on_a_file() {
    replay("tools");
}

/// What a later command of the same session reads back.
#[test]
fn tools_change_the_layers() {
    replay("edits");
}
