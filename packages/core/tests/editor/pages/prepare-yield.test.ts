import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { createEditor } from '#core/editor/create'

describe('preparePage cooperative layout', () => {
  test('yields to the event loop between component set layouts on a page switch', async () => {
    const graph = new SceneGraph()
    const componentsPage = graph.getPages()[0].id
    const targetPage = graph.addPage('Target')

    const setChildIds: string[] = []
    for (let i = 0; i < 4; i++) {
      const set = graph.createNode('COMPONENT_SET', componentsPage, {
        name: `Set ${i}`,
        layoutMode: 'VERTICAL',
        primaryAxisSizing: 'HUG',
        counterAxisSizing: 'HUG'
      })
      const comp = graph.createNode('COMPONENT', set.id, {
        name: `Variant ${i}`,
        layoutMode: 'HORIZONTAL',
        paddingLeft: 12,
        width: 100,
        height: 40
      })
      const child = graph.createNode('RECTANGLE', comp.id, { width: 40, height: 20 })
      setChildIds.push(child.id)
      graph.createInstance(comp.id, targetPage.id)
    }

    const editor = createEditor({ graph, skipInitialGraphSetup: true })

    const originalNow = performance.now.bind(performance)
    let clock = 0
    performance.now = () => {
      clock += 40
      return clock
    }

    let laidOutSets = 0
    let turnRanMidLayout = false
    let scheduled = false
    const seen = new Set<string>()
    const unsub = editor.graph.observeNodeChanges({
      created: () => undefined,
      before: (node) => {
        if (!setChildIds.includes(node.id) || seen.has(node.id)) return
        seen.add(node.id)
        laidOutSets += 1
        if (!scheduled) {
          scheduled = true
          const channel = new MessageChannel()
          channel.port1.onmessage = () => {
            channel.port1.close()
            channel.port2.close()
            if (laidOutSets < setChildIds.length) turnRanMidLayout = true
          }
          channel.port2.postMessage(undefined)
        }
      }
    })

    try {
      await editor.preparePage(targetPage.id)
    } finally {
      unsub()
      performance.now = originalNow
    }

    expect(laidOutSets).toBe(4)
    expect(turnRanMidLayout).toBe(true)
  })
})
