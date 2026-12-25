//! `pairdraw-flows-rs`: runs YAML flows from `rust/parity/flows/` against the native app's
//! headless Slint window and compares the checkpoints with the TS Playwright recordings.
//!
//! Usage: `pairdraw-flows-rs [flow-id ...] [--out DIR] [--recordings DIR] [--flows DIR]`
//!        `pairdraw-flows-rs --dump <fixture>` prints the canonical document dump of a fixture.
//!        `pairdraw-flows-rs <flow-id> --shot <out.png> [--theme light|dark] [--size WxH]` runs a flow
//!        and writes the window as it ends, without comparing (`rust/tools/ui-shot.sh`).
//!
//! One line per flow: `<id>: pass` or `<id>: fail: <first differing checkpoint> ...`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pairdraw_desktop::open_headless;
use pairdraw_flows_rs::compare::{compare_flow, describe_step};
use pairdraw_flows_rs::dump::canonical_dump;
use pairdraw_flows_rs::flow::Flow;
use pairdraw_flows_rs::run::{document_snapshot, run_flow};
use slint::ComponentHandle as _;
use ui_theme::theme::AppTheme;

struct Options {
    out: PathBuf,
    recordings: PathBuf,
    flows: PathBuf,
    wanted: Vec<String>,
    dump: Option<PathBuf>,
    shot: Option<Shot>,
}

/// The picture of the window at the end of a flow.
struct Shot {
    out: PathBuf,
    theme: AppTheme,
    size: Option<(f32, f32)>,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn default_flows() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn parse_args() -> Result<Options, String> {
    let flows = default_flows();
    let mut options = Options {
        out: repo_root().join("rust/target/lanes/u0r-scratch/flows-out"),
        recordings: flows.join("recordings"),
        flows,
        wanted: Vec::new(),
        dump: None,
        shot: None,
    };
    let (mut theme, mut size) = (AppTheme::Dark, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => {
                options.out = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--out needs a directory".to_owned())?,
                );
            }
            "--recordings" => {
                options.recordings = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--recordings needs a directory".to_owned())?,
                );
            }
            "--flows" => {
                options.flows = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--flows needs a directory".to_owned())?,
                );
            }
            "--dump" => {
                options.dump = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--dump needs a fixture path".to_owned())?,
                ));
            }
            "--shot" => {
                let out = args
                    .next()
                    .ok_or_else(|| "--shot needs an output path".to_owned())?;
                options.shot = Some(Shot {
                    out: PathBuf::from(out),
                    theme: AppTheme::Dark,
                    size: None,
                });
            }
            "--theme" => {
                theme = args
                    .next()
                    .and_then(|name| AppTheme::from_name(&name))
                    .ok_or_else(|| "--theme needs light or dark".to_owned())?;
            }
            "--size" => {
                size = args.next().and_then(|value| {
                    let (width, height) = value.split_once('x')?;
                    Some((width.parse().ok()?, height.parse().ok()?))
                });
                if size.is_none() {
                    return Err("--size needs WxH".to_owned());
                }
            }
            "-h" | "--help" => {
                println!(
                    "usage: pairdraw-flows-rs [flow-id ...] [--out DIR] [--recordings DIR] [--flows DIR]"
                );
                println!("       pairdraw-flows-rs --dump <fixture>");
                std::process::exit(0);
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}"));
            }
            other => options.wanted.push(other.to_owned()),
        }
    }
    if let Some(shot) = &mut options.shot {
        (shot.theme, shot.size) = (theme, size);
    }
    Ok(options)
}

/// Writes the window as the flow left it, at 2x with the overlays, like `pairdraw-desktop --shot`.
fn write_shot(shot: &Shot) -> Result<(), String> {
    let shell = pairdraw_desktop::headless_shell().ok_or_else(|| "no window".to_owned())?;
    shell.borrow_mut().set_theme(shot.theme);
    if let (Some((width, height)), Some(window)) = (shot.size, pairdraw_desktop::headless_window())
    {
        window
            .window()
            .set_size(slint::LogicalSize::new(width, height));
    }
    let png = if pairdraw_desktop::headless_app().is_some() {
        pairdraw_desktop::snapshot_headless_with_overlays(2.0)?
    } else {
        pairdraw_desktop::snapshot_headless(2.0)?
    };
    fs::write(&shot.out, png).map_err(|error| format!("write {}: {error}", shot.out.display()))
}

