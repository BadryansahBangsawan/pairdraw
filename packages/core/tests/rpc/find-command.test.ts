import { describe, expect, test } from 'bun:test'

import { executeRPCCommand, type FindNodeResult } from '@pairdraw/core/rpc'
import { SceneGraph } from '@pairdraw/scene-graph'

describe('find command', () => {
  // A rectangle read from a .fig file keeps Figma's ROUNDED_RECTANGLE type.
  test('type RECTANGLE also finds rectangles stored as ROUNDED_RECTANGLE', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    if (!page) throw new Error('The graph has no page')
    graph.createNode('RECTANGLE', page.id, { name: 'Drawn' })
    graph.createNode('ROUNDED_RECTANGLE', page.id, { name: 'Imported' })
    graph.createNode('ELLIPSE', page.id, { name: 'Circle' })

    const found = (await executeRPCCommand(graph, 'find', {
      type: 'rectangle'
    })) as FindNodeResult[]

    expect(found.map((node) => node.name).toSorted()).toEqual(['Drawn', 'Imported'])
  })
})
