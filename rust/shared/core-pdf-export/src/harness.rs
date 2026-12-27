//! The sandbox side: the platform globals QuickJS lacks, the DOM adapter, and the entry point.
//!
//! The bundle in `vendor/pdf/` holds only jsPDF and svg2pdf.js (`globalThis.__pdf_libs`). The
//! prelude adds the globals Node and Bun define that the browser builds read (`global`, `self`,
//! `navigator`, `TextEncoder`, `btoa`), the adapter turns svg2pdf's DOM reads into `__host_call`s
//! (the model lives in [`crate::dom`]), and the entry pins the clock and `Math.random`, creates the
//! jsPDF document, registers embedded faces and draws each page with svg2pdf.

/// Node's and Bun's globals that the bundled browser code reads. `window` is deliberately absent:
/// Node has none, and jsPDF's `saveAs` bootstrap takes its no-op branch when it is missing.
pub const PRELUDE: &str = r#"(function () {
  if (typeof globalThis.global === 'undefined') globalThis.global = globalThis
  // The host's own version where it answers; without one the bundle does its own work.
  if (typeof globalThis.__host_bytes === 'undefined') {
    globalThis.__host_bytes = function () { return null }
  }
  if (typeof globalThis.self === 'undefined') globalThis.self = globalThis
  if (typeof globalThis.navigator === 'undefined') {
    globalThis.navigator = { userAgent: '', language: 'en-US', languages: ['en-US'] }
  }
  if (typeof globalThis.TextEncoder === 'undefined') {
    globalThis.TextEncoder = class TextEncoder {
      get encoding() { return 'utf-8' }
      encode(input) {
        var text = String(input === undefined ? '' : input)
        var out = []
        for (var i = 0; i < text.length; i++) {
          var code = text.charCodeAt(i)
          if (code >= 0xd800 && code <= 0xdbff && i + 1 < text.length) {
            var low = text.charCodeAt(i + 1)
            if (low >= 0xdc00 && low <= 0xdfff) {
              code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00)
              i++
            }
          }
          if (code < 0x80) out.push(code)
          else if (code < 0x800) out.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f))
          else if (code < 0x10000)
            out.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f))
          else
            out.push(
              0xf0 | (code >> 18),
              0x80 | ((code >> 12) & 0x3f),
              0x80 | ((code >> 6) & 0x3f),
              0x80 | (code & 0x3f)
            )
        }
        return new Uint8Array(out)
      }
    }
  }
  if (typeof globalThis.TextDecoder === 'undefined') {
    globalThis.TextDecoder = class TextDecoder {
      constructor(label) { this.encoding = label || 'utf-8' }
      decode(input) {
        if (input === undefined) return ''
        var bytes = input instanceof Uint8Array ? input : new Uint8Array(input.buffer || input)
        var out = ''
        var i = 0
        while (i < bytes.length) {
          var first = bytes[i++]
          if (first < 0x80) out += String.fromCharCode(first)
          else if (first < 0xe0) out += String.fromCharCode(((first & 0x1f) << 6) | (bytes[i++] & 0x3f))
          else if (first < 0xf0)
            out += String.fromCharCode(
              ((first & 0x0f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f)
            )
          else
            out += String.fromCodePoint(
              ((first & 0x07) << 18) |
                ((bytes[i++] & 0x3f) << 12) |
                ((bytes[i++] & 0x3f) << 6) |
                (bytes[i++] & 0x3f)
            )
        }
        return out
      }
    }
  }
  if (typeof globalThis.queueMicrotask === 'undefined') {
    globalThis.queueMicrotask = function (callback) { Promise.resolve().then(callback) }
  }
  if (typeof globalThis.structuredClone === 'undefined') {
    globalThis.structuredClone = function (value) { return JSON.parse(JSON.stringify(value)) }
  }
  if (typeof globalThis.btoa === 'undefined') {
    var ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
    globalThis.btoa = function (text) {
      var out = ''
      for (var i = 0; i < text.length; i += 3) {
        var a = text.charCodeAt(i) & 0xff
        var b = i + 1 < text.length ? text.charCodeAt(i + 1) & 0xff : -1
        var c = i + 2 < text.length ? text.charCodeAt(i + 2) & 0xff : -1
        out += ALPHABET[a >> 2]
        out += ALPHABET[((a & 3) << 4) | (b < 0 ? 0 : b >> 4)]
        out += b < 0 ? '=' : ALPHABET[((b & 15) << 2) | (c < 0 ? 0 : c >> 6)]
        out += c < 0 ? '=' : ALPHABET[c & 63]
      }
      return out
    }
  }
  // The TS PDF recordings run on the reference host's own `tan` (Bun's JavaScriptCore calls the
  // system library), which differs from the fdlibm port the sandbox installs by one ulp on some
  // inputs: the `strokes` fixture's arc control point. The host computes it; nothing else changes.
  Math.tan = function (value) {
    var reply = JSON.parse(__host_call('tan', JSON.stringify([value])))
    return reply === null ? NaN : reply
  }
})();
"#;

