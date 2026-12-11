//! The JavaScript the sandbox evaluates around the elkjs bundle: globals ELK needs at load,
//! and `__elk_layout`, the one entry point Rust calls. Kept as Rust strings so the port has no
//! `.js` file in its tree; the bundle itself is vendored byte for byte under `vendor/elk/`.

/// Globals ELK's fake worker reads at load: the browser window, console and timers.
pub const PRELUDE: &str = r#"
//! Loads the elkjs 0.12.0 bundle and exposes one layout call to Rust.
//!
//! `elk.bundled.js` runs ELK in place (no `Worker`, as under Node without a global `Worker`):
//! `layout()` returns a promise that settles on the microtask queue. `__elk_layout` resolves with
//! a JSON string, never a JS value, so no ELK object crosses the boundary.
globalThis.window = globalThis;
globalThis.console = {
  log: function () {},
  warn: function () {},
  error: function () {}
};
// ELK's fake worker dispatches through `setTimeout`; a promise turn is enough here.
globalThis.setTimeout = function (fn) {
  Promise.resolve().then(fn);
  return 0;
};
globalThis.clearTimeout = function () {};
;
"#;

/// One layout: a JSON graph in, a JSON `{ok|error}` string out.
pub const POSTLUDE: &str = r#"
globalThis.__elk = new globalThis.ELK.default()

function __elk_message(error) {
  if (error && error.message !== undefined) return String(error.message)
  return String(error)
}

// One layout: `text` is the JSON graph, and the result is a JSON string `{"ok": graph}` or
// `{"error": message}`. The promise is settled by the microtask queue, which the host drains.
// JSON.stringify turns NaN and the infinities into null, and ELK's numbers can be any of them;
// keep them distinguishable for the Rust side, which prints them back as JSON.stringify would.
function __elk_json(value) {
  return JSON.stringify(value, function (key, item) {
    if (typeof item === 'number' && !isFinite(item)) {
      return { $number: String(item) }
    }
    return item
  })
}

globalThis.__elk_layout = function (text) {
  try {
    var graph = JSON.parse(text)
    return globalThis.__elk.layout(graph).then(
      function (result) {
        return __elk_json({ ok: result })
      },
      function (error) {
        return JSON.stringify({ error: __elk_message(error) })
      }
    )
  } catch (error) {
    return JSON.stringify({ error: __elk_message(error) })
  }
}
"#;
