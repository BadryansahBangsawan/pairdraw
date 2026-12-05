import { escapeUTF8 } from 'entities'

/**
 * Characters XML 1.0 forbids (the `Char` production): C0 controls other than tab, line feed
 * and carriage return, lone surrogates, U+FFFE and U+FFFF. One makes the whole file unreadable.
 */
const NOT_XML_CHAR = /[^\t\n\r\u0020-\uD7FF\uE000-\uFFFD\u{10000}-\u{10FFFF}]/gu

/**
 * Text or an attribute value escaped for XML. A vertical tab or form feed, which text draws
 * as a line break, becomes one; any other character XML cannot hold is left out.
 */
function escapeXML(value: string): string {
  return escapeUTF8(
    value.replace(NOT_XML_CHAR, (char) => (char === '\v' || char === '\f' ? '\n' : ''))
  )
}

export interface SVGNode {
  tag: string
  attrs: Record<string, string | number>
  children: (SVGNode | string)[]
}

export function svg(
  tag: string,
  attrs: Record<string, string | number | undefined | null>,
  ...children: (SVGNode | string | null | undefined | false)[]
): SVGNode {
  const cleaned: Record<string, string | number> = {}
  for (const [k, v] of Object.entries(attrs)) {
    if (v != null) cleaned[k] = v
  }
  return {
    tag,
    attrs: cleaned,
    children: children.filter((c): c is SVGNode | string => c != null && c !== false)
  }
}

function renderAttrs(attrs: Record<string, string | number>): string {
  const parts: string[] = []
  for (const [k, v] of Object.entries(attrs)) {
    parts.push(`${k}="${escapeXML(String(v))}"`)
  }
  return parts.length > 0 ? ' ' + parts.join(' ') : ''
}

/** Elements whose whitespace is text: indenting their children would draw it as spaces. */
const TEXT_CONTENT_TAGS = new Set(['text', 'tspan', 'textPath'])

export function renderSVGNode(node: SVGNode, indent = 0): string {
  const pad = '  '.repeat(indent)
  const attrsStr = renderAttrs(node.attrs)

  if (node.children.length === 0) {
    return `${pad}<${node.tag}${attrsStr}/>`
  }

  if (TEXT_CONTENT_TAGS.has(node.tag)) {
    const content = node.children
      .map((child) => (typeof child === 'string' ? escapeXML(child) : renderSVGNode(child)))
      .join('')
    return `${pad}<${node.tag}${attrsStr}>${content}</${node.tag}>`
  }

  const hasOnlyText = node.children.length === 1 && typeof node.children[0] === 'string'
  if (hasOnlyText) {
    return `${pad}<${node.tag}${attrsStr}>${escapeXML(node.children[0] as string)}</${node.tag}>`
  }

  const lines = [`${pad}<${node.tag}${attrsStr}>`]
  for (const child of node.children) {
    if (typeof child === 'string') {
      lines.push(`${'  '.repeat(indent + 1)}${escapeXML(child)}`)
    } else {
      lines.push(renderSVGNode(child, indent + 1))
    }
  }
  lines.push(`${pad}</${node.tag}>`)
  return lines.join('\n')
}
