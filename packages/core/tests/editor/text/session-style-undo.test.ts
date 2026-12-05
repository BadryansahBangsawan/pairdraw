import { afterEach, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { createEditor } from '@pairdraw/core'
import { SkiaRenderer } from '@pairdraw/core/canvas'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import type { Fill } from '@pairdraw/scene-graph'

import { textSnapshotChanged, type TextEditSnapshot } from '#core/editor/text/session'

const cleanups: (() => void)[] = []

afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup()
})

const RED: Fill = {
  type: 'SOLID',
  color: { r: 1, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible: true
}

describe('text edit session change detection and undo for character style runs', () => {
  test('textSnapshotChanged detects changes to textCase, hyperlink, and explicit empty fills on an existing run', () => {
    const base: TextEditSnapshot = {
      text: 'Hello world',
      styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700 } }],
      textParagraphs: []
    }

    expect(
      textSnapshotChanged(base, {
        ...base,
        styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700, textCase: 'UPPER' } }]
      })
    ).toBe(true)

    expect(
      textSnapshotChanged(base, {
        ...base,
        styleRuns: [
          {
            start: 0,
            length: 5,
            style: { fontWeight: 700, hyperlink: { type: 'URL', value: 'https://example.com' } }
          }
        ]
      })
    ).toBe(true)

    expect(
      textSnapshotChanged(base, {
        ...base,
        styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700, fills: [] } }]
      })
    ).toBe(true)
  })

  test('committing text editing records an undo step when a previewed textCase change modifies an existing styled run', async () => {
    const ck = await initCanvasKit()
    const surface = expectDefined(ck.MakeSurface(200, 200), 'surface')
    const renderer = new SkiaRenderer(ck, surface)
    const editor = createEditor()
    editor.setCanvasKit(ck, renderer)
    await renderer.loadFonts()
    cleanups.push(() => {
      editor.dispose()
      renderer.destroy()
    })

    const text = editor.graph.createNode('TEXT', editor.state.currentPageId, {
      text: 'Hello world',
      width: 200,
      height: 20,
      fills: [RED],
      styleRuns: [{ start: 6, length: 5, style: { fontWeight: 700 } }]
    })

    editor.startTextEditing(text.id)
    const state = expectDefined(editor.textEditor?.state, 'text editor state')
    state.selectionAnchor = 6
    state.cursor = 11

    // Preview textCase on the already-bold selection, then exit text editing directly.
    editor.updateNode(text.id, { textCase: 'UPPER' })
    editor.commitTextEdit()

    const afterCommit = expectDefined(editor.graph.getNode(text.id), 'text after commit')
    expect(afterCommit.styleRuns).toEqual([
      { start: 6, length: 5, style: { fontWeight: 700, textCase: 'UPPER' } }
    ])

    // Undo must revert the committed edit back to the pre-edit style runs.
    expect(editor.undo.canUndo).toBe(true)
    editor.undoAction()

    const afterUndo = expectDefined(editor.graph.getNode(text.id), 'text after undo')
    expect(afterUndo.styleRuns).toEqual([{ start: 6, length: 5, style: { fontWeight: 700 } }])
  })
})
