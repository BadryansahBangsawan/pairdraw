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
})
