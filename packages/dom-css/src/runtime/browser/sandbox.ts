import { serializeHTML } from '#dom-css/export/html'
import {
  decodedCSS,
  mentionsResource,
  withoutResourceDeclarations,
  withoutResourceRules
} from '#dom-css/runtime/css/url'
import type {
  DesignDocument,
  DesignElement,
  DesignNode,
  DesignStyleDeclaration,
  DesignText
} from '#dom-css/types'

/** Elements that hold a document or code of their own; a script is emptied, a style is cleaned. */
const CODE_TAGS: ReadonlySet<string> = new Set(['script', 'style'])

/** Elements that load another document; their fallback content stays, the element does not. */
const EMBEDDED_TAGS: ReadonlySet<string> = new Set([
  'applet',
  'embed',
  'frame',
  'frameset',
  'iframe',
  'object'
])

/**
 * `value` without the characters a browser ignores inside a URL scheme: controls and space, so
 * `java\tscript:` runs as `javascript:`.
 */
function withoutSchemeNoise(value: string): string {
  let plain = ''
  for (const char of value) if (char.charCodeAt(0) > 0x20) plain += char
  return plain
}

/** A URL a browser runs as script or reads as a document of its own. */
const EXECUTABLE_URL = /^(?:javascript|vbscript|data:text\/html)/i

/** Whether the browser would run this attribute: an event handler or an executable URL. */
function executableAttribute(name: string, value: string): boolean {
  const attribute = name.toLowerCase()
  if (attribute.startsWith('on') || attribute === 'srcdoc') return true
  return EXECUTABLE_URL.test(withoutSchemeNoise(value))
}

/**
 * The styling sandbox inserts pasted code into a live document, where every external address it
 * names is fetched: image sources, frames, stylesheets, inline `url()`s, and a pasted stylesheet's
 * rules. This module builds the markup and CSS the sandbox may see, and only that: the design
 * document keeps the original addresses, so the importer still records an image's source as its
 * asset reference.
 */
export interface SandboxContent {
  html: string
  css: string
}

/** A resource that loads nothing over the network: an inline value, or a same-document fragment. */
const LOCAL_RESOURCE = /^(?:data:|#|about:blank$)/i

/** `url(...)` in a style attribute, an inline style value, or a stylesheet rule. */
const URL_FUNCTION = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)]*))\s*\)/gi

/** A stylesheet loaded from elsewhere; the sanitizer drops it too, but not from JSX or CSS text. */
const CSS_IMPORT = /@import[^;]*;?/gi

/** Attributes naming a resource the sandbox would load as soon as the element is live. */
const URL_ATTRIBUTES: Record<string, boolean> = {
  src: true,
  srcset: true,
  imagesrcset: true,
  poster: true,
  background: true,
  srcdoc: true,
  data: true,
  action: true,
  formaction: true,
  cite: true,
  ping: true,
  manifest: true,
  longdesc: true,
  profile: true,
  usemap: true
}

/** Elements whose `href` addresses another document; everywhere else `href` may stay a link. */
const LINK_ELEMENTS: Record<string, boolean> = { a: true, area: true }

/** The replacement for an address the sandbox must not fetch: a valid, local, empty resource. */
const INERT_URL = 'url("data:,")'

function isLocalResource(value: string): boolean {
  return LOCAL_RESOURCE.test(value.trim())
}

/** Every candidate address in a comma-separated `srcset` is local, so none of them is fetched. */
function isLocalSrcset(value: string): boolean {
  return value.split(',').every((candidate) => {
    const address = candidate.trim().split(/\s+/)[0]
    return !address || isLocalResource(address)
  })
}

/** A quoted image candidate, as `image-set("…" 1x)` takes instead of a `url()`. */
const QUOTED_CANDIDATE = /"([^"]*)"|'([^']*)'/g

