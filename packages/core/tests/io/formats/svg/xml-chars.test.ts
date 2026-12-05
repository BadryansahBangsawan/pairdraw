import { describe, expect, test } from 'bun:test'

import { DOMParser } from '@xmldom/xmldom'

import { SceneGraph } from '@pairdraw/scene-graph'

import { renderNodesToSVG } from '#core/io/formats/svg'

/**
 * A character XML 1.0 forbids in a document (the `Char` production, section 2.2): C0 controls
 * other than tab, line feed and carriage return, lone surrogates, and U+FFFE and U+FFFF. A
 * parser that checks it, as browsers and libxml2 do, refuses the whole file.
 */
function firstNonXMLChar(text: string): string | undefined {
  for (const char of text) {
    const code = char.codePointAt(0) ?? 0
    const allowed =
      code === 0x9 ||
      code === 0xa ||
      code === 0xd ||
      (code >= 0x20 && code <= 0xd7ff) ||
      (code >= 0xe000 && code <= 0xfffd) ||
      code >= 0x10000
    if (!allowed) return char
  }
  return undefined
}

function exportText(text: string, fontFamily = 'Inter') {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const node = graph.createNode('TEXT', pageId, { text, fontFamily, width: 200, height: 40 })
  const svg = renderNodesToSVG(graph, pageId, [node.id], { xmlDeclaration: false })
  if (!svg) throw new Error('nothing exported')
  return svg
}

describe('SVG export writes valid XML characters', () => {
  test('text with a vertical tab and a backspace is still an XML document', () => {
    const svg = exportText('line\u000Bnext\u0008 ok')
    expect(firstNonXMLChar(svg)).toBeUndefined()
    const document = new DOMParser().parseFromString(svg, 'image/svg+xml')
    // The vertical tab breaks the line, as the canvas draws it; the backspace draws nothing.
    expect(document.getElementsByTagName('text')[0]?.textContent).toBe('line\nnext ok')
  })

  test('an attribute value with control characters is still an XML document', () => {
    const svg = exportText('ok', 'Inter\u0001\u001F')
    // The family is a CSS string, its controls written as CSS escapes, which XML can hold.
    expect(svg).toContain('font-family="&apos;Inter\\1 \\1f &apos;"')
    expect(firstNonXMLChar(svg)).toBeUndefined()
  })
})
