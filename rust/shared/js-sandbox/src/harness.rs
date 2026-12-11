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

/// The Design JSX render path's JavaScript, evaluated after the vendored module bundle. Each
/// entry point takes one JSON string (the JSX source) and returns one JSON string:
/// `{"ok": …}` or `{"error": message}`, as `transformDesignJSXExpression` and `buildComponent`
/// report them. `__design` holds the bundled modules; see `vendor/jsx/README.md`.
///
/// QuickJS has no `TextEncoder` or `crypto`, and `render` reaches both (a shader's byte-length
/// check and its image id). The harness supplies a UTF-8 encoder and a seeded `getRandomValues`
/// whose algorithm matches the TS driver's `--seed` fixture, so recordings stay exact. Engine
/// wording that differs from V8 is translated, as the driver compares messages.
pub const JSX: &str = r#"
globalThis.TextEncoder = function TextEncoder() {
  this.encode = function (text) {
    var bytes = []
    for (var i = 0; i < text.length; i++) {
      var code = text.charCodeAt(i)
      if (code >= 0xd800 && code <= 0xdbff && i + 1 < text.length) {
        var low = text.charCodeAt(i + 1)
        if (low >= 0xdc00 && low <= 0xdfff) {
          code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00)
          i++
        }
      }
      if (code >= 0xd800 && code <= 0xdfff) code = 0xfffd
      if (code < 0x80) bytes.push(code)
      else if (code < 0x800) bytes.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f))
      else if (code < 0x10000)
        bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f))
      else
        bytes.push(
          0xf0 | (code >> 18),
          0x80 | ((code >> 12) & 0x3f),
          0x80 | ((code >> 6) & 0x3f),
          0x80 | (code & 0x3f)
        )
    }
    return new Uint8Array(bytes)
  }
}

// Shader paints clone their preset (`structuredClone`); the presets are JSON, so a JSON deep
// copy is the same value V8's clone gives them.
globalThis.structuredClone = function structuredClone(value) {
  if (value === null || typeof value !== 'object') return value
  if (Array.isArray(value)) return value.map(globalThis.structuredClone)
  var copy = {}
  var keys = Object.keys(value)
  for (var i = 0; i < keys.length; i++) {
    copy[keys[i]] = globalThis.structuredClone(value[keys[i]])
  }
  return copy
}

// The TS driver's seeded `crypto.getRandomValues` fixture, byte for byte (splitmix32).
function __jsx_seeded_random(seed) {
  var state = seed >>> 0
  return function (view) {
    var bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength)
    for (var i = 0; i < bytes.length; i++) {
      state = (state + 0x6d2b79f5) >>> 0
      var t = state
      t = Math.imul(t ^ (t >>> 15), t | 1)
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      bytes[i] = (t ^ (t >>> 14)) & 0xff
    }
    return view
  }
}

function __jsx_message(error) {
  if (error && error.message !== undefined) return String(error.message)
  return String(error)
}

// V8 wording for the engine's own messages, which the driver compares as text.
function __jsx_v8_message(error, message) {
  if (message === 'BigInt are forbidden in JSON.stringify') {
    return 'Do not know how to serialize a BigInt'
  }
  if (error && error.name === 'SyntaxError') {
    // `new Function` syntax errors are the compiler's own words.
    if (message === 'unexpected character') return 'Invalid or unexpected token'
    if (message === 'unexpected end of file') return 'Unexpected end of input'
    if (message === 'unexpected line terminator in regexp') {
      return 'Invalid regular expression: missing /'
    }
    var token = /^unexpected token in expression: '(.*)'$/.exec(message)
    if (token) return "Unexpected token '" + token[1] + "'"
  }
  // Sucrase wraps an engine TypeError in its own message, so the phrasing can sit anywhere.
  return message
    .replace(/cannot read property '([^']*)' of ([^\s')]+)/g, "Cannot read properties of $2 (reading '$1')")
    .replace(/cannot set property '([^']*)' of ([^\s')]+)/g, "Cannot set properties of $2 (setting '$1')")
}

function __jsx_error(error) {
  return JSON.stringify({ error: __jsx_v8_message(error, __jsx_message(error)) })
}

globalThis.__transform_design_jsx_expression = function (source) {
  try {
    return JSON.stringify({ ok: globalThis.__design.transformDesignJSXExpression(source) })
  } catch (error) {
    return __jsx_error(error)
  }
}

globalThis.__transform_design_jsx_program = function (source) {
  try {
    var program = globalThis.__design.transformDesignJSXProgram(source)
    return JSON.stringify({ ok: { code: program.code, lineOffset: program.lineOffset } })
  } catch (error) {
    return __jsx_error(error)
  }
}

globalThis.__render_design_jsx = function (source, seed) {
  globalThis.crypto = { getRandomValues: __jsx_seeded_random(seed) }
  var warnings = []
  try {
    var Component = globalThis.__design.buildComponent(source, warnings)
    var element = globalThis.__design.React.createElement(Component, null)
    var tree = globalThis.__design.resolveToTree(element)
    if (!tree) throw new Error('JSX must return a Figma element (Frame, Text, etc)')
    return JSON.stringify({ ok: { tree: tree, warnings: warnings } })
  } catch (error) {
    return __jsx_error(error)
  }
}
"#;
