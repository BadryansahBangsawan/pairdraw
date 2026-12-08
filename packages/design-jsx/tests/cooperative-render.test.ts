import { describe, expect, test } from 'bun:test'

import { createDesignJSXRenderer, type RenderScheduler } from '#design-jsx/index'

import { SceneGraph } from '@pairdraw/scene-graph'

const renderer = createDesignJSXRenderer<never>({
  icon: () => Promise.resolve(null),
  svg: () => null,
  createArtwork: () => {
    throw new Error('No artwork in these tests')
  },
  layout: () => {
    // Node creation does not depend on layout here.
  },
  vectorBounds: () => {
    throw new Error('No vectors in these tests')
  }
})

/** A clock that advances as work runs, and counts the turns the page is given. */
function countingScheduler(perCallMs: number): {
  scheduler: RenderScheduler
  yields: () => number
} {
  let clock = 0
  let yields = 0
  return {
    scheduler: {
      now: () => {
        clock += perCallMs
        return clock
      },
      yield: () => {
        yields += 1
        return Promise.resolve()
      }
    },
    yields: () => yields
  }
}

describe('cooperative Design JSX rendering', () => {
  test('hands the page a turn while a render of many layers runs', async () => {
    const { scheduler, yields } = countingScheduler(5)
    const graph = new SceneGraph()
    const cards = Array.from({ length: 40 }, (_, index) => `<Frame name="Card ${index}" />`).join(
      ''
    )

    const [result] = await renderer.renderJSX(graph, `<Frame name="Grid">${cards}</Frame>`, {
      scheduler
    })

    expect(yields()).toBeGreaterThan(0)
    expect(graph.getNode(result.id)?.childIds).toHaveLength(40)
  })

  test('does not hand the page a turn for a small render', async () => {
    const { scheduler, yields } = countingScheduler(5)
    const graph = new SceneGraph()

    await renderer.renderJSX(graph, '<Frame name="Only" />', { scheduler })

    expect(yields()).toBe(0)
  })

  test('pauses graph change observers while yielding so outside writes stay separate', async () => {
    const graph = new SceneGraph()
    const events: string[] = []
    const unobserve = graph.observeNodeChanges({
      created: () => undefined,
      before: () => undefined,
      pause: () => events.push('pause'),
      resume: () => events.push('resume')
    })
    let clock = 0
    const scheduler: RenderScheduler = {
      now: () => {
        clock += 20
        return clock
      },
      yield: async () => {
        events.push('yield')
        await Promise.resolve()
      }
    }

    try {
      await renderer.renderJSX(
        graph,
        '<Frame name="Grid"><Frame name="A" /><Frame name="B" /></Frame>',
        { scheduler }
      )
    } finally {
      unobserve()
    }

    expect(events.slice(0, 3)).toEqual(['pause', 'yield', 'resume'])
  })

  test('aborts cleanly with no orphans when the parent frame is deleted mid-render', async () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const container = graph.createNode('FRAME', pageId, { name: 'Container' })
    let clock = 0
    let deleted = false
    const scheduler: RenderScheduler = {
      now: () => {
        clock += 20
        return clock
      },
      yield: async () => {
        if (!deleted) {
          deleted = true
          graph.deleteNode(container.id)
        }
        await Promise.resolve()
      }
    }

    await expect(
      renderer.renderJSX(
        graph,
        '<Frame name="Grid"><Frame name="A" /><Frame name="B" /><Frame name="C" /></Frame>',
        { parentId: container.id, scheduler }
      )
    ).rejects.toThrow(/removed while rendering/i)

    expect(graph.getNode(container.id)).toBeUndefined()
    expect(graph.getChildren(pageId)).toEqual([])
  })

  test('cleans up earlier roots when a later root is deleted mid-render', async () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    let clock = 0
    let deleted = false
    const scheduler: RenderScheduler = {
      now: () => {
        clock += 20
        return clock
      },
      yield: async () => {
        if (!deleted) {
          const second = graph.getChildren(pageId).find((node) => node.name === 'Second')
          if (second) {
            deleted = true
            graph.deleteNode(second.id)
          }
        }
        await Promise.resolve()
      }
    }

    await expect(
      renderer.renderJSX(
        graph,
        '<><Frame name="First" /><Frame name="Second"><Frame name="Child 1" /><Frame name="Child 2" /></Frame></>',
        { parentId: pageId, scheduler }
      )
    ).rejects.toThrow(/removed while rendering/i)

    expect(graph.getChildren(pageId)).toEqual([])
  })

  test('cleans up the in-progress root when a nested child is deleted mid-render', async () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    let clock = 0
    let deleted = false
    const scheduler: RenderScheduler = {
      now: () => {
        clock += 60
        return clock
      },
      yield: async () => {
        if (!deleted) {
          const child2 = [...graph.getAllNodes()].find((node) => node.name === 'Child 2')
          if (child2) {
            deleted = true
            graph.deleteNode(child2.id)
          }
        }
        await Promise.resolve()
      }
    }

    await expect(
      renderer.renderJSX(
        graph,
        '<><Frame name="First" /><Frame name="Second"><Frame name="Child 1" /><Frame name="Child 2" /><Frame name="Child 3" /></Frame></>',
        { parentId: pageId, scheduler }
      )
    ).rejects.toThrow(/removed while rendering/i)

    expect(deleted).toBe(true)
    expect(graph.getChildren(pageId)).toEqual([])
  })

  test('yields less frequently when the page is hidden to avoid background timer throttling', async () => {
    let clock = 0
    let yields = 0
    const scheduler: RenderScheduler = {
      now: () => {
        clock += 10
        return clock
      },
      yield: () => {
        yields += 1
        return Promise.resolve()
      },
      isHidden: () => true
    }
    const graph = new SceneGraph()
    const cards = Array.from({ length: 15 }, (_, index) => `<Frame name="Card ${index}" />`).join(
      ''
    )

    await renderer.renderJSX(graph, `<Frame name="Grid">${cards}</Frame>`, { scheduler })

    // 16 layers * 10ms = 160ms < 250ms hidden budget: 0 yields (would have yielded ~8x when visible).
    expect(yields).toBe(0)
  })

  test('does not count time spent yielded against the next work budget', async () => {
    let clock = 0
    let yields = 0
    const scheduler: RenderScheduler = {
      now: () => {
        clock += 4
        return clock
      },
      yield: () => {
        yields += 1
        // Simulate a 40 ms browser paint/frame happening while yielded.
        clock += 40
        return Promise.resolve()
      }
    }
    const graph = new SceneGraph()
    const cards = Array.from({ length: 24 }, (_, index) => `<Frame name="Card ${index}" />`).join(
      ''
    )

    await renderer.renderJSX(graph, `<Frame name="Grid">${cards}</Frame>`, { scheduler })

    // 25 layers * 4 ms = 100 ms of work; must yield only a handful of times, not on every layer.
    expect(yields).toBeGreaterThan(0)
    expect(yields).toBeLessThanOrEqual(6)
  })
})
