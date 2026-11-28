import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { mixedTextStyleKeys } from '@pairdraw/core/text'

function text(editor: ReturnType<typeof createEditor>, runs: { start: number; length: number; style: Record<string, unknown> }[]) {
  const node = editor.graph.createNode('TEXT', editor.state.currentPageId, {
    text: 'Hello world',
    fontFamily: 'Inter',
    fontSize: 16,
    styleRuns: runs as never
  })
  return node
}

describe('a text whose characters differ', () => {
  test('names the style a range gives some characters and the layer does not', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 0, length: 5, style: { fontSize: 20 } }])
    expect(mixedTextStyleKeys(node)).toEqual(['fontSize'])
  })

  test('does not call a range equal to the layer mixed', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 0, length: 5, style: { fontSize: 16 } }])
    expect(mixedTextStyleKeys(node)).toEqual([])
  })

  test('reports the key once when two ranges differ from the layer', () => {
    const editor = createEditor()
    const node = text(editor, [
      { start: 0, length: 2, style: { fontSize: 20 } },
      { start: 3, length: 2, style: { fontSize: 24 } }
    ])
    expect(mixedTextStyleKeys(node)).toEqual(['fontSize'])
  })

  test('looks only at the characters a range covers', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 6, length: 5, style: { fontSize: 20 } }])
    expect(mixedTextStyleKeys(node, 0, 5)).toEqual([])
    expect(mixedTextStyleKeys(node, 6, 11)).toEqual(['fontSize'])
  })

  test('the editor reports the layer as mixed for the panel', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 0, length: 5, style: { fontSize: 20 } }])
    editor.select([node.id])
    expect(editor.isTextStyleMixed(node.id, 'fontSize')).toBe(true)
    expect(editor.isTextStyleMixed(node.id, 'fontFamily')).toBe(false)
  })
})
