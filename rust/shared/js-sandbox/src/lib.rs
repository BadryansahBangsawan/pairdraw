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

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rquickjs::{Context, Ctx, Function, Object, Promise, Runtime, String as JsString};

mod harness;
mod jsx;

const ELK_BUNDLE: &str = include_str!("../vendor/elk/elk.bundled.js.txt");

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

/// One QuickJS runtime with the elkjs bundle loaded; keep it and call [`Self::elk_layout`] again.
pub struct Sandbox {
    #[expect(
        dead_code,
        reason = "the runtime must outlive the context it was made for"
    )]
    runtime: Runtime,
    context: Context,
    /// Microseconds since the epoch when the running call must stop; 0 is no limit.
    deadline: Arc<AtomicU64>,
    /// Whether the Design JSX bundle is loaded; it loads on the first call that needs it.
    jsx_loaded: Cell<bool>,
}

impl Sandbox {
    /// Starts the engine and loads the bundle. This is the slow part (compile plus evaluate);
    /// every layout after it runs on the same runtime.
    pub fn new(limits: Limits) -> Result<Self, SandboxError> {
        let runtime = Runtime::new().map_err(engine)?;
        if limits.memory_bytes > 0 {
            runtime.set_memory_limit(limits.memory_bytes);
        }
        if limits.stack_bytes > 0 {
            runtime.set_max_stack_size(limits.stack_bytes);
        }
        let deadline = Arc::new(AtomicU64::new(0));
        let expired = Arc::clone(&deadline);
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let deadline = expired.load(Ordering::Relaxed);
            deadline != 0 && now_micros() > deadline
        })));
        let context = Context::full(&runtime).map_err(engine)?;
        let mut source = String::with_capacity(
            harness::PRELUDE.len() + ELK_BUNDLE.len() + harness::POSTLUDE.len(),
        );
        source.push_str(harness::PRELUDE);
        source.push_str(ELK_BUNDLE);
        source.push_str(harness::POSTLUDE);
        context
            .with(
                |ctx| match ctx.eval::<(), _>(source).and_then(|()| patch_math(&ctx)) {
                    Ok(()) => Ok(()),
                    Err(error) => Err(SandboxError::Engine(format!(
                        "{error}: {}",
                        caught_message(&ctx)
                    ))),
                },
            )
            .map_err(|error| match error {
                SandboxError::Engine(message) if message.contains("out of memory") => {
                    SandboxError::OutOfMemory
                }
                other => other,
            })?;
        Ok(Self {
            runtime,
            context,
            deadline,
            jsx_loaded: Cell::new(false),
        })
    }

    /// Lays `graph_json` out with ELK and returns its result as JSON text. `timeout` is the
    /// wall-clock limit for this call only.
    pub fn elk_layout(
        &self,
        graph_json: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let result = self.context.with(|ctx| self.layout_in(&ctx, graph_json));
        self.deadline.store(0, Ordering::Relaxed);
        if result.is_err() && self.expired() {
            return Err(SandboxError::Timeout);
        }
        result
    }

    /// Runs `transformDesignJSXExpression` on the vendored design-jsx modules and returns
    /// `{"ok": code}` or `{"error": message}` as JSON text.
    pub fn transform_design_jsx_expression(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.jsx_call("__transform_design_jsx_expression", source, None, timeout)
    }

    /// Runs `transformDesignJSXProgram` and returns `{"ok": {"code", "lineOffset"}}` or
    /// `{"error": message}` as JSON text.
    pub fn transform_design_jsx_program(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.jsx_call("__transform_design_jsx_program", source, None, timeout)
    }

    /// Builds a component with `buildComponent`, renders it with mini-react and resolves the
    /// `TreeNode`; returns `{"ok": {"tree", "warnings"}}` or `{"error": message}` as JSON text.
    /// `seed` replaces the sandbox's `crypto.getRandomValues`, which a shader helper draws its
    /// image id from; recordings pass a fixed seed, a real call leaves it to the sandbox.
    pub fn render_design_jsx(
        &self,
        source: &str,
        seed: Option<f64>,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.jsx_call(
            "__render_design_jsx",
            source,
            Some(seed.unwrap_or_else(entropy_seed)),
            timeout,
        )
    }

    /// Calls one Design JSX entry point with `source` as its JSON string argument.
    fn jsx_call(
        &self,
        entry: &str,
        source: &str,
        seed: Option<f64>,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.ensure_jsx()?;
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let result = self.context.with(|ctx| {
            let input = JsString::from_str(ctx.clone(), source).map_err(engine)?;
            ctx.globals().set("__jsx_input", input).map_err(engine)?;
            let call = match seed {
                Some(seed) => {
                    ctx.globals().set("__jsx_seed", seed).map_err(engine)?;
                    format!("{entry}(__jsx_input, __jsx_seed)")
                }
                None => format!("{entry}(__jsx_input)"),
            };
            ctx.eval::<String, _>(call)
                .map_err(|error| settle_error(self, format!("{error}: {}", caught_message(&ctx))))
        });
        self.deadline.store(0, Ordering::Relaxed);
        if result.is_err() && self.expired() {
            return Err(SandboxError::Timeout);
        }
        result
    }

    /// Loads the bundled design-jsx modules on first use.
    fn ensure_jsx(&self) -> Result<(), SandboxError> {
        if self.jsx_loaded.get() {
            return Ok(());
        }
        let source = jsx::source();
        let result = self.context.with(|ctx| {
            ctx.eval::<(), _>(source)
                .map_err(|error| SandboxError::Engine(format!("{error}: {}", caught_message(&ctx))))
        });
        if result.is_ok() {
            self.jsx_loaded.set(true);
        }
        result
    }

    fn expired(&self) -> bool {
        let deadline = self.deadline.load(Ordering::Relaxed);
        deadline != 0 && now_micros() > deadline
    }

    fn layout_in(&self, ctx: &Ctx<'_>, graph_json: &str) -> Result<String, SandboxError> {
        let input = JsString::from_str(ctx.clone(), graph_json).map_err(engine)?;
        ctx.globals().set("__elk_input", input).map_err(engine)?;
        let promise: Promise = ctx
            .eval("__elk_layout(__elk_input)")
            .map_err(|error| settle_error(self, format!("{error}: {}", caught_message(ctx))))?;
        // `finish` runs the queued jobs and settles the promise. elkjs's in-place worker
        // resolves on that queue; an interrupt inside a job stops with the time limit's error.
        promise
            .finish::<String>()
            .map_err(|error| settle_error(self, error))
    }
}