/** `image-set(...)` and its WebKit spelling, whose arguments may hold quoted image sources. */
const IMAGE_SET_OPEN = /(?:-webkit-)?image-set\s*\(/gi

/** A quoted value that is local, or the inert one; an image-set candidate without `url()`. */
function localCandidate(token: string, double?: string, single?: string): string {
  return isLocalResource(double || single || '') ? token : '"data:,"'
}

/** The index of the `)` closing a function whose arguments start at `from`, or -1 when unclosed. */
function closingParen(css: string, from: number): number {
  let depth = 0
  let quote = ''
  for (let index = from; index < css.length; index++) {
    const char = css[index]
    if (quote) {
      if (char === '\\') index += 1
      else if (char === quote) quote = ''
      continue
    }
    if (char === '"' || char === "'") quote = char
    else if (char === '(') depth += 1
    else if (char === ')' && depth-- === 0) return index
  }
  return -1
}

/** Every quoted source inside each `image-set(...)`, rewritten when it is not local. */
function withLocalImageSets(css: string): string {
  let result = ''
  let last = 0
  for (const match of css.matchAll(IMAGE_SET_OPEN)) {
    const start = match.index + match[0].length
    const end = closingParen(css, start)
    if (end === -1) break
    result +=
      css.slice(last, start) + css.slice(start, end).replace(QUOTED_CANDIDATE, localCandidate)
    last = end
  }
  return result + css.slice(last)
}

/** Style text and stylesheets with every fetchable resource replaced, so a pasted rule loads none. */
function withLocalResources(value: string): string {
  const urls = value.replace(
    URL_FUNCTION,
    (match, double: string, single: string, bare: string) => {
      const target = double || single || bare
      return isLocalResource(target) ? match : INERT_URL
    }
  )
  return withLocalImageSets(urls)
}

/** A pasted stylesheet, without its imports and with only local resources it may load. */
function sandboxCSS(cssText: string): string {
  return withLocalResources(decodedCSS(cssText).replace(CSS_IMPORT, ''))
}

function sandboxStyle(
  style: DesignStyleDeclaration | undefined
): DesignStyleDeclaration | undefined {
  return (
    style &&
    Object.fromEntries(Object.entries(style).filter(([, value]) => !mentionsResource(value)))
  )
}

function sandboxAttribute(element: DesignElement, name: string, value: string): string {
  const lower = name.toLowerCase()
  if (lower === 'style') return withoutResourceDeclarations(value)
  if (lower === 'srcset' || lower === 'imagesrcset') return isLocalSrcset(value) ? value : ''
  if (lower === 'href' || lower === 'xlink:href') {
    return LINK_ELEMENTS[element.tagName.toLowerCase()] || isLocalResource(value) ? value : ''
  }
  if (URL_ATTRIBUTES[lower]) return isLocalResource(value) ? value : ''
  // SVG paints images, filters, masks, and clip paths through `url()` in their own attributes.
  if (mentionsResource(value)) return ''
  return value
}

function sandboxChildren(element: DesignElement): DesignNode[] {
  const tagName = element.tagName.toLowerCase()
  // A `<style>` element is applied when inserted; HTML parsing drops it and reads its text as CSS,
  // but a JSX paste can bring one, so its text gets the same rule.
  if (tagName === 'style') {
    // The live `<style>` reads only its own text; an element child would serialize its text as
    // raw CSS, so only text children stay and each is cleaned as a stylesheet.
    return element.children
      .filter((child): child is DesignText => child.type === 'text')
      .map((child) => ({ ...child, text: withoutResourceRules(child.text) }))
  }
  if (CODE_TAGS.has(tagName)) return []
  return element.children.map(sandboxNode)
}

function sandboxNode(node: DesignNode): DesignNode {
  if (node.type === 'text') return node
  const tagName = node.tagName.toLowerCase()
  const attrs = Object.fromEntries(
    Object.entries(node.attrs)
      .filter(([name, value]) => !executableAttribute(name, value))
      .map(([name, value]) => [name, sandboxAttribute(node, name, value)])
  )
  return {
    ...node,
    // A script or an embedded document becomes a plain box; the element's own styles still apply.
    tagName:
      (CODE_TAGS.has(tagName) && tagName !== 'style') || EMBEDDED_TAGS.has(tagName)
        ? 'div'
        : node.tagName,
    attrs,
    inlineStyle: sandboxStyle(node.inlineStyle),
    children: sandboxChildren(node),
    ...(node.shader?.frame && !isLocalResource(node.shader.frame)
      ? { shader: { ...node.shader, frame: undefined } }
      : {})
  }
}

/** The design document as the styling sandbox may see it: same tree, no fetchable address. */
function sandboxDocument(document: DesignDocument): DesignDocument {
  return { ...document, children: document.children.map(sandboxNode) }
}

/** Exactly what a styling sandbox inserts: the markup it assigns, and the CSS it applies. */
export function sandboxContent(document: DesignDocument, cssText: string): SandboxContent {
  return { html: serializeHTML(sandboxDocument(document)), css: sandboxCSS(cssText) }
}
