import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'

import { createLayoutSelectionState } from '#vue/controls/layout/helpers'

const panels = {
  value: new Proxy({}, { get: (_target, key) => String(key) })
} as never

describe('a layer inside a grid', () => {
  test('is recognised so its placement controls show, and a grid frame is not', () => {
    const editor = createEditor()
    try {
      const pageId = editor.graph.getPages()[0].id
      const grid = editor.graph.createNode('FRAME', pageId, {
        name: 'Grid',
        width: 300,
        height: 200,
        layoutMode: 'GRID',
        gridTemplateColumns: [{ sizing: 'FR', value: 1 }],
        gridTemplateRows: [{ sizing: 'FR', value: 1 }]
      })
      const child = editor.graph.createNode('RECTANGLE', grid.id, { width: 40, height: 30 })
      const plain = editor.graph.createNode('FRAME', pageId, {
        name: 'Plain',
        width: 200,
        height: 200
      })
      const plainChild = editor.graph.createNode('RECTANGLE', plain.id, { width: 20, height: 20 })

      editor.select([child.id])
      const inGrid = createLayoutSelectionState(editor, panels)
      expect(inGrid.isGridChild.value).toBe(true)
      expect(inGrid.isGrid.value).toBe(false)

      editor.select([grid.id])
      expect(createLayoutSelectionState(editor, panels).isGridChild.value).toBe(false)

      editor.select([plainChild.id])
      expect(createLayoutSelectionState(editor, panels).isGridChild.value).toBe(false)
    } finally {
      editor.dispose()
    }
  })
})