/// The DOM adapter: one host call per property svg2pdf reads, and the `Image` global `dom.ts`'s
/// `HeadlessImage` stands for.
pub const ADAPTER: &str = r#"(function () {
  function call(name, args) {
    return JSON.parse(__host_call(name, JSON.stringify(args)))
  }
  function install() {
    var nodes = new Map()
    var styles = new Map()

    function style(id) {
      var known = styles.get(id)
      if (known) return known
      var proxy = {
        getPropertyValue: function (property) {
          var value = call('style_value', [id, String(property)])
          return value === null ? '' : value
        },
        getPropertyPriority: function () { return '' },
        setProperty: function (property, value) {
          call('set_style', [id, String(property), String(value)])
        },
        removeProperty: function (property) {
          call('remove_style', [id, String(property)])
        },
        get cssText() { return '' },
        set cssText(value) { call('set_css_text', [id, String(value)]) }
      }
      styles.set(id, proxy)
      return proxy
    }

    function node(id) {
      var known = nodes.get(id)
      if (known) return known
      var proxy = new Proxy(
        { __id: id },
        {
          get: function (target, property) {
            if (property === '__id') return id
            if (property === 'nodeName' || property === 'tagName') return call('name', [id])
            if (property === 'parentNode') {
              var parent = call('parent', [id])
              return parent === null ? null : node(parent)
            }
            if (property === 'childNodes') return call('children', [id]).map(node)
            if (property === 'children') return call('element_children', [id]).map(node)
            if (property === 'childElementCount') return call('element_children', [id]).length
            if (property === 'firstChild') {
              var children = call('children', [id])
              return children.length === 0 ? null : node(children[0])
            }
            if (property === 'ownerDocument') return node(call('owner_document', [id]))
            if (property === 'style') return style(id)
            if (property === 'id') return call('attr', [id, 'id'])
            if (property === 'textContent') return call('text', [id])
            if (property === 'sheet') return call('sheet', [id])
            if (property === 'implementation') {
              return {
                createHTMLDocument: function () { return node(call('create_document', [])) }
              }
            }
            if (property === 'body') return node(call('body', [id]))
            if (property === 'documentElement') {
              var element = call('doc_element', [id])
              return element === null ? null : node(element)
            }
            if (property === 'getAttribute') {
              return function (name) { return call('attr', [id, String(name)]) }
            }
            if (property === 'hasAttribute') {
              return function (name) { return call('has_attr', [id, String(name)]) }
            }
            if (property === 'setAttribute') {
              return function (name, value) { call('set_attr', [id, String(name), String(value)]) }
            }
            if (property === 'setAttributeNS') {
              return function (namespace, name, value) {
                call('set_attr', [id, String(name).replace(/^.*:/, ''), String(value)])
              }
            }
            if (property === 'appendChild') {
              return function (child) { call('append', [id, child.__id]); return child }
            }
            if (property === 'removeChild') {
              return function (child) { call('remove', [id, child.__id]); return child }
            }
            if (property === 'querySelectorAll') {
              return function (selector) { return call('query_all', [id, String(selector)]).map(node) }
            }
            if (property === 'matches') {
              return function (selector) { return call('matches', [id, String(selector)]) }
            }
            if (property === 'getBBox') {
              return function () {
                var box = call('bbox', [id])
                return { x: box[0], y: box[1], width: box[2], height: box[3] }
              }
            }
            if (property === 'getContext') {
              return function () { return call('canvas_context', [id]) }
            }
            if (property === 'createElement') {
              return function (tag) { return node(call('create_element', [String(tag)])) }
            }
            if (property === 'createElementNS') {
              return function (namespace, tag) { return node(call('create_element', [String(tag)])) }
            }
            if (property === 'createTextNode') {
              return function (text) { return node(call('create_text', [String(text)])) }
            }
            return undefined
          },
          set: function (target, property, value) {
            if (property === 'textContent') {
              call('set_text', [id, String(value)])
              return true
            }
            if (property === 'id') {
              call('set_attr', [id, 'id', String(value)])
              return true
            }
            return true
          }
        }
      )
      nodes.set(id, proxy)
      return proxy
    }

    globalThis.__pdf_dom = { node: node }
    globalThis.document = node(call('document', []))
    globalThis.CSSStyleSheet = class CSSStyleSheet {}
    globalThis.CSSStyleRule = class CSSStyleRule {}
    globalThis.Image = class HeadlessImage {
      constructor() {
        this.width = 0
        this.height = 0
        this.onload = null
        this.onerror = null
      }
      set src(value) {
        var size = call('image_size', [String(value)])
        if (size.ok) {
          this.width = size.width
          this.height = size.height
          var self = this
          Promise.resolve().then(function () { if (self.onload) self.onload() })
        } else {
          var failed = this
          Promise.resolve().then(function () {
            if (failed.onerror) failed.onerror(new Error(size.error))
          })
        }
      }
    }
  }
  globalThis.__pdf_install_dom = install
})();
"#;

