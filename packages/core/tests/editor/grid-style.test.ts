import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import type { LayoutGrid, SceneGraph } from '@pairdraw/scene-graph'
import { layoutGridCount } from '@pairdraw/scene-graph/layout'

const columns: LayoutGrid[] = [
  { visible: true, pattern: 'COLUMNS', count: 4, gutterSize: 16, offset: 20 }
]
const rows: LayoutGrid[] = [{ visible: true, pattern: 'ROWS', count: 3, gutterSize: 12 }]

function frames(graph: SceneGraph, pageId: string) {
  const first = graph.createNode('FRAME', pageId, { name: 'A', width: 300, height: 200 })
  const second = graph.createNode('FRAME', pageId, { name: 'B', width: 300, height: 200 })
  graph.updateNode(first.id, { layoutGrids: structuredClone(columns) })
  graph.updateNode(second.id, { layoutGrids: structuredClone(rows) })
  return { first, second }
}

describe('a layout grid style created from the selection', () => {
  test('binds every selected frame in one undo step', () => {
    const editor = createEditor()
    try {
      const pageId = editor.graph.getPages()[0].id
      const { first, second } = frames(editor.graph, pageId)
      editor.select([first.id, second.id])

      const style = editor.createStyleFromSelection('grid', 'Grid/Standard')
      expect(style?.sharedStyleType).toBe('GRID')
      expect(style?.layoutGrids).toEqual(columns)
      expect(editor.graph.getNode(first.id)?.gridStyleId).toBe(style?.source.id)
      expect(editor.graph.getNode(second.id)?.gridStyleId).toBe(style?.source.id)

      expect(editor.undo.undo()).toBe('Create style')
      expect(editor.graph.getNode(first.id)?.gridStyleId ?? null).toBeNull()
      expect(editor.graph.getNode(second.id)?.gridStyleId ?? null).toBeNull()
    } finally {
      editor.dispose()
    }
  })

  test('saves and reopens as a GRID style with its guides and bindings', async () => {
    const editor = createEditor()
    let styleId: string | undefined
    try {
      const pageId = editor.graph.getPages()[0].id
      const { first, second } = frames(editor.graph, pageId)
      editor.select([first.id, second.id])
      const created = editor.createStyleFromSelection('grid', 'Grid/Standard')
      if (!created?.source.id) throw new Error('no grid style created')
      styleId = created.source.id
      expect(styleId).toBeDefined()
      const bytes = await exportFigFile(editor.graph)
      const reopened = await parseFigFile(bytes.slice().buffer)
      const style = [...reopened.nodes.values()].find((node) => node.sharedStyleType === 'GRID')
      expect(style?.name).toBe('Grid/Standard')
      // The archive stores columns as STRIPES along X, so compare with the frame they came from.
      const source = [...reopened.nodes.values()].find((node) => node.name === 'A')
      expect(style?.layoutGrids).toEqual(source?.layoutGrids)
      const [grid] = style?.layoutGrids ?? []
      expect(grid && layoutGridCount(grid)).toBe(4)
      expect(grid?.gutterSize).toBe(16)
      expect(grid?.offset).toBe(20)
      const bound = [...reopened.nodes.values()].filter(
        (node) => node.gridStyleId === style?.source.id
      )
      expect(bound.map((node) => node.name).sort()).toEqual(['A', 'B'])
    } finally {
      editor.dispose()
    }
  })

  test('needs a selected frame that carries guides', () => {
    const editor = createEditor()
    try {
      const pageId = editor.graph.getPages()[0].id
      const empty = editor.graph.createNode('FRAME', pageId, {
        name: 'Empty',
        width: 100,
        height: 100
      })
      editor.select([empty.id])
      expect(editor.canCreateStyle('grid')).toBe(false)
      expect(editor.createStyleFromSelection('grid', 'Nothing')).toBeNull()
    } finally {
      editor.dispose()
    }
  })
})
