import { describe, expect, test } from 'bun:test'

import { getNodeOrThrow } from '#core-tests/helpers/assert'

import { createEditor } from '@pairdraw/core'
import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'

import { listDocumentFonts, replaceDocumentFonts } from '#core/text/replace-fonts'
import { toggleBoldInRange } from '#core/text/style-runs'

function createText(graph: SceneGraph, pageId: string, fields: Partial<SceneNode>): SceneNode {
  return graph.createNode('TEXT', pageId, fields)
}

// Whether a face counts as missing decides where it sorts, so the lists are read with no font
// loaded instead of whatever earlier tests left in the shared font manager.
const noFontsLoaded = { loadedFontSource: () => null }

describe('replaceDocumentFonts with runs that inherit fontFamily from the layer', () => {
  test('replaces both the layer Regular face and an inherited Bold run to their requested targets', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const text = 'Hello world'
    const { runs } = toggleBoldInRange([], 6, 11, 400, text.length)

    const layer = createText(graph, page, {
      text,
      fontFamily: 'Inter',
      fontWeight: 400,
      fontStyle: 'Regular',
      styleRuns: runs
    })

    // Confirm both faces are listed before replacement.
    expect(
      listDocumentFonts(graph, noFontsLoaded).map(({ family, style }) => ({ family, style }))
    ).toEqual([
      { family: 'Inter', style: 'Bold' },
      { family: 'Inter', style: 'Regular' }
    ])

    const counts = replaceDocumentFonts(graph, [
      { from: { family: 'Inter', style: 'Regular' }, to: { family: 'Roboto', style: 'Regular' } },
      { from: { family: 'Inter', style: 'Bold' }, to: { family: 'Montserrat', style: 'Bold' } }
    ])

    const updated = getNodeOrThrow(graph, layer.id)
    expect(updated.fontFamily).toBe('Roboto')
    expect(updated.styleRuns[0]?.style.fontFamily).toBe('Montserrat')
    expect(updated.styleRuns[0]?.style.fontWeight).toBe(700)
    expect(counts).toEqual({ layers: 1, runs: 1, styles: 0 })
  })

  test('keeps an unreplaced inherited Bold run in its original family when only Regular is replaced', () => {
    const editor = createEditor()
    try {
      const page = editor.state.currentPageId
      const text = 'Hello world'
      const { runs } = toggleBoldInRange([], 6, 11, 400, text.length)
      const layer = createText(editor.graph, page, {
        text,
        fontFamily: 'Inter',
        fontWeight: 400,
        fontStyle: 'Regular',
        styleRuns: runs
      })

      editor.replaceFonts([
        { from: { family: 'Inter', style: 'Regular' }, to: { family: 'Roboto', style: 'Regular' } }
      ])

      const updated = getNodeOrThrow(editor.graph, layer.id)
      expect(updated.fontFamily).toBe('Roboto')
      // The bold run was Inter Bold and was NOT in the replacement list, so it must remain Inter Bold.
      expect(updated.styleRuns[0]?.style.fontFamily).toBe('Inter')
      expect(
        listDocumentFonts(editor.graph, noFontsLoaded).map(({ family, style }) => ({
          family,
          style
        }))
      ).toEqual([
        { family: 'Inter', style: 'Bold' },
        { family: 'Roboto', style: 'Regular' }
      ])
    } finally {
      editor.dispose()
    }
  })

  test('does not double-replace a non-font style run when swapping two fonts', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const layer = createText(graph, page, {
      text: 'Hello world',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontStyle: 'Regular',
      styleRuns: [{ start: 6, length: 5, style: { fontSize: 24 } }]
    })

    replaceDocumentFonts(graph, [
      { from: { family: 'Inter', style: 'Regular' }, to: { family: 'Roboto', style: 'Regular' } },
      { from: { family: 'Roboto', style: 'Regular' }, to: { family: 'Inter', style: 'Regular' } }
    ])

    const updated = getNodeOrThrow(graph, layer.id)
    expect(updated.fontFamily).toBe('Roboto')
    // The size-only run was Inter Regular, so after the swap it must be Roboto Regular, not reverted to Inter.
    expect(updated.styleRuns[0]?.style.fontFamily ?? updated.fontFamily).toBe('Roboto')
  })
})
