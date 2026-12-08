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

/** Four component sets, each used on the target page; preparing it lays out every set. */
function setsUsedOnAnotherPage() {
  const graph = new SceneGraph()
  const componentsPage = graph.getPages()[0].id
  const targetPage = graph.addPage('Target').id
  const otherPage = graph.addPage('Other').id
  const setChildIds = new Set<string>()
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
    setChildIds.add(graph.createNode('RECTANGLE', comp.id, { width: 40, height: 20 }).id)
    graph.createInstance(comp.id, targetPage)
  }
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { editor, componentsPage, targetPage, otherPage, setChildIds }
}

/**
 * Runs `run` with a clock that moves 40 ms on every read, so preparing yields after each set,
 * calling `interrupt` on the turn after the first set is laid out, while that yield is pending.
 * Gives how many sets were laid out and the rejections nothing handled.
 */
async function interruptAfterFirstSet(
  editor: ReturnType<typeof createEditor>,
  setChildIds: ReadonlySet<string>,
  interrupt: () => void,
  run: () => Promise<void>
) {
  const originalNow = performance.now.bind(performance)
  let clock = 0
  performance.now = () => {
    clock += 40
    return clock
  }
  const laidOut = new Set<string>()
  const unhandled: unknown[] = []
  const onUnhandled = (reason: unknown) => unhandled.push(reason)
  process.on('unhandledRejection', onUnhandled)
  const unsub = editor.graph.observeNodeChanges({
    created: () => undefined,
    before: (node) => {
      if (!setChildIds.has(node.id) || laidOut.has(node.id)) return
      laidOut.add(node.id)
      // Layout runs on until the preparation awaits its yield; this lands inside that wait.
      if (laidOut.size === 1) queueMicrotask(interrupt)
    }
  })
  try {
    await run()
    // A rejection nothing handles is reported on a later turn.
    await new Promise((resolve) => {
      setTimeout(resolve, 0)
    })
  } finally {
    unsub()
    process.off('unhandledRejection', onUnhandled)
    performance.now = originalNow
  }
  return { laidOutSets: laidOut.size, unhandled }
}

describe('a page switch superseded during a yield between component set layouts', () => {
  test('a newer switch leaves the older one without effect', async () => {
    const { editor, componentsPage, targetPage, otherPage, setChildIds } = setsUsedOnAnotherPage()
    expect(editor.state.currentPageId).toBe(componentsPage)
    let newer: Promise<void> = Promise.resolve()
    const pageChanges: string[] = []
    editor.onEditorEvent('page:changed', (pageId) => pageChanges.push(pageId))

    const { laidOutSets, unhandled } = await interruptAfterFirstSet(
      editor,
      setChildIds,
      () => {
        newer = editor.switchPage(otherPage)
      },
      async () => {
        await editor.switchPage(targetPage)
        await newer
      }
    )

    expect(laidOutSets).toBe(1)
    expect(editor.state.currentPageId).toBe(otherPage)
    expect(pageChanges).toEqual([otherPage])
    expect(unhandled).toEqual([])
  })

  test('an abort leaves the switch without effect and rejects only to its caller', async () => {
    const { editor, componentsPage, targetPage, setChildIds } = setsUsedOnAnotherPage()
    const controller = new AbortController()
    let rejection: unknown

    const { laidOutSets, unhandled } = await interruptAfterFirstSet(
      editor,
      setChildIds,
      () => controller.abort(),
      async () => {
        await editor.switchPage(targetPage, { signal: controller.signal }).catch((error) => {
          rejection = error
        })
      }
    )

    expect(rejection).toBeInstanceOf(DOMException)
    expect((rejection as DOMException).name).toBe('AbortError')
    expect(laidOutSets).toBe(1)
    expect(editor.state.currentPageId).toBe(componentsPage)
    expect(unhandled).toEqual([])
  })
})
