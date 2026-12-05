import { describe, expect, test } from 'bun:test'

import { DOMParser } from '@xmldom/xmldom'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'

import { renderNodesToSVG, type SVGExportOptions, type SVGTextLine } from '#core/io/formats/svg'

/** The `font-family` of each `text` and `tspan` element, as an XML parser reads the attribute. */
function families(props: Partial<SceneNode>, options: SVGExportOptions = {}): string[] {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const node = graph.createNode('TEXT', pageId, { width: 200, height: 60, fontSize: 20, ...props })
  const svg = renderNodesToSVG(graph, pageId, [node.id], { xmlDeclaration: false, ...options })
  const document = new DOMParser().parseFromString(svg ?? '', 'image/svg+xml')
  return ['text', 'tspan'].flatMap((tag) =>
    Array.from(document.getElementsByTagName(tag), (element) =>
      element.getAttribute('font-family')
    ).filter((family): family is string => family !== null)
  )
}

// CSS Fonts 4, `font-family` (which the SVG presentation attribute takes): an unquoted family
// is a sequence of identifiers, and `3` or `1p` is no identifier, so a renderer drops the font.
describe('SVG text font families', () => {
  test('quotes a family whose words are not all identifiers', () => {
    expect(families({ text: 'Hi', fontFamily: 'Source Sans 3' })).toEqual(["'Source Sans 3'"])
  })

  test('quotes a run family whose words are not all identifiers', () => {
    expect(
      families({
        text: 'Hi there',
        fontFamily: 'Inter',
        styleRuns: [{ start: 0, length: 2, style: { fontFamily: 'M PLUS 1p' } }]
      })
    ).toEqual(['Inter', "'M PLUS 1p'"])
  })

  test('quotes the face a font alias falls back to naming', () => {
    expect(
      families({ text: 'Hi', fontFamily: 'Source Sans 3' }, { fontAlias: () => null })
    ).toEqual(["'Source Sans 3'"])
  })

  test('quotes the family of a fallback face', () => {
    const line: SVGTextLine = {
      start: 0,
      end: 4,
      x: 0,
      y: 20,
      width: 100,
      fallbacks: new Map([[3, { family: 'Noto Sans SC 2', style: 'Regular', file: 0 }]])
    }
    expect(
      families({ text: 'Hi 中', fontFamily: 'Inter' }, { textLayout: () => [line] })
    ).toContain("'Noto Sans SC 2'")
  })

  test('leaves a generic family unquoted, so it still names the generic font', () => {
    expect(families({ text: 'Hi', fontFamily: 'monospace' })).toEqual(['monospace'])
    expect(families({ text: 'Hi', fontFamily: 'system-ui' })).toEqual(['system-ui'])
  })

  test('leaves a family of identifiers unquoted', () => {
    expect(families({ text: 'Hi', fontFamily: 'Open Sans' })).toEqual(['Open Sans'])
  })
})
