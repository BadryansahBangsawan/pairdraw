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

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rquickjs::{
    Context, Ctx, Function, IntoJs, Object, Promise, Runtime, String as JsString, TypedArray, Value,
};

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
mod harness;
mod jsx;
mod jsx_baked;
mod jsx_helpers;
mod source_parse;
mod tailwind;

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
    source_loaded: Cell<bool>,
    tailwind_loaded: Cell<bool>,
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
            source_loaded: Cell::new(false),
            tailwind_loaded: Cell::new(false),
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

    /// Runs the Rust transform adapter and returns `{"ok": code}` or `{"error": message}` as
    /// JSON text.
    pub fn transform_design_jsx_expression(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.jsx_run(timeout, |ctx| {
            match design_jsx::transform_expression(&ctx, source) {
                Ok(code) => Ok(format!("{{\"ok\":{}}}", quote(&code))),
                Err(message) => Ok(design_jsx::error_reply(&message)),
            }
        })
    }

    /// Runs the Rust transform adapter's program form and returns
    /// `{"ok": {"code", "lineOffset"}}` or `{"error": message}` as JSON text.
    pub fn transform_design_jsx_program(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.jsx_run(
            timeout,
            |ctx| match design_jsx::transform_design_jsx_program(&ctx, source) {
                Ok((code, offset)) => Ok(format!(
                    "{{\"ok\":{{\"code\":{},\"lineOffset\":{offset}}}}}",
                    quote(&code)
                )),
                Err(message) => Ok(design_jsx::error_reply(&message)),
            },
        )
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
        let seed = seed.unwrap_or_else(entropy_seed);
        self.jsx_run(timeout, |ctx| {
            if let Err(error) = design_jsx::register(&ctx) {
                return Ok(design_jsx::error_reply(&error));
            }
            match design_jsx::render(&ctx, source, Some(seed)) {
                Ok(reply) => Ok(reply),
                Err(message) => Ok(design_jsx::error_reply(&clean_engine_error(&message))),
            }
        })
    }

    /// Transforms a JSX/TSX source with sucrase and parses it with acorn, returning the ESTree
    /// program as JSON. Only those two third-party tools run here; the reader traversal is Rust.
    pub fn parse_jsx_source(
        &self,
        source: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.ensure_source_parse()?;
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let result = self.context.with(|ctx| {
            let input = JsString::from_str(ctx.clone(), source).map_err(engine)?;
            ctx.globals()
                .set("__jsx_source_input", input)
                .map_err(engine)?;
            ctx.eval::<String, _>(source_parse::PARSE)
                .map_err(|error| SandboxError::Engine(format!("{error}: {}", caught_message(&ctx))))
        });
        self.deadline.store(0, Ordering::Relaxed);
        if self.expired() {
            return Err(SandboxError::Timeout);
        }
        result
    }

    /// Compiles Tailwind v4 utilities the way `export/bundle.ts` does: theme, the document's
    /// token CSS, then the utilities sheet, with the candidate classes.
    pub fn compile_tailwind_standalone(
        &self,
        token_css: &str,
        classes_json: &str,
        timeout: Option<Duration>,
    ) -> Result<String, SandboxError> {
        self.ensure_tailwind()?;
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let result = self.context.with(|ctx| {
            let tokens = JsString::from_str(ctx.clone(), token_css).map_err(engine)?;
            let classes = JsString::from_str(ctx.clone(), classes_json).map_err(engine)?;
            ctx.globals().set("__tw_tokens", tokens).map_err(engine)?;
            ctx.globals().set("__tw_classes", classes).map_err(engine)?;
            let promise: Promise = ctx
                .eval("__tailwind.compileStandalone(__tw_tokens, JSON.parse(__tw_classes))")
                .map_err(|error| {
                    settle_error(self, format!("{error}: {}", caught_message(&ctx)))
                })?;
            promise.finish::<String>().map_err(|error| {
                let caught = caught_message(&ctx);
                if caught.is_empty() {
                    SandboxError::Engine(format!("{error}"))
                } else {
                    SandboxError::Engine(caught)
                }
            })
        });
        self.deadline.store(0, Ordering::Relaxed);
        if self.expired() {
            return Err(SandboxError::Timeout);
        }
        result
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
        self.ensure_tailwind()?;
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let result = self.context.with(|ctx| {
            let css = JsString::from_str(ctx.clone(), css).map_err(engine)?;
            let classes = JsString::from_str(ctx.clone(), classes_json).map_err(engine)?;
            ctx.globals().set("__tw_css", css).map_err(engine)?;
            ctx.globals().set("__tw_classes", classes).map_err(engine)?;
            let promise: Promise = ctx
                .eval("__tailwind.compile(__tw_css, JSON.parse(__tw_classes))")
                .map_err(|error| {
                    settle_error(self, format!("{error}: {}", caught_message(&ctx)))
                })?;
            promise.finish::<String>().map_err(|error| {
                // A rejected promise carries its reason in the context, not in rquickjs' error
                // text ("Exception generated by QuickJS"); Tailwind throws an `Error` whose
                // message the TS caller returns verbatim.
                let caught = caught_message(&ctx);
                let message = if caught == "exception" {
                    error.to_string()
                } else {
                    caught
                };
                settle_error(self, message)
            })
        });
        self.deadline.store(0, Ordering::Relaxed);
        if self.expired() {
            return Err(SandboxError::Timeout);
        }
        result
    }

    /// Loads the vendored Tailwind compiler on first use.
    fn ensure_tailwind(&self) -> Result<(), SandboxError> {
        if self.tailwind_loaded.get() {
            return Ok(());
        }
        let result = self.context.with(|ctx| {
            ctx.eval::<(), _>(tailwind::BUNDLE)
                .map_err(|error| SandboxError::Engine(format!("{error}: {}", caught_message(&ctx))))
        });
        if result.is_ok() {
            self.tailwind_loaded.set(true);
        }
        result
    }

    /// Runs one Design JSX entry point on the sandbox context, with the call's deadline.
    fn jsx_run(
        &self,
        timeout: Option<Duration>,
        run: impl FnOnce(Ctx<'_>) -> Result<String, SandboxError>,
    ) -> Result<String, SandboxError> {
        self.ensure_jsx()?;
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let result = self.context.with(run);
        self.deadline.store(0, Ordering::Relaxed);
        if result.is_err() && self.expired() {
            return Err(SandboxError::Timeout);
        }
        result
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
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let cell = Rc::new(RefCell::new(callback));
        let failure: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let failure_in = Rc::clone(&failure);
        let result = self.context.with(|ctx| {
            ctx.eval::<(), _>(bundle).map_err(engine)?;
            let host = Function::new(ctx.clone(), move |name: String, args: String| {
                let reply = (cell.borrow_mut())(&name, &args);
                match reply {
                    Ok(reply) => reply,
                    Err(message) => {
                        *failure_in.borrow_mut() = Some(message);
                        "null".to_owned()
                    }
                }
            })
            .map_err(engine)?;
            ctx.globals().set("__host_call", host).map_err(engine)?;
            let input = JsString::from_str(ctx.clone(), input).map_err(engine)?;
            ctx.globals().set("__host_input", input).map_err(engine)?;
            ctx.eval::<String, _>("__host_entry(__host_input)")
                .map_err(|error| SandboxError::Engine(format!("{error}: {}", caught_message(&ctx))))
        });
        self.deadline.store(0, Ordering::Relaxed);
        if self.expired() {
            return Err(SandboxError::Timeout);
        }
        if let Some(message) = failure.borrow_mut().take() {
            let reply = serde_json::json!({ "error": message });
            return serde_json::to_string(&reply)
                .map_err(|error| SandboxError::Engine(error.to_string()));
        }
        result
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
        self.deadline.store(deadline_of(timeout), Ordering::Relaxed);
        let cell = Rc::new(RefCell::new(callback));
        let failure: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let failure_in = Rc::clone(&failure);
        let result = self.context.with(|ctx| {
            ctx.eval::<(), _>(bundle).map_err(engine)?;
            let host = Function::new(ctx.clone(), move |name: String, args: String| {
                let reply = (cell.borrow_mut())(&name, &args);
                match reply {
                    Ok(reply) => reply,
                    Err(message) => {
                        *failure_in.borrow_mut() = Some(message);
                        "null".to_owned()
                    }
                }
            })
            .map_err(engine)?;
            ctx.globals().set("__host_call", host).map_err(engine)?;
            let host_bytes = bytes_function(&ctx, bytes).map_err(engine)?;
            ctx.globals()
                .set("__host_bytes", host_bytes)
                .map_err(engine)?;
            let input = JsString::from_str(ctx.clone(), input).map_err(engine)?;
            ctx.globals().set("__host_input", input).map_err(engine)?;
            let promise: Promise = ctx.eval("__host_entry(__host_input)").map_err(|error| {
                SandboxError::Engine(format!("{error}: {}", caught_message(&ctx)))
            })?;
            promise.finish::<String>().map_err(|error| {
                let caught = caught_message(&ctx);
                if caught.is_empty() {
                    SandboxError::Engine(format!("{error}"))
                } else {
                    SandboxError::Engine(caught)
                }
            })
        });
        self.deadline.store(0, Ordering::Relaxed);
        if self.expired() {
            return Err(SandboxError::Timeout);
        }
        if let Some(message) = failure.borrow_mut().take() {
            let reply = serde_json::json!({ "error": message });
            return serde_json::to_string(&reply)
                .map_err(|error| SandboxError::Engine(error.to_string()));
        }
        result
    }

    /// Loads the acorn + sucrase bundle on first use.
    fn ensure_source_parse(&self) -> Result<(), SandboxError> {
        if self.source_loaded.get() {
            return Ok(());
        }
        let result = self.context.with(|ctx| {
            ctx.eval::<(), _>(source_parse::BUNDLE)
                .map_err(|error| SandboxError::Engine(format!("{error}: {}", caught_message(&ctx))))
        });
        if result.is_ok() {
            self.source_loaded.set(true);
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
    // Without the memory for an error to say so, QuickJS throws null.
    if value.is_null() {
        return "out of memory".to_owned();
    }
    if let Some(exception) = value.as_exception() {
        return exception
            .message()
            .unwrap_or_else(|| "exception".to_owned());
    }
    if value.as_string().is_none()
        && let Some(object) = value.as_object()
        && let Some(message) = object.get::<_, Option<String>>("message").ok().flatten()
    {
        return message;
    }
    value
        .as_string()
        .and_then(|text| text.to_string().ok())
        .unwrap_or_else(|| "exception".to_owned())
}

fn quote(text: &str) -> String {
    String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(
        text.encode_utf16().collect(),
    )))
}

