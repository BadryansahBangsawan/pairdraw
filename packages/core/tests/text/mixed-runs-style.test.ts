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
    // Inside one run every character agrees, so the row shows that value rather than Mixed.
    expect(mixedTextStyleKeys(node, 6, 11)).toEqual([])
    expect(mixedTextStyleKeys(node, 3, 8)).toEqual(['fontSize'])
  })

  test('the editor reports the layer as mixed for the panel', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 0, length: 5, style: { fontSize: 20 } }])
    editor.select([node.id])
    expect(editor.isTextStyleMixed(node.id, 'fontSize')).toBe(true)
    expect(editor.isTextStyleMixed(node.id, 'fontFamily')).toBe(false)
  })

  test('is not mixed when every character carries the same value, even above the layer', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 0, length: 13, style: { fontWeight: 700 } }])
    expect(mixedTextStyleKeys(node)).toEqual([])
    editor.select([node.id])
    expect(editor.isTextStyleMixed(node.id, 'fontWeight')).toBe(false)
  })

  test('is mixed when only some characters carry the other value', () => {
    const editor = createEditor()
    const node = text(editor, [{ start: 0, length: 5, style: { fontWeight: 700 } }])
    expect(mixedTextStyleKeys(node)).toEqual(['fontWeight'])
  })

  test('is mixed when a gap keeps the layer value between equal runs', () => {
    const editor = createEditor()
    const node = text(editor, [
      { start: 0, length: 5, style: { fontWeight: 700 } },
      { start: 5, length: 3, style: { fontWeight: 700 } }
    ])
    expect(mixedTextStyleKeys(node)).toEqual(['fontWeight'])
  })
})
