/**
 * Parity driver for `packages/web-capture/src/**` app side (lane U6W, milestone 4).
 *
 * One entry `runWebCaptureScript(script)` takes a JSON script and returns a JSON result. Each op
 * calls the TS function at 003ed1ce49 with the arguments the script gives and returns what it
 * returned, what it threw, or `null` for `undefined`; a capture comes back as plain JSON.
 *
 * The script is the protocol: string fields are read as strings (never coerced), numbers as
 * numbers. The driver runs in Node with happy-dom's DOMParser standing in for the browser's.
 */
// @ts-nocheck
import { Window } from 'happy-dom'
import { parse as parseHTML } from '../../../packages/dom-css/node_modules/parse5/dist/index.js'

import {
  WEB_CAPTURE_CLIPBOARD_END,
  WEB_CAPTURE_CLIPBOARD_START,
  encodeWebCaptureClipboard,
  hasWebCaptureClipboardMarker,
  readWebCaptureClipboard
} from '../../../packages/web-capture/src/clipboard.ts'
import { webCaptureDesignDocument } from '../../../packages/web-capture/src/design-document.ts'
import { webCaptureToHTML } from '../../../packages/web-capture/src/html.ts'
import { normalizeWebCapture, parseWebCapture, readWebCapture } from '../../../packages/web-capture/src/parse.ts'
import { hasWebContent, sanitizeWebHTML } from '../../../packages/web-capture/src/sanitize.ts'
import { CAPTURED_STYLE_PROPERTIES, isCapturedStyleProperty, withoutImpliedValues } from '../../../packages/web-capture/src/styles.ts'
import { safeImageSource, safeLinkURL } from '../../../packages/web-capture/src/urls.ts'
import { webCaptureSchema } from '../../../packages/web-capture/src/schema.ts'
import {
  MAX_CAPTURE_DEPTH,
  MAX_CAPTURE_ELEMENTS,
  MAX_CAPTURE_IMAGE_BYTES,
  MAX_CAPTURE_IMAGES_BYTES,
  MAX_CAPTURE_JSON_LENGTH,
  MAX_WEB_HTML_LENGTH,
  WEB_CAPTURE_FORMAT,
  WEB_CAPTURE_VERSION
} from '../../../packages/web-capture/src/limits.ts'

const window = new Window({ url: 'https://example.com/pricing/' })
// The sanitizer reads and writes the tree, so it gets a DOM of real nodes, built on parse5 (the
// parser the Rust port uses, ADR-036) instead of happy-dom's own.
const HTML_NS = 'http://www.w3.org/1999/xhtml'
const document = window.document.implementation.createHTMLDocument('')

function build(node, parent) {
  if (node.nodeName === '#text') {
    const text = document.createTextNode(node.value)
    parent.appendChild(text)
    return text
  }
  if (node.nodeName === '#comment') {
    const comment = document.createComment(node.data)
    parent.appendChild(comment)
    return comment
  }
  if (node.nodeName === '#documentType') {
    const doctype = document.implementation.createDocumentType(node.name, node.publicId || '', node.systemId || '')
    parent.appendChild(doctype)
    return doctype
  }
  const element = node.namespaceURI === HTML_NS || !node.namespaceURI
    ? document.createElement(node.tagName)
    : document.createElementNS(node.namespaceURI, node.tagName)
  for (const attr of node.attrs || []) {
    if (attr.namespace) element.setAttributeNS(attr.namespace, `${attr.prefix}:${attr.name}`, attr.value)
    else element.setAttribute(attr.name, attr.value)
  }
  parent.appendChild(element)
  const children = node.content ? node.content.childNodes : node.childNodes || []
  for (const child of children) build(child, element)
  return element
}

/** `DOMParser.parseFromString(html, 'text/html')`: a document of the parsed tree. */
function parseFromString(html) {
  const fresh = document.implementation.createHTMLDocument('')
  fresh.documentElement.replaceWith(...[])
  const tree = parseHTML(html)
  for (const child of tree.childNodes) build(child, fresh)
  return fresh
}

const parser = { parseFromString }

const asObject = (value) =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? value : {}
const text = (value) => (typeof value === 'string' ? value : '')
const list = (value) => (Array.isArray(value) ? value : [])
const has = (object, key) => Object.hasOwn(object, key)

/** The deepest array/object nesting of a value, walked without recursion. */
function jsonDepth(value) {
  let deepest = 0
  const pending = [[value, 0]]
  while (pending.length > 0) {
    const [current, depth] = pending.pop()
    if (typeof current !== 'object' || current === null) continue
    deepest = Math.max(deepest, depth + 1)
    for (const child of Object.values(current)) pending.push([child, depth + 1])
  }
  return deepest
}

