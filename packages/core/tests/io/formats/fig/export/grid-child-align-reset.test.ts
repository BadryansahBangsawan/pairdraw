import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import { SceneGraph } from '@pairdraw/scene-graph'

function gridChild(graph: SceneGraph) {
  const page = graph.getPages()[0]
  const frame = graph.createNode('FRAME', page.id, {
    width: 100,
    height: 100,
    layoutMode: 'GRID',
    gridTemplateColumns: [{ sizing: 'FIXED', value: 100 }],
    gridTemplateRows: [{ sizing: 'FIXED', value: 100 }]
  })
  return graph.createNode('RECTANGLE', frame.id, {
    name: 'Cell',
    width: 20,
    height: 20,
    gridChildHorizontalAlign: 'CENTER',
    gridChildVerticalAlign: 'MAX'
  })
}

/** A child as a reopened Figma file has it: the model value plus the archive's own record. */
function imported(graph: SceneGraph, child: ReturnType<typeof gridChild>) {
  graph.updateNode(child.id, {
    source: {
      ...child.source,
      id: '1:2',
      editedFields: [],
      fig: {
        ...child.source.fig,
        rawNodeFields: { gridChildHorizontalAlign: 'CENTER', gridChildVerticalAlign: 'MAX' }
      }
    }
  })
}

describe('resetting a grid child alignment to AUTO', () => {
  test('saves AUTO over the alignment the archive carries', async () => {
    const graph = new SceneGraph()
    const child = gridChild(graph)
    imported(graph, child)
    const editor = createEditor({ graph, skipInitialGraphSetup: true })
    editor.updateNodeWithUndo(
      child.id,
      { gridChildHorizontalAlign: 'AUTO', gridChildVerticalAlign: 'AUTO' },
      'Align'
    )

    const bytes = await exportFigFile(graph)
    const record = parseFigBuffer(new Uint8Array(bytes)).nodeChanges.find(
      (change) => change.name === 'Cell'
    )
    expect([record?.gridChildHorizontalAlign, record?.gridChildVerticalAlign]).toEqual([
      'AUTO',
      'AUTO'
    ])
    const reopened = await parseFigFile(new Uint8Array(bytes))
    const copy = [...reopened.nodes.values()].find(
      (node) => node.name === 'Cell' && node.type === 'RECTANGLE'
    )
    expect([copy?.gridChildHorizontalAlign, copy?.gridChildVerticalAlign]).toEqual(['AUTO', 'AUTO'])
  })

  test('a child the file never aligned gets no alignment field', async () => {
    const graph = new SceneGraph()
    const child = gridChild(graph)
    graph.updateNode(child.id, { gridChildHorizontalAlign: 'AUTO', gridChildVerticalAlign: 'AUTO' })

    const bytes = await exportFigFile(graph)
    const record = parseFigBuffer(new Uint8Array(bytes)).nodeChanges.find(
      (change) => change.name === 'Cell'
    )
    expect(record && 'gridChildHorizontalAlign' in record).toBe(false)
    expect(record && 'gridChildVerticalAlign' in record).toBe(false)
    const reopened = await parseFigFile(new Uint8Array(bytes))
    const copy = [...reopened.nodes.values()].find(
      (node) => node.name === 'Cell' && node.type === 'RECTANGLE'
    )
    expect([copy?.gridChildHorizontalAlign, copy?.gridChildVerticalAlign]).toEqual(['AUTO', 'AUTO'])
  })
})
