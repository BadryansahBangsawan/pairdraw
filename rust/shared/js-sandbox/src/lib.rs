//! The one internal, sandboxed JavaScript engine (ADR-019), for ELK first.
//!
//! The engine is QuickJS through `rquickjs`, with no script loading, no network, no filesystem and
//! no user input beyond the graph handed to [`Sandbox::elk_layout`]. It runs `layout()` on the
//! vendored elkjs 0.12.0 bundle (`vendor/elk/elk.bundled.js`, exactly the installed file) and
//! returns the result as JSON text. `Math` is replaced by [`ferrigura_jsmath::node`], which
//! computes V8 13.6's numbers bit for bit, so elkjs gets the same answers it gets under Node.
//!
//! Every call runs under a memory limit (QuickJS's allocator fails above it) and an optional time
//! limit (an interrupt handler stops the interpreter).
//!
//! ```no_run
//! use js_sandbox::{Limits, Sandbox};
//! use std::time::Duration;
//!
//! let sandbox = Sandbox::new(Limits::default())?;
//! let graph = r#"{"id":"root","children":[{"id":"a","width":10,"height":10}]}"#;
//! let result = sandbox.elk_layout(graph, Some(Duration::from_secs(10)))?;
//! # Ok::<(), js_sandbox::SandboxError>(())
//! ```

pub mod lezer;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use engine::Engine;

/// A host entry's callback: `(name, args_json) -> reply_json`.
pub type HostCallback = Box<dyn FnMut(&str, &str) -> Result<String, String>>;

/// A value a [`BytesCallback`] gives back.
pub enum HostValue {
    /// A `Uint8Array`.
    Bytes(Vec<u8>),
    /// A binary string, one character per byte.
    Binary(Vec<u8>),
    Number(f64),
}

/// A host entry's callback for data: `(name, bytes, numbers)`, where a binary string arrives as
/// its bytes. `None` makes `__host_bytes` answer `null`, on which the script goes its own way.
pub type BytesCallback = Box<dyn FnMut(&str, &[u8], &[f64]) -> Option<HostValue>>;

mod design_jsx;
mod engine;
mod harness;
mod jsx;
mod jsx_baked;
mod jsx_helpers;
mod source_parse;
mod tailwind;

/// What one sandbox may use. The default allows a large diagram and stops runaway scripts.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Bytes QuickJS may allocate in total; 0 leaves it unlimited.
    pub memory_bytes: usize,
    /// Bytes of native stack; QuickJS's own default is too small for deep ELK graphs.
    pub stack_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_bytes: 512 << 20,
            stack_bytes: 8 << 20,
        }
    }
}

/// Why a sandbox or a layout failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxError {
    /// The engine could not start (QuickJS, or parsing the bundle).
    Engine(String),
    /// The time limit stopped the layout.
    Timeout,
    /// The memory limit stopped the layout.
    OutOfMemory,
    /// elkjs failed the layout, with its message.
    Layout(String),
}

