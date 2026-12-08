import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { createLayoutRunner } from '#core/layout/mutations'

function pageId(graph: SceneGraph): string {
  return graph.getPages()[0].id
}

describe('mutation layout reconciliation', () => {
  test('reflows the previous parent after deletion', async () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    const parent = graph.createNode('FRAME', page, {
      layoutMode: 'HORIZONTAL',
      primaryAxisSizing: 'HUG',
      counterAxisSizing: 'HUG'
    })
    const first = graph.createNode('RECTANGLE', parent.id, { width: 40, height: 20 })
    graph.createNode('RECTANGLE', parent.id, { width: 60, height: 20 })
    const { runLayoutForNode, runMutationWithLayout } = createLayoutRunner(() => graph)
    runLayoutForNode(parent.id)
    expect(parent.width).toBe(100)

    await runMutationWithLayout(() => graph.deleteNode(first.id), page)

    expect(parent.width).toBe(60)
  })

  test('reflows old and new parents after reparenting', async () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    const left = graph.createNode('FRAME', page, {
      layoutMode: 'HORIZONTAL',
      primaryAxisSizing: 'HUG',
      counterAxisSizing: 'HUG'
    })
    const right = graph.createNode('FRAME', page, {
      layoutMode: 'HORIZONTAL',
      primaryAxisSizing: 'HUG',
      counterAxisSizing: 'HUG'
    })
    const child = graph.createNode('RECTANGLE', left.id, { width: 40, height: 20 })
    const { runLayoutForNode, runMutationWithLayout } = createLayoutRunner(() => graph)
    runLayoutForNode(left.id)

    await runMutationWithLayout(() => graph.reparentNode(child.id, right.id), page)

    expect(left.width).toBe(0)
    expect(right.width).toBe(40)
  })

  test('adding a frame to a page does not re-layout unrelated auto-layout frames on that page', async () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    const unrelated = graph.createNode('FRAME', page, {
      name: 'Unrelated',
      layoutMode: 'VERTICAL',
      paddingTop: 10,
      paddingLeft: 10,
      width: 200,
      height: 100
    })
    const unrelatedChild = graph.createNode('RECTANGLE', unrelated.id, {
      name: 'Unrelated child',
      width: 40,
      height: 40
    })
    const { runMutationWithLayout } = createLayoutRunner(() => graph)
    const updated = new Set<string>()
    const unsub = graph.observeNodeChanges({
      created: () => undefined,
      before: (node) => updated.add(node.id)
    })
    try {
      await runMutationWithLayout(() => {
        const added = graph.createNode('FRAME', page, {
          name: 'Added',
          layoutMode: 'HORIZONTAL',
          paddingLeft: 8,
          width: 120,
          height: 40
        })
        graph.createNode('RECTANGLE', added.id, { width: 20, height: 20 })
      }, page)
    } finally {
      unsub()
    }

    expect(updated.has(unrelated.id)).toBe(false)
    expect(updated.has(unrelatedChild.id)).toBe(false)
  })
})