/// The entry point `__host_entry`: pinned clock and random, the jsPDF document, the embedded
/// faces, then one svg2pdf draw per page.
pub const ENTRY: &str = r#"(function () {
  function pin(clock, offset, random, seed, lcgSeed) {
    // Optional LCG sequence matching `rust/parity/flows/ts/interpreter.ts` (`withFixedClock`).
    if (lcgSeed !== null && lcgSeed !== undefined) {
      var lcg = lcgSeed >>> 0
      Math.random = function () {
        lcg = (Math.imul(lcg, 1664525) + 1013904223) >>> 0
        return lcg / 4294967296
      }
    } else {
      // The random source the recorder pins: its mulberry32 sequence (`record.ts`) when a seed is
      // given, otherwise a sequence seeded from `random` (`capture.ts`). A constant breaks jsPDF's
      // `Math.random().toString(35)` PubSub subscriber keys, which drops the `addFont` subscriber,
      // so embedded fonts silently fall back to a Type1 font. The sequence starts here, where
      // jsPDF starts reading.
      var state =
        seed === null || seed === undefined
          ? Math.floor((random || 0) * 4294967296) | 0
          : seed | 0
      Math.random = function () {
        state = (state + 0x6d2b79f5) | 0
        var t = Math.imul(state ^ (state >>> 15), 1 | state)
        t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296
      }
    }
    // Local getters read the pinned instant shifted by the recorder's offset, so the PDF date is
    // the recording's date whatever the host's timezone is.
    var RealDate = Date
    function shifted(seconds, index) {
      return new RealDate(clock + offset * 60000)[index]()
    }
    class PinnedDate extends RealDate {
      constructor(...args) { super(...(args.length === 0 ? [clock] : args)) }
      getFullYear() { return this.getUTCFullYear.call(new RealDate(this.getTime() + offset * 60000)) }
      getMonth() { return this.getUTCMonth.call(new RealDate(this.getTime() + offset * 60000)) }
      getDate() { return this.getUTCDate.call(new RealDate(this.getTime() + offset * 60000)) }
      getDay() { return this.getUTCDay.call(new RealDate(this.getTime() + offset * 60000)) }
      getHours() { return this.getUTCHours.call(new RealDate(this.getTime() + offset * 60000)) }
      getMinutes() { return this.getUTCMinutes.call(new RealDate(this.getTime() + offset * 60000)) }
      getSeconds() { return this.getUTCSeconds.call(new RealDate(this.getTime() + offset * 60000)) }
      getMilliseconds() { return this.getUTCMilliseconds.call(new RealDate(this.getTime() + offset * 60000)) }
      getTimezoneOffset() { return -offset }
      static now() { return clock }
    }
    globalThis.Date = PinnedDate
  }

  function base64(bytes) {
    var chunks = []
    for (var i = 0; i < bytes.length; i += 8192) {
      chunks.push(String.fromCharCode.apply(null, bytes.subarray(i, i + 8192)))
    }
    return btoa(chunks.join(''))
  }

  globalThis.__host_entry = async function (inputText) {
    try {
      var input = JSON.parse(inputText)
      if (input.op === 'process_arabic') {
        var libs = globalThis.__pdf_libs
        var writer = new libs.jsPDF()
        var texts = input.texts || []
        var out = []
        for (var i = 0; i < texts.length; i++) {
          out.push(writer.processArabic(texts[i]))
        }
        return JSON.stringify({ ok: true, texts: out })
      }
      pin(input.clock, input.offset, input.random, input.seed, input.lcgSeed)
      if (input.prewarm) {
        var warmLibs = globalThis.__pdf_libs
        new warmLibs.jsPDF()
      }
      globalThis.__pdf_install_dom()
      var libs = globalThis.__pdf_libs
      var pages = input.pages
      var first = pages[0]
      var pdf = new libs.jsPDF({
        orientation: first.orientation,
        unit: 'pt',
        format: [first.width, first.height],
        compress: true
      })
      if (input.title !== null && input.title !== undefined) pdf.setProperties({ title: input.title })
      var failed = []
      var fonts = input.fonts || []
      for (var index = 0; index < fonts.length; index++) {
        var face = fonts[index]
        try {
          pdf.addFileToVFS(face.alias + '.ttf', face.data)
          pdf.addFont(face.alias + '.ttf', face.alias, 'normal')
        } catch (error) {
          failed.push({
            alias: face.alias,
            reason: String(error && error.message !== undefined ? error.message : error)
          })
        }
      }
      for (var pageIndex = 0; pageIndex < pages.length; pageIndex++) {
        var page = pages[pageIndex]
        if (pageIndex > 0) pdf.addPage([page.width, page.height], page.orientation)
        var element = globalThis.__pdf_dom.node(JSON.parse(__host_call('load_page', JSON.stringify([pageIndex]))))
        await libs.svg2pdf(element, pdf, { x: 0, y: 0, width: page.width, height: page.height })
      }
      var bytes = new Uint8Array(pdf.output('arraybuffer'))
      return JSON.stringify({ ok: true, data: __host_bytes('base64', bytes, []) || base64(bytes), failed: failed })
    } catch (error) {
      return JSON.stringify({
        error: String(error && error.message !== undefined ? error.message : error)
      })
    }
  }
})();
"#;
