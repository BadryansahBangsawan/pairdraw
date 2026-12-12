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

/// The Design JSX render path's JavaScript, evaluated after the sucrase/acorn bundle. It supplies
/// the environment the user's code needs (TextEncoder, structuredClone, a seeded
/// `crypto.getRandomValues`) and the JSON bridges the Rust adapter calls for `transform`, the
/// `returns()` check and the shader image id; the adapter, host `h`/fragment, tree resolution and
/// helpers live in Rust. See `vendor/jsx/README.md`.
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

// V8 names the list an unexpected identifier leaves open; QuickJS only names the identifier.
// Scan the source's tokens for the identifier inside an unclosed list, skipping strings,
// templates, comments and regexes, so the wording matches.
function __jsx_regex_start(previous) {
  return previous === '' || previous === 'operator' || previous === '(' ||
    previous === '[' || previous === '{' || previous === ','
}

function __jsx_missing_closer(code, identifier) {
  if (!code) return null
  var close = { '(': 'missing ) after argument list', '[': 'missing ] after element list' }
  var open = []
  var previous = ''
  var index = 0
  var length = code.length
  var wordChar = /[A-Za-z0-9_$\u0080-\uffff]/
  var wordStart = /[A-Za-z_$\u0080-\uffff]/
  while (index < length) {
    var char = code[index]
    var next = code[index + 1]
    if (char === '/' && next === '/') {
      index = code.indexOf('\n', index)
      if (index < 0) break
      continue
    }
    if (char === '/' && next === '*') {
      index = code.indexOf('*/', index + 2)
      if (index < 0) break
      index += 2
      continue
    }
    if (char === '/' && __jsx_regex_start(previous)) {
      index += 1
      var inClass = false
      while (index < length) {
        var escaped = code[index] === '\\'
        if (escaped) {
          index += 2
          continue
        }
        if (code[index] === '[') inClass = true
        else if (code[index] === ']') inClass = false
        else if (code[index] === '/' && !inClass) {
          index += 1
          break
        } else if (code[index] === '\n') break
        index += 1
      }
      previous = 'value'
      continue
    }
    if (char === '"' || char === "'" || char === '`') {
      index += 1
      while (index < length) {
        if (code[index] === '\\') {
          index += 2
          continue
        }
        if (code[index] === char) {
          index += 1
          break
        }
        index += 1
      }
      previous = 'value'
      continue
    }
    if (char === '(' || char === '[' || char === '{') {
      open.push(char)
      previous = char
      index += 1
      continue
    }
    if (char === ')' || char === ']' || char === '}') {
      open.pop()
      previous = 'value'
      index += 1
      continue
    }
    if (wordStart.test(char)) {
      var start = index
      while (index < length && wordChar.test(code[index])) index += 1
      var text = code.slice(start, index)
      if (text === identifier && open.length > 0) {
        return close[open[open.length - 1]] || null
      }
      previous = /^(return|typeof|case|delete|void|new|in|instanceof|do|else|yield|await)$/.test(text)
        ? 'operator'
        : 'value'
      continue
    }
    if (!/\s/.test(char)) previous = 'operator'
    index += 1
  }
  return null
}

// V8 wording for the engine's own messages, which the driver compares as text.
function __jsx_v8_message(error, message, code) {
  if (message === 'BigInt are forbidden in JSON.stringify') {
    return 'Do not know how to serialize a BigInt'
  }
  if (error && error.name === 'SyntaxError') {
    // `new Function` syntax errors are the compiler's own words.
    if (message === 'unexpected character') return 'Invalid or unexpected token'
    if (message === 'invalid assignment left-hand side') {
      return 'Invalid left-hand side in assignment'
    }
    if (message === 'unexpected end of file') return 'Unexpected end of input'
    if (message === 'unexpected line terminator in regexp') {
      return 'Invalid regular expression: missing /'
    }
    var identifier = /^unexpected identifier '(.*)'$/i.exec(message)
    if (identifier) {
      return (
        __jsx_missing_closer(code, identifier[1]) ||
        "Unexpected identifier '" + identifier[1] + "'"
      )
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

// The Rust adapter calls these bridges; each answers one JSON string, so no exception crosses the
// boundary. Only sucrase/acorn and the user's code run in QuickJS.
globalThis.__jsx_transform = function (code, options) {
  try {
    return JSON.stringify({ ok: globalThis.__sucrase.transform(code, options).code })
  } catch (error) {
    return __jsx_error(error)
  }
}

globalThis.__jsx_has_return = function (code) {
  return globalThis.__sucrase
    .parse(code, { ecmaVersion: "latest", allowReturnOutsideFunction: true })
    .body.some(function (statement) {
      return statement.type === "ReturnStatement"
    })
}

globalThis.__jsx_seed = function (seed) {
  globalThis.crypto = { getRandomValues: __jsx_seeded_random(seed) }
}

globalThis.__jsx_random_hex = function (bytes) {
  var view = new Uint8Array(bytes)
  globalThis.crypto.getRandomValues(view)
  var hex = ""
  for (var i = 0; i < view.length; i++) hex += view[i].toString(16).padStart(2, "0")
  return hex
}

"#;