fn clean_engine_error(message: &str) -> String {
    let message = message.strip_prefix("Error: ").unwrap_or(message);
    message
        .strip_prefix("Exception: ")
        .unwrap_or(message)
        .to_owned()
}

/// The `__host_bytes` of a script.
fn bytes_function<'js>(ctx: &Ctx<'js>, callback: BytesCallback) -> rquickjs::Result<Function<'js>> {
    let callback = RefCell::new(callback);
    Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, name: String, data: Value<'js>, numbers: Vec<f64>| {
            host_bytes(&ctx, &callback, &name, &data, &numbers)
        },
    )
}

/// One `__host_bytes` call. Data that is neither a `Uint8Array` nor a binary string gets `null`.
fn host_bytes<'js>(
    ctx: &Ctx<'js>,
    callback: &RefCell<BytesCallback>,
    name: &str,
    data: &Value<'js>,
    numbers: &[f64],
) -> rquickjs::Result<Value<'js>> {
    let null = || Value::new_null(ctx.clone());
    let mut callback = callback.borrow_mut();
    let reply = if let Some(text) = data.as_string() {
        let text = text.to_string()?;
        let binary: Option<Vec<u8>> = text.chars().map(|c| u8::try_from(c).ok()).collect();
        binary.and_then(|binary| callback(name, &binary, numbers))
    } else {
        data.as_object()
            .and_then(Object::as_typed_array::<u8>)
            // SAFETY: the bytes are copied before any script can run again.
            .and_then(|array| unsafe { array.as_bytes() }.map(<[u8]>::to_vec))
            .and_then(|bytes| callback(name, &bytes, numbers))
    };
    match reply {
        None => Ok(null()),
        Some(HostValue::Number(number)) => number.into_js(ctx),
        Some(HostValue::Bytes(bytes)) => TypedArray::new(ctx.clone(), bytes)?.into_js(ctx),
        Some(HostValue::Binary(bytes)) => {
            let text: String = bytes.into_iter().map(char::from).collect();
            text.into_js(ctx)
        }
    }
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