/// A flow file and its parse: a file that does not parse fails on its own when it is run, and
/// keeps no other flow from running.
type Discovered = (String, PathBuf, Result<Flow, String>);

fn discover_flows(flows_root: &Path) -> Result<Vec<Discovered>, String> {
    let entries = fs::read_dir(flows_root)
        .map_err(|error| format!("read {}: {error}", flows_root.display()))?;
    let mut area_dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("read {}: {error}", flows_root.display()))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if matches!(name, "ts" | "recordings" | "rs") {
            continue;
        }
        area_dirs.push(path);
    }
    area_dirs.sort();
    let mut flows = Vec::new();
    for area in area_dirs {
        let mut files = Vec::new();
        for entry in
            fs::read_dir(&area).map_err(|error| format!("read {}: {error}", area.display()))?
        {
            let entry = entry.map_err(|error| format!("read {}: {error}", area.display()))?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("yaml") {
                files.push(path);
            }
        }
        files.sort();
        for path in files {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("read {}: {error}", path.display()))?;
            let source = path.to_string_lossy().into_owned();
            let flow = Flow::parse_yaml_text(&text, &source);
            flows.push((source, path, flow));
        }
    }
    Ok(flows)
}

fn dump_fixture(path: &Path) -> Result<(), String> {
    open_headless(&path.to_string_lossy(), 800.0, 600.0)?;
    let app = pairdraw_desktop::headless_app()
        .ok_or_else(|| "no headless document is open".to_owned())?;
    let raw = document_snapshot(&app.borrow())?;
    print!("{}", canonical_dump(&raw)?);
    Ok(())
}

fn run(options: Options) -> Result<bool, String> {
    if let Some(path) = options.dump {
        dump_fixture(&path)?;
        return Ok(true);
    }
    let discovered = discover_flows(&options.flows)?;
    let wanted: BTreeSet<&str> = options.wanted.iter().map(String::as_str).collect();
    let selected: Vec<Discovered> = if wanted.is_empty() {
        discovered
    } else {
        discovered
            .into_iter()
            .filter(|(_, path, flow)| {
                let stem = path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or_default();
                let id = flow.as_ref().map_or("", |flow| flow.id.as_str());
                let short = id.split('/').nth(1).unwrap_or_default();
                wanted.contains(id) || wanted.contains(stem) || wanted.contains(short)
            })
            .collect()
    };
    if selected.is_empty() {
        return Err(format!("no flow files match {:?}", options.wanted));
    }
    let mut all_pass = true;
    for (source, _, flow) in &selected {
        let flow = match flow {
            Ok(flow) => flow,
            Err(error) => {
                all_pass = false;
                println!("{source}: fail: parse: {error}");
                continue;
            }
        };
        let out_dir = options.out.join(&flow.id);
        let ts_dir = options.recordings.join(&flow.id);
        let ran = run_flow(flow, &options.flows, &out_dir);
        if let Some(shot) = &options.shot {
            write_shot(shot)?;
            if ran.is_ok() {
                println!("{}: picture {}", flow.id, shot.out.display());
                continue;
            }
        }
        match ran {
            Err(error) => {
                all_pass = false;
                if error.step_index == 0 {
                    println!("{}: fail: setup: {}", flow.id, error.message);
                } else {
                    let description = flow
                        .steps
                        .get(error.step_index - 1)
                        .map(describe_step)
                        .unwrap_or_default();
                    println!(
                        "{}: fail: step {} ({}): {}",
                        flow.id, error.step_index, description, error.message
                    );
                }
            }
            Ok(_) => match compare_flow(flow, &ts_dir, &out_dir) {
                Ok(()) => println!("{}: pass", flow.id),
                Err(difference) => {
                    all_pass = false;
                    let step = difference
                        .step_index
                        .and_then(|index| flow.steps.get(index - 1).map(describe_step))
                        .map(|description| {
                            format!(
                                " at step {} ({}):",
                                difference.step_index.unwrap_or_default(),
                                description
                            )
                        })
                        .unwrap_or_default();
                    println!(
                        "{}: fail: {}{} {}",
                        flow.id, difference.checkpoint, step, difference.detail
                    );
                }
            },
        }
    }
    Ok(all_pass)
}

fn main() -> ExitCode {
    // The native app draws emoji from the platform's own emoji font (ADR-049), as the browser
    // the TS flow recordings were captured in does (its 2D canvas).
    core_font_host::set_platform_emoji_enabled(true);
    let options = match parse_args() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    match run(options) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