/** The length of every string in a value, walked without recursion. */
function textLength(value) {
  let total = 0
  const pending = [value]
  while (pending.length > 0) {
    const current = pending.pop()
    if (typeof current === 'string') total += current.length
    else if (typeof current === 'object' && current !== null) pending.push(...Object.values(current))
  }
  return total
}

/**
 * A value too nested to write into the recording as it is, summarized the same way on both
 * sides: the depth, the text length and the truncation flag still tell the cases apart.
 */
function shallow(value) {
  if (jsonDepth(value) <= 64) return value
  const truncated =
    typeof value === 'object' && value !== null && typeof value.truncated === 'boolean'
      ? value.truncated
      : null
  return { deep: true, depth: jsonDepth(value), textLength: textLength(value), truncated }
}

function jsonOf(value) {
  if (value === undefined) return null
  return JSON.parse(JSON.stringify(value))
}

/** A record of string values: the driver reads attribute and style values as strings. */
function stringRecord(value) {
  const out = {}
  for (const [key, item] of Object.entries(asObject(value))) {
    if (typeof item === 'string') out[key] = item
  }
  return out
}

/** JS `Number(value)` for the box fields; anything unreadable is 0 so JSON carries it. */
function numberOf(value) {
  if (typeof value === 'number') return Number.isNaN(value) ? 0 : value
  if (value === null || value === undefined || value === false) return 0
  if (value === true) return 1
  const parsed = Number(value)
  return Number.isNaN(parsed) ? 0 : parsed
}

/**
 * A capture the design-document path reads, with the fields it walks in the shape its types
 * give them: element records with string attrs and styles, text runs, and a box of numbers.
 * A valid capture is unchanged; a perturbed script reads the same on both sides.
 */
function designElement(value) {
  const object = asObject(value)
  const out = {
    type: 'element',
    tagName: typeof object.tagName === 'string' ? object.tagName : '',
    attrs: stringRecord(object.attrs),
    computedStyle: stringRecord(object.computedStyle),
    children: list(object.children).map((child) =>
      asObject(child).type === 'text'
        ? { type: 'text', text: typeof asObject(child).text === 'string' ? asObject(child).text : '' }
        : designElement(child)
    )
  }
  if (typeof object.box === 'object' && object.box !== null) {
    const box = asObject(object.box)
    out.box = {
      x: numberOf(box.x),
      y: numberOf(box.y),
      width: numberOf(box.width),
      height: numberOf(box.height)
    }
  }
  return out
}

function designCapture(value) {
  return { ...asObject(value), root: designElement(asObject(value).root) }
}

function optionsOf(value) {
  const object = asObject(value)
  const options = {}
  if (has(object, 'baseURL')) options.baseURL = text(object.baseURL)
  if (has(object, 'images')) options.images = object.images
  return options
}

function readResultOf(result) {
  if (result === null) return null
  if (result.ok) return { ok: true, capture: jsonOf(result.capture) }
  return { ok: false, error: result.error }
}

function nodeOf(value) {
  const object = asObject(value)
  const kind = text(object.kind)
  if (kind === 'text') return { kind: 'text', text: text(object.text) }
  if (kind === 'comment') return { kind: 'comment', text: text(object.text) }
  if (kind === 'doctype') return { kind: 'doctype', name: text(object.name) }
  return {
    kind: 'element',
    tag: text(object.tag),
    namespace: text(object.namespace),
    attrs: list(object.attrs).map((attr) => ({
      name: text(asObject(attr).name),
      value: text(asObject(attr).value),
      namespace: has(asObject(attr), 'namespace') ? text(asObject(attr).namespace) : null,
      prefix: has(asObject(attr), 'prefix') ? text(asObject(attr).prefix) : null
    })),
    children: list(object.children).map(nodeOf)
  }
}