fn patch_math<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<()> {
    let math: Object<'js> = ctx.globals().get("Math")?;
    math.set(
        "sin",
        Function::new(ctx.clone(), ferrigura_jsmath::node::sin)?,
    )?;
    math.set(
        "cos",
        Function::new(ctx.clone(), ferrigura_jsmath::node::cos)?,
    )?;
    math.set(
        "tan",
        Function::new(ctx.clone(), ferrigura_jsmath::node::tan)?,
    )?;
    math.set(
        "asin",
        Function::new(ctx.clone(), ferrigura_jsmath::node::asin)?,
    )?;
    math.set(
        "acos",
        Function::new(ctx.clone(), ferrigura_jsmath::node::acos)?,
    )?;
    math.set(
        "atan",
        Function::new(ctx.clone(), ferrigura_jsmath::node::atan)?,
    )?;
    math.set(
        "atan2",
        Function::new(ctx.clone(), ferrigura_jsmath::node::atan2)?,
    )?;
    math.set(
        "log",
        Function::new(ctx.clone(), ferrigura_jsmath::node::log)?,
    )?;
    math.set(
        "log10",
        Function::new(ctx.clone(), ferrigura_jsmath::node::log10)?,
    )?;
    math.set(
        "pow",
        Function::new(ctx.clone(), ferrigura_jsmath::node::pow)?,
    )?;
    math.set(
        "hypot",
        Function::new(ctx.clone(), ferrigura_jsmath::node::hypot)?,
    )?;
    Ok(())
}

fn caught_message(ctx: &Ctx<'_>) -> String {
    let value = ctx.catch();
    if let Some(exception) = value.as_exception() {
        return exception
            .message()
            .unwrap_or_else(|| "exception".to_owned());
    }
    value
        .as_string()
        .and_then(|text| text.to_string().ok())
        .unwrap_or_else(|| "exception".to_owned())
}

fn engine(error: impl std::fmt::Display) -> SandboxError {
    SandboxError::Engine(error.to_string())
}

/// A per-call seed for helpers that draw ids; recordings pass their own fixed seed instead.
fn entropy_seed() -> f64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    static CALLS: AtomicU64 = AtomicU64::new(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(now_micros());
    hasher.write_u64(CALLS.fetch_add(1, Ordering::Relaxed));
    (hasher.finish() % 0x1_0000_0000) as f64
}

fn settle_error(sandbox: &Sandbox, error: impl std::fmt::Display) -> SandboxError {
    if sandbox.expired() {
        return SandboxError::Timeout;
    }
    let message = error.to_string();
    if message.contains("out of memory") {
        return SandboxError::OutOfMemory;
    }
    SandboxError::Engine(message)
}

fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn deadline_of(timeout: Option<Duration>) -> u64 {
    match timeout {
        Some(limit) => {
            now_micros().saturating_add(u64::try_from(limit.as_micros()).unwrap_or(u64::MAX))
        }
        None => 0,
    }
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
