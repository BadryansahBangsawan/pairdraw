//! The Rust `pairdraw` CLI. It parses and checks arguments as the TS CLI does (citty plus the
//! CLI's own wrappers) and runs the commands whose engine is in Rust; a command that needs an
//! engine piece not wired yet falls back to the original, unless `PAIRDRAW_RUST_ONLY` is set,
//! which makes it fail with exit code 70 instead (to measure what Rust answers alone).

mod analyze_text;
mod app;
mod app_commands;
mod check;
mod citty;
mod cmds;
mod diff;
mod diff_patch;
mod doc;
mod font_assets;
mod fsx;
mod graph_tools;
mod jsjson;
mod original;
mod reads;
mod responsive;
mod rpc;
mod session;
mod shell_terminal;
mod spec;
mod token_files;
mod tools;

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use citty::Error;

/// Rust's own memory. The system's allocator keeps most of what opening a large file needed for
/// a moment, and takes longer (ADR-075).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// What the CLI printed, written out only once the command finished in Rust.
#[derive(Default)]
pub struct Out {
    stdout: String,
    stderr: String,
    /// Write every line through at once: the interactive shell shows its output while it runs.
    pub stream: bool,
}

impl Out {
    /// `console.log(text)`.
    pub fn line(&mut self, text: &str) {
        if self.stream {
            self.write_stdout(&format!("{text}\n"));
            return;
        }
        self.stdout.push_str(text);
        self.stdout.push('\n');
    }

    /// `writeStdout(text)`.
    pub fn stdout_raw(&mut self, text: &str) {
        if self.stream {
            self.write_stdout(text);
            return;
        }
        self.stdout.push_str(text);
    }

    fn write_stdout(&mut self, text: &str) {
        use std::io::Write as _;
        let mut stdout = std::io::stdout();
        let _ = stdout.write_all(text.as_bytes());
        let _ = stdout.flush();
    }

    /// `printJSON`: two-space JSON and a newline.
    pub fn json(&mut self, value: &serde_json::Value) {
        self.line(&jsjson::pretty(value));
    }

    /// `console.error(fail(message))`.
    /// `console.error(text)`.
    pub fn err_line(&mut self, text: &str) {
        if self.stream {
            use std::io::Write as _;
            let mut stderr = std::io::stderr();
            let _ = stderr.write_all(format!("{text}\n").as_bytes());
            let _ = stderr.flush();
            return;
        }
        self.stderr.push_str(text);
        self.stderr.push('\n');
    }

    pub fn fail(&mut self, message: &str) {
        self.stderr.push_str(&format!("✗ {message}\n"));
    }
}

pub enum Outcome {
    Exit(u8),
    /// `printError(message)` and this exit code.
    Fail(String, u8),
    /// Not answered in Rust yet; the reason names the missing piece.
    Decline(String),
}

const VERSION: &str = "0.22.5";

/// The message of a layout refused for its depth (`layout.ts:436`) in the reason of a read that
/// failed: the TS CLI fails on the same document with the same message.
fn refused_layout(reason: &str) -> Option<&str> {
    let (_, message) = reason.split_once("RangeError: ")?;
    message
        .starts_with("Layers nest more than ")
        .then_some(message)
}

fn cli(argv: &[String], out: &mut Out) -> Outcome {
    let raw = citty::with_stdin_values(argv);
    let root = spec::root();
    let help = raw.iter().any(|a| a == "--help" || a == "-h");
    if help || (raw.len() == 1 && raw[0] == "--version") {
        if help {
            let (cmd, parent) = citty::usage_target(root, &raw);
            let usage = citty::render_usage(cmd, parent);
            out.stdout
                .push_str(&citty::consola_log(&format!("{usage}\n")));
        } else {
            out.stdout.push_str(&citty::consola_log(VERSION));
        }
        return Outcome::Exit(0);
    }
    match citty::run_command(root, &raw, &mut |ctx| cmds::run(ctx, out)) {
        Ok(Outcome::Fail(message, code)) => {
            out.fail(&message);
            Outcome::Exit(code)
        }
        Ok(outcome) => outcome,
        Err(Error::Decline(reason)) => match refused_layout(&reason) {
            Some(message) => {
                out.fail(message);
                Outcome::Exit(1)
            }
            None => Outcome::Decline(reason),
        },
        Err(error) => {
            if let Error::Cli(_, "E_NO_COMMAND") = error {
                let (cmd, parent) = citty::usage_target(root, &raw);
                let usage = citty::render_usage(cmd, parent);
                out.line(&usage);
            }
            out.fail(error.message());
            Outcome::Exit(1)
        }
    }
}