/** parse5's serializer over a hand-built tree (mirrors html-dom's serialize_nodes). */
function serializeNodes(nodes) {
  const VOID = new Set(['area', 'base', 'basefont', 'bgsound', 'br', 'col', 'embed', 'frame', 'hr', 'img', 'input', 'keygen', 'link', 'meta', 'param', 'source', 'track', 'wbr'])
  const HTML_NS = 'http://www.w3.org/1999/xhtml'
  const UNESCAPED = new Set(['script', 'style', 'xmp', 'iframe', 'noembed', 'noframes', 'plaintext', 'noscript'])
  const escapeText = (value) => value.replace(/&/g, '&amp;').replace(/\u00a0/g, '&nbsp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
  const escapeAttr = (value) => value.replace(/&/g, '&amp;').replace(/\u00a0/g, '&nbsp;').replace(/"/g, '&quot;')
  const write = (node, parent, out) => {
    if (node.kind === 'text') {
      out.push(parent && parent.namespace === HTML_NS && UNESCAPED.has(parent.tag) ? node.text : escapeText(node.text))
      return
    }
    if (node.kind === 'comment') {
      out.push('<!--' + node.text + '-->')
      return
    }
    if (node.kind === 'doctype') {
      out.push('<!DOCTYPE ' + node.name + '>')
      return
    }
    out.push('<' + node.tag)
    for (const attr of node.attrs) {
      out.push(' ')
      if (attr.namespace === 'http://www.w3.org/XML/1998/namespace') out.push('xml:')
      else if (attr.namespace === 'http://www.w3.org/2000/xmlns/') { if (attr.name !== 'xmlns') out.push('xmlns:') }
      else if (attr.namespace === 'http://www.w3.org/1999/xlink') out.push('xlink:')
      else if (attr.namespace !== null) { if (attr.prefix !== null) out.push(attr.prefix + ':') }
      out.push(attr.name + '="' + escapeAttr(attr.value) + '"')
    }
    out.push('>')
    if (node.namespace === HTML_NS && VOID.has(node.tag)) return
    for (const child of node.children) write(child, { tag: node.tag, namespace: node.namespace }, out)
    out.push('</' + node.tag + '>')
  }
  const out = []
  for (const node of nodes) write(node, null, out)
  return out.join('')
}

function run(op, args) {
  switch (op) {
    case 'encodeWebCaptureClipboard':
      return encodeWebCaptureClipboard(designCapture(args.capture))
    case 'hasWebCaptureClipboardMarker':
      return hasWebCaptureClipboardMarker(text(args.html))
    case 'readWebCaptureClipboard':
      return readResultOf(readWebCaptureClipboard(text(args.html)))
    case 'webCaptureDesignDocument':
      return jsonOf(webCaptureDesignDocument(designCapture(args.capture)))
    case 'webCaptureToHTML':
      return webCaptureToHTML(designCapture(args.capture), optionsOf(args.options))
    case 'normalizeWebCapture':
      return jsonOf(normalizeWebCapture(asObject(args.capture)))
    case 'parseWebCapture':
      return readResultOf(parseWebCapture(text(args.text)))
    case 'readWebCapture':
      return readResultOf(readWebCapture(args.value === undefined ? null : args.value))
    case 'sanitizeWebHTML': {
      const options = optionsOf(args.options)
      return sanitizeWebHTML(text(args.html), { ...options, parser })
    }
    case 'hasWebContent': {
      return hasWebContent(text(args.html), { parser })
    }
    case 'withoutImpliedValues':
      return jsonOf(withoutImpliedValues(asObject(args.style)))
    case 'serializeNodes': {
      const nodes = list(args.nodes)
      return serializeNodes(nodes.map(nodeOf))
    }
    case 'tooLarge': {
      // Calls the export with an input over its limit, without writing megabytes into the script.
      const kind = text(args.kind)
      if (kind === 'parse') return readResultOf(parseWebCapture('x'.repeat(MAX_CAPTURE_JSON_LENGTH + 1)))
      if (kind === 'sanitize') {
        return sanitizeWebHTML('x'.repeat(MAX_WEB_HTML_LENGTH + 1), { parser })
      }
      return null
    }
    case 'constants': {
      const constants = {
        WEB_CAPTURE_CLIPBOARD_START,
        WEB_CAPTURE_CLIPBOARD_END,
        WEB_CAPTURE_FORMAT,
        WEB_CAPTURE_VERSION,
        MAX_CAPTURE_ELEMENTS,
        MAX_CAPTURE_DEPTH,
        MAX_CAPTURE_IMAGE_BYTES,
        MAX_CAPTURE_IMAGES_BYTES,
        MAX_CAPTURE_JSON_LENGTH,
        MAX_WEB_HTML_LENGTH,
        CAPTURED_STYLE_PROPERTIES
      }
      return has(constants, text(args.name)) ? constants[text(args.name)] : null
    }
    case 'safeLinkURL':
      return safeLinkURL(text(args.value), has(args, 'base') ? text(args.base) : undefined)
    case 'safeImageSource':
      return safeImageSource(text(args.value), has(args, 'base') ? text(args.base) : undefined)
    case 'isCapturedStyleProperty':
      return isCapturedStyleProperty(text(args.property))
    case 'webCaptureSchema':
      return { type: webCaptureSchema.type, keys: Object.keys(webCaptureSchema.entries) }
    default:
      throw new Error(`unknown op: ${op}`)
  }
}

export function runWebCaptureScript(script) {
  let parsed
  try {
    parsed = typeof script === 'string' ? JSON.parse(script) : script
  } catch {
    return { error: 'invalid script' }
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return { error: 'invalid script' }
  }
  const op = text(parsed.op)
  const args = asObject(parsed.args)
  try {
    return { ok: true, value: shallow(run(op, args) ?? null) }
  } catch (error) {
    const message = error && typeof error.message === 'string' ? error.message : String(error)
    const name = error && typeof error.name === 'string' ? error.name : 'Error'
    return { ok: false, error: { name, message } }
  }
}