impl std::fmt::Display for SandboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Engine(message) => write!(f, "engine: {message}"),
            Self::Timeout => write!(f, "time limit reached"),
            Self::OutOfMemory => write!(f, "memory limit reached"),
            Self::Layout(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for SandboxError {}

/// What runs on the thread of the engine.
type Job = Box<dyn FnOnce(&Engine) + Send>;

/// What the thread of the engine asks of the thread that called it, and its answer.
enum Said<T> {
    Call(String, String, Sender<Result<String, String>>),
    Bytes(String, Vec<u8>, Vec<f64>, Sender<Option<HostValue>>),
    Done(T),
}

/// One QuickJS runtime with the elkjs bundle loaded; keep it and call [`Self::elk_layout`] again.
///
/// It runs on a thread of its own. QuickJS ends a script that calls itself too deep only by the bytes of stack it may
/// use, so the thread has to have more than that; the caller's may have less, as the first thread of a Mac app does.
pub struct Sandbox {
    jobs: Sender<Job>,
}

/// The least stack of an engine's thread. The Rust side of a script calls itself once per level too.
const STACK: usize = 64 << 20;

impl Sandbox {
    /// Starts the engine and loads the bundle. This is the slow part (compile plus evaluate);
    /// every layout after it runs on the same runtime.
    pub fn new(limits: Limits) -> Result<Self, SandboxError> {
        let (jobs, asked) = channel::<Job>();
        let (tell, started) = channel();
        std::thread::Builder::new()
            .name("pairdraw-script".to_owned())
            .stack_size(STACK.max(limits.stack_bytes.saturating_mul(2)))
            .spawn(move || {
                let engine = match Engine::new(limits) {
                    Ok(engine) => engine,
                    Err(error) => {
                        let _ = tell.send(Err(error));
                        return;
                    }
                };
                let _ = tell.send(Ok(()));
                for job in asked {
                    job(&engine);
                }
            })
            .map_err(|error| SandboxError::Engine(error.to_string()))?;
        started.recv().unwrap_or_else(|_| Err(stopped()))?;
        Ok(Self { jobs })
    }

    /// Runs `job` on the engine and waits for it; meanwhile `callback` and `bytes` answer here what its script asks.
    fn run<T: Send + 'static>(
        &self,
        mut callback: HostCallback,
        mut bytes: BytesCallback,
        job: impl FnOnce(&Engine, HostCallback, BytesCallback) -> Result<T, SandboxError>
        + Send
        + 'static,
    ) -> Result<T, SandboxError> {
        let (tell, told) = channel();
        let sent = self.jobs.send(Box::new(move |engine| {
            let (calls, data) = (tell.clone(), tell.clone());
            let result = job(
                engine,
                Box::new(move |name, args| {
                    ask(&calls, |answer| {
                        Said::Call(name.to_owned(), args.to_owned(), answer)
                    })
                    .unwrap_or_else(|| Err("The caller is gone".to_owned()))
                }),
                Box::new(move |name, bytes, numbers| {
                    ask(&data, |answer| {
                        Said::Bytes(name.to_owned(), bytes.to_vec(), numbers.to_vec(), answer)
                    })
                    .flatten()
                }),
            );
            let _ = tell.send(Said::Done(result));
        }));
        sent.map_err(|_| stopped())?;
        loop {
            match told.recv() {
                Ok(Said::Call(name, args, answer)) => {
                    let _ = answer.send(callback(&name, &args));
                }
                Ok(Said::Bytes(name, data, numbers, answer)) => {
                    let _ = answer.send(bytes(&name, &data, &numbers));
                }
                Ok(Said::Done(result)) => return result,
                Err(_) => return Err(stopped()),
            }
        }
    }

    /// [`Self::run`] for a script that asks nothing.
    fn run_alone<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Engine) -> Result<T, SandboxError> + Send + 'static,
    ) -> Result<T, SandboxError> {
        self.run(
            Box::new(|name, _| Err(format!("nothing answers {name}"))),
            Box::new(|_, _, _| None),
            move |engine, _, _| job(engine),
        )
    }

    /// Lays `graph_json` out with ELK and returns its result as JSON text. `timeout` is the
    /// wall-clock limit for this call only.
    pub fn elk_layout(
        &self,
        graph_json: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let graph_json = graph_json.to_owned();
        self.run_alone(move |engine| engine.elk_layout(&graph_json, timeout))
    }

    /// Runs the Rust transform adapter and returns `{"ok": code}` or `{"error": message}` as
    /// JSON text.
    pub fn transform_design_jsx_expression(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let source = source.to_owned();
        self.run_alone(move |engine| engine.transform_design_jsx_expression(&source, timeout))
    }

    /// Runs the Rust transform adapter's program form and returns
    /// `{"ok": {"code", "lineOffset"}}` or `{"error": message}` as JSON text.
    pub fn transform_design_jsx_program(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let source = source.to_owned();
        self.run_alone(move |engine| engine.transform_design_jsx_program(&source, timeout))
    }

    /// Builds the component, evaluates it with the host `h` and resolves the element tree;
    /// returns `{"ok": {"tree", "warnings"}}` or `{"error": message}` as JSON text. `seed`
    /// replaces the harness's `crypto.getRandomValues`; a real call leaves it to the sandbox.
    pub fn render_design_jsx(
        &self,
        source: &str,
        seed: Option<f64>,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let source = source.to_owned();
        self.run_alone(move |engine| engine.render_design_jsx(&source, seed, timeout))
    }

    /// Transforms a JSX/TSX source with sucrase and parses it with acorn, returning the ESTree
    /// program as JSON. Only those two third-party tools run here; the reader traversal is Rust.
    pub fn parse_jsx_source(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let source = source.to_owned();
        self.run_alone(move |engine| engine.parse_jsx_source(&source, timeout))
    }

    /// Compiles Tailwind v4 utilities the way `export/bundle.ts` does: theme, the document's
    /// token CSS, then the utilities sheet, with the candidate classes.
    pub fn compile_tailwind_standalone(
        &self,
        token_css: &str,
        classes_json: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let token_css = token_css.to_owned();
        let classes_json = classes_json.to_owned();
        self.run_alone(move |engine| {
            engine.compile_tailwind_standalone(&token_css, &classes_json, timeout)
        })
    }

    /// Compiles Tailwind v4 utilities with the vendored `compile` and returns the CSS text.
    /// `classes_json` is the JSON list of candidate class names; `css` is the stylesheet text
    /// (`@import "tailwindcss";` plus any document CSS).
    pub fn compile_tailwind(
        &self,
        css: &str,
        classes_json: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let css = css.to_owned();
        let classes_json = classes_json.to_owned();
        self.run_alone(move |engine| engine.compile_tailwind(&css, &classes_json, timeout))
    }

    /// Runs a vendored JS entry point (`globalThis.__host_entry(input)`) whose `__host_call`
    /// invokes `callback(name, args_json) -> reply_json`. The entry returns JSON text; a callback
    /// error is remembered and returned as `{"error": message}`, so a Rust builder can word it
    /// exactly as the original does.
    pub fn run_host_entry(
        &self,
        bundle: &str,
        input: &str,
        callback: HostCallback,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let bundle = bundle.to_owned();
        let input = input.to_owned();
        self.run(
            callback,
            Box::new(|_, _, _| None),
            move |engine, callback, _| engine.run_host_entry(&bundle, &input, callback, timeout),
        )
    }

    /// As [`Self::run_host_entry`], for an entry point that returns a promise (the PDF export's
    /// `__host_entry` awaits svg2pdf). The reply is the resolved JSON text.
    pub fn run_host_entry_async(
        &self,
        bundle: &str,
        input: &str,
        callback: HostCallback,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.run_host_entry_async_with_bytes(
            bundle,
            input,
            callback,
            Box::new(|_, _, _| None),
            timeout,
        )
    }

    /// As [`Self::run_host_entry_async`], with a `__host_bytes(name, data, numbers)` that hands
    /// typed arrays and binary strings to `bytes` without a detour through JSON.
    pub fn run_host_entry_async_with_bytes(
        &self,
        bundle: &str,
        input: &str,
        callback: HostCallback,
        bytes: BytesCallback,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        let bundle = bundle.to_owned();
        let input = input.to_owned();
        self.run(callback, bytes, move |engine, callback, bytes| {
            engine.run_host_entry_async_with_bytes(&bundle, &input, callback, bytes, timeout)
        })
    }
}

