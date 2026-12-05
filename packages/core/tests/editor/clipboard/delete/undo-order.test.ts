import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'

function stack() {
  const editor = createEditor()
  const pageId = editor.graph.getPages()[0].id
  const layer = (name: string) =>
    editor.graph.createNode('RECTANGLE', pageId, { name, width: 10, height: 10 }).id
  const ids = { a: layer('A'), b: layer('B'), x: layer('X') }
  const order = () => editor.graph.getChildren(pageId).map((node) => node.name)
  return { editor, ids, order }
}

describe('undoing a delete of several layers', () => {
  test('puts adjacent layers back in their stacking order', () => {
    const { editor, ids, order } = stack()
    editor.select([ids.a, ids.b])

    editor.deleteSelected()
    editor.undo.undo()

    expect(order()).toEqual(['A', 'B', 'X'])
  })

  test('puts them back whatever order they were selected in', () => {
    const { editor, ids, order } = stack()
    editor.select([ids.b, ids.a])

    editor.deleteSelected()
    editor.undo.undo()

    expect(order()).toEqual(['A', 'B', 'X'])
  })
})