fn shape_text(data: &[u8], text: &str) -> Option<Vec<u16>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let glyphs = core_font_host::shape_segment_data(
        data,
        &[],
        &units,
        &core_font_host::ShapingOptions::default(),
    )?;
    Some(glyphs.iter().map(|glyph| glyph.id).collect())
}

fn glyph_outline(
    data: &[u8],
    variations: &[(String, f64)],
    glyph: u16,
) -> Option<core_editor::e10::GlyphOutline> {
    let commands = core_font_host::glyph_outline_data(data, variations, glyph)?;
    Some(core_editor::e10::GlyphOutline {
        upem: core_font_host::font_units_per_em_data(data),
        commands: commands
            .into_iter()
            .map(|command| core_editor::e10::GlyphCommand {
                kind: command.kind,
                coords: command.coords,
                count: command.count,
            })
            .collect(),
    })
}

/// The process font host's loaded face as the E10 estimate's shared handle.
fn process_face(family: &str, style: &str) -> Option<core_editor::e10::FontData> {
    core_font_host::process_loaded_data(family, style).map(|data| match data {
        core_font_host::FontData::Static(bytes) => core_editor::e10::FontData::Static(bytes),
        core_font_host::FontData::Owned(bytes) => core_editor::e10::FontData::Owned(bytes),
    })
}

fn random_uuid_bytes() -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).expect("the OS random source");
    bytes
}

/// The stack the command runs on. The document readers and the layout pass recurse per nested
/// layer, as the reference does, so the main thread's 8 MB ends before their own depth checks.
const STACK_BYTES: usize = 1 << 30;

fn main() -> ExitCode {
    let command = std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(run)
        .expect("the command's thread starts");
    match command.join() {
        Ok(code) => code,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

fn run() -> ExitCode {
    scene_graph::scene::uuid::use_random_uuids(random_uuid_bytes);
    if let Err(error) = core_font_host::FontHost::configure_web_fonts_from_env() {
        eprintln!("{error}");
        return ExitCode::from(1);
    }
    core_editor::e10::set_material_symbols_hooks(shape_text, glyph_outline);
    core_editor::e10::set_process_face_source(process_face);
    core_font_host::set_process_font_reset_hook(core_editor::e10::reset_parsed_font_cache);
    core_editor::e10::set_js_runtime(core_editor::e10::JsRuntime::Bun);
    original::report_fallbacks();
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    if std::env::var_os("RUST_ANYTHING_MODE").is_some_and(|mode| mode == "old") {
        return original::run(&argv);
    }
    let args: Option<Vec<String>> = argv.iter().map(|a| a.to_str().map(String::from)).collect();
    let mut out = Out::default();
    let outcome = match &args {
        Some(args) => cli(args, &mut out),
        None => Outcome::Decline("argument is not UTF-8".into()),
    };
    match outcome {
        Outcome::Exit(code) | Outcome::Fail(_, code) => {
            let _ = std::io::stdout().write_all(out.stdout.as_bytes());
            let _ = std::io::stderr().write_all(out.stderr.as_bytes());
            ExitCode::from(code)
        }
        Outcome::Decline(reason) => {
            if std::env::var_os("PAIRDRAW_RUST_ONLY").is_some() {
                eprintln!("✗ Not ported to Rust yet: {reason}");
                return ExitCode::from(70);
            }
            original::run(&argv)
        }
    }
}