/// Asks the thread that called, and waits for its answer.
fn ask<T, A>(calls: &Sender<Said<T>>, what: impl FnOnce(Sender<A>) -> Said<T>) -> Option<A> {
    let (answer, answered): (Sender<A>, Receiver<A>) = channel();
    calls.send(what(answer)).ok()?;
    answered.recv().ok()
}

fn stopped() -> SandboxError {
    SandboxError::Engine("the script engine stopped".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY: &str = r#"{"id":"root","layoutOptions":{"elk.algorithm":"rectpacking"},"children":[{"id":"a","width":100,"height":50},{"id":"b","width":80,"height":40}]}"#;

    #[test]
    fn lays_a_tiny_graph_out() {
        let sandbox = Sandbox::new(Limits::default()).expect("sandbox");
        let text = sandbox
            .elk_layout(TINY, Some(Duration::from_secs(10)))
            .expect("layout");
        assert!(text.starts_with(r#"{"ok":"#), "{text}");
        assert!(text.contains(r#""x":15"#), "{text}");
        assert!(text.contains(r#""height":135"#), "{text}");
    }

    #[test]
    fn stops_a_layout_at_the_time_limit() {
        let sandbox = Sandbox::new(Limits::default()).expect("sandbox");
        let error = sandbox
            .elk_layout(TINY, Some(Duration::ZERO))
            .expect_err("time limit");
        assert_eq!(error, SandboxError::Timeout);
    }

    #[test]
    fn reports_an_out_of_memory() {
        let limits = Limits {
            memory_bytes: 4 << 20,
            stack_bytes: 1 << 20,
        };
        // Four megabytes load the bundle but cannot lay anything out; either step reports it.
        let error = match Sandbox::new(limits) {
            Ok(sandbox) => sandbox
                .elk_layout(TINY, Some(Duration::from_secs(10)))
                .expect_err("memory limit"),
            Err(error) => error,
        };
        assert_eq!(error, SandboxError::OutOfMemory);
    }
}
