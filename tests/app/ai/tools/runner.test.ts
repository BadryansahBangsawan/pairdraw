import 'fake-indexeddb/auto'
import { afterEach, beforeEach, expect, test } from 'bun:test'

import { ALL_TOOLS } from '@pairdraw/core/tools'
import { SceneGraph } from '@pairdraw/scene-graph'
import { allowDesignValue, createDesignMemory } from '@pairdraw/scene-graph/design-memory'

import { runEditorTool } from '@/app/ai/tools/runner'
import { makeFigmaFromStore } from '@/app/automation/bridge/figma-factory'
import { createEditorStore, type EditorStore } from '@/app/editor/session/create'
import { createDeferred } from '@/app/runtime/deferred'

import { expectDefined } from '#tests/helpers/assert'

let store: EditorStore

beforeEach(() => {
  // The automation FigmaAPI reads the viewport size from the window.
  Object.assign(globalThis, { window: { innerWidth: 1024, innerHeight: 768 } })
  store = createEditorStore(new SceneGraph())
})

afterEach(() => {
  store.dispose()
  Reflect.deleteProperty(globalThis, 'window')
})

test('a call cancelled while it waits for its turn edits nothing', async () => {
  const createShape = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'create_shape'),
    'create_shape'
  )
  const pageId = store.state.currentPageId
  const figma = makeFigmaFromStore(store, pageId)
  // A first edit holds the document's lock until the test lets it finish.
  const held = createDeferred<undefined>()
  const first = runEditorTool({
    store,
    figma,
    def: { ...createShape, execute: () => held.promise },
    args: {},
    source: 'WebMCP'
  })
  const cancel = new AbortController()
  const queued = runEditorTool({
    store,
    figma,
    def: createShape,
    args: { type: 'RECTANGLE', x: 0, y: 0, width: 40, height: 20 },
    source: 'WebMCP',
    signal: cancel.signal
  })
  cancel.abort()
  held.resolve(undefined)

  await first
  await expect(queued).rejects.toThrow()
  expect(store.graph.getChildren(pageId)).toEqual([])
  expect(store.undo.peekUndo()).toBeUndefined()
})

test('undoing an asynchronous tool call returns the document to saved', async () => {
  const tool = (name: string) =>
    expectDefined(
      ALL_TOOLS.find((candidate) => candidate.name === name),
      name
    )
  const pageId = store.state.currentPageId
  const figma = makeFigmaFromStore(store, pageId)
  const ids = [0, 20, 40].map(
    (x) => store.graph.createNode('RECTANGLE', pageId, { x, y: x / 2, width: 100, height: 70 }).id
  )
  store.markDocumentSaved()

  await runEditorTool({ store, figma, def: tool('arrange'), args: { ids }, source: 'MCP' })
  await Promise.resolve()
  expect(store.hasUnsavedChanges()).toBe(true)

  store.undo.undo()
  await Promise.resolve()
  expect(store.hasUnsavedChanges()).toBe(false)
})

test('a structural call that throws part way leaves the document as it was', async () => {
  const evalTool = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'eval'),
    'eval'
  )
  const pageId = store.state.currentPageId
  const figma = makeFigmaFromStore(store, pageId)
  const card = store.graph.createNode('FRAME', pageId, { name: 'Card', width: 100, height: 60 })
  store.markDocumentSaved()
  const before = store.snapshotPage(pageId)

  const call = runEditorTool({
    store,
    figma,
    def: evalTool,
    args: {
      code: `
        const card = figma.getNodeById(${JSON.stringify(card.id)})
        card.name = 'Renamed'
        card.appendChild(figma.createRectangle())
        figma.currentPage.appendChild(figma.createEllipse())
        throw new Error('script failed')
      `
    },
    source: 'MCP'
  })

  await expect(call).rejects.toThrow('script failed')
  await Promise.resolve()
  expect(store.snapshotPage(pageId)).toEqual(before)
  expect(store.undo.peekUndo()).toBeUndefined()
  expect(store.hasUnsavedChanges()).toBe(false)
})

test('a batch edits a document larger than the atomic transaction limit', async () => {
  const batchUpdate = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'batch_update'),
    'batch_update'
  )
  const pageId = store.state.currentPageId
  // Past MAX_TRANSACTION_NODES (10_000): the atomic path refuses the whole document.
  for (let i = 0; i < 12_000; i++) {
    store.graph.createNode('RECTANGLE', pageId, { name: `Layer ${i}`, width: 10, height: 10 })
  }
  const target = store.graph.createNode('FRAME', pageId, {
    name: 'Card',
    width: 100,
    height: 60,
    layoutMode: 'VERTICAL'
  })
  const figma = makeFigmaFromStore(store, pageId)

  const result = (await runEditorTool({
    store,
    figma,
    def: batchUpdate,
    args: { operations: [{ id: target.id, props: { spacing: 8, opacity: 0.5 } }] },
    source: 'MCP'
  })) as { updated?: number; error?: string }

  expect(result.error).toBeUndefined()
  expect(result.updated).toBe(1)
  const edited = store.graph.getNode(target.id)
  expect(edited?.itemSpacing).toBe(8)
  expect(edited?.opacity).toBe(0.5)
})

test('a batch that throws part way through leaves the large document as it was', async () => {
  const batchUpdate = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'batch_update'),
    'batch_update'
  )
  const pageId = store.state.currentPageId
  for (let i = 0; i < 12_000; i++) {
    store.graph.createNode('RECTANGLE', pageId, { name: `Layer ${i}`, width: 10, height: 10 })
  }
  const frame = store.graph.createNode('FRAME', pageId, { name: 'Card', width: 100, height: 60 })
  // sizing_horizontal FILL on a rectangle whose parent is the page throws mid-apply: the first
  // op (name) has already applied when the second one fails, so the whole batch must roll back.
  const loose = store.graph.createNode('RECTANGLE', pageId, {
    name: 'Loose',
    width: 10,
    height: 10
  })
  const figma = makeFigmaFromStore(store, pageId)
  store.markDocumentSaved()
  const before = store.snapshotPage(pageId)
  const call = runEditorTool({
    store,
    figma,
    def: batchUpdate,
    args: {
      operations: [
        { id: frame.id, props: { name: 'Renamed' } },
        { id: loose.id, props: { sizing_horizontal: 'FILL' } }
      ]
    },
    source: 'MCP'
  })

  await expect(call).rejects.toThrow()
  await Promise.resolve()
  expect(store.snapshotPage(pageId)).toEqual(before)
  expect(store.undo.peekUndo()).toBeUndefined()
  expect(store.hasUnsavedChanges()).toBe(false)
})

test("an agent's off-system color is refused and put back; a person's is not", async () => {
  const setFill = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'set_fill'),
    'set_fill'
  )
  const pageId = store.state.currentPageId
  store.setDesignMemory(allowDesignValue(createDesignMemory(), 'colors', '#1A73E8'))
  const card = store.graph.createNode('RECTANGLE', pageId, { name: 'Card', width: 100, height: 60 })
  const figma = makeFigmaFromStore(store, pageId)
  const before = store.graph.getNode(card.id)?.fills
  const undoBefore = store.undo.peekUndo()

  const refused = await runEditorTool({
    store,
    figma,
    def: setFill,
    args: { id: card.id, color: '#FF00AA' },
    source: 'MCP'
  })
  expect(refused).toMatchObject({
    error: expect.stringContaining('nearest allowed: #1A73E8'),
    design_memory: { refused: [expect.objectContaining({ value: '#FF00AA', nodeId: card.id })] }
  })
  expect(store.graph.getNode(card.id)?.fills).toEqual(before)
  expect(store.undo.peekUndo()).toBe(undoBefore)

  store.updateNodeWithUndo(card.id, {
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 2 / 3, a: 1 } }]
  })
  expect(store.graph.getNode(card.id)?.fills[0]?.color.g).toBe(0)
})

test('an agent edit with an off-scale gap goes through with a warning', async () => {
  const batchUpdate = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'batch_update'),
    'batch_update'
  )
  const pageId = store.state.currentPageId
  store.setDesignMemory(allowDesignValue(createDesignMemory(), 'spacing', 16))
  const stack = store.graph.createNode('FRAME', pageId, { name: 'Stack', layoutMode: 'VERTICAL' })
  const result = await runEditorTool({
    store,
    figma: makeFigmaFromStore(store, pageId),
    def: batchUpdate,
    args: { operations: [{ id: stack.id, props: { spacing: 13 } }] },
    source: 'MCP'
  })
  expect(store.graph.getNode(stack.id)?.itemSpacing).toBe(13)
  expect(result).toMatchObject({
    design_memory: { violations: [expect.objectContaining({ group: 'spacing', value: 13 })] }
  })
})

function withYieldingClock<T>(run: () => Promise<T>): Promise<T> {
  const originalNow = performance.now.bind(performance)
  let clock = 0
  performance.now = () => {
    clock += 20
    return clock
  }
  return run().finally(() => {
    performance.now = originalNow
  })
}

function renderTool() {
  return expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'render'),
    'render'
  )
}

function fiveCardJsx(rootName = 'Agent Grid'): string {
  const cards = Array.from({ length: 5 }, (_, i) => `<Frame name="Card ${i}" />`).join('')
  return `<Frame name="${rootName}">${cards}</Frame>`
}

/** Runs `action` on the next task after the first node of a yielding render is created. */
function onFirstRenderYield(targetStore: EditorStore, action: () => void): () => void {
  let scheduled = false
  const stop = targetStore.onEditorEvent('node:created', () => {
    if (scheduled) return
    scheduled = true
    const channel = new MessageChannel()
    channel.port1.onmessage = () => {
      channel.port1.close()
      channel.port2.close()
      action()
    }
    channel.port2.postMessage(undefined)
  })
  return stop
}

test('user edit made while an agent render yields stays out of the agent undo entry', async () => {
  await withYieldingClock(async () => {
    const pageId = store.state.currentPageId
    const unrelated = store.graph.createNode('RECTANGLE', pageId, {
      name: 'Unrelated',
      x: 10,
      y: 20,
      width: 50,
      height: 50,
      fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 0, g: 0, b: 0, a: 1 } }]
    })
    let userEdited = false
    const stop = onFirstRenderYield(store, () => {
      userEdited = true
      store.updateNodeWithUndo(
        unrelated.id,
        {
          x: 200,
          fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }]
        },
        'Recolor'
      )
    })

    try {
      await runEditorTool({
        store,
        figma: makeFigmaFromStore(store, pageId),
        def: renderTool(),
        args: { jsx: fiveCardJsx() },
        source: 'MCP'
      })
    } finally {
      stop()
    }

    expect(userEdited).toBe(true)
    expect(store.undo.undoLabel).toBe('MCP: render')
    store.undoAction()
    expect(store.graph.getChildren(pageId).map((node) => node.id)).toEqual([unrelated.id])
    expect(store.graph.getNode(unrelated.id)?.x).toBe(200)
    expect(store.graph.getNode(unrelated.id)?.fills[0]?.color.r).toBe(1)

    expect(store.undo.undoLabel).toBe('Recolor')
    store.undoAction()
    expect(store.graph.getNode(unrelated.id)?.x).toBe(10)
    expect(store.graph.getNode(unrelated.id)?.fills[0]?.color.r).toBe(0)
  })
})

test('user edit made while an agent render yields is not rolled back when render throws or guard refuses', async () => {
  await withYieldingClock(async () => {
    const pageId = store.state.currentPageId
    const unrelated = store.graph.createNode('RECTANGLE', pageId, {
      name: 'Unrelated',
      x: 10,
      width: 50,
      height: 50
    })
    // Case 1: render throws mid-way after yielding (invalid element at end), user drags unrelated without committing yet.
    let dragged = false
    const stop1 = onFirstRenderYield(store, () => {
      dragged = true
      store.graph.updateNode(unrelated.id, { x: 180 })
    })
    try {
      await expect(
        runEditorTool({
          store,
          figma: makeFigmaFromStore(store, pageId),
          def: renderTool(),
          args: {
            jsx: '<Frame name="Bad"><Frame name="A" /><Frame name="B" /><Text><Frame name="Illegal" /></Text></Frame>'
          },
          source: 'MCP'
        })
      ).rejects.toThrow()
    } finally {
      stop1()
    }
    expect(dragged).toBe(true)
    expect(store.graph.getNode(unrelated.id)?.x).toBe(180)
    expect(store.graph.getChildren(pageId).map((node) => node.id)).toEqual([unrelated.id])

    // Case 2: design guard refuses an off-system color, user edits unrelated mid-render.
    store.setDesignMemory(allowDesignValue(createDesignMemory(), 'colors', '#1A73E8'))
    let editedForGuard = false
    const stop2 = onFirstRenderYield(store, () => {
      editedForGuard = true
      store.updateNodeWithUndo(unrelated.id, { x: 320 }, 'Move')
    })
    try {
      await runEditorTool({
        store,
        figma: makeFigmaFromStore(store, pageId),
        def: renderTool(),
        args: {
          jsx: '<Frame name="OffSystem" style={{background: "#FF00AA"}}><Frame name="A" /><Frame name="B" /></Frame>'
        },
        source: 'MCP'
      })
    } finally {
      stop2()
    }
    expect(editedForGuard).toBe(true)
    expect(store.graph.getNode(unrelated.id)?.x).toBe(320)
  })
})

test('deleting the render parent, switching pages, or closing the tab mid-render stays safe', async () => {
  await withYieldingClock(async () => {
    const pageId = store.state.currentPageId
    // 1. Delete parent frame mid-render: aborts cleanly with no orphans.
    const parentFrame = store.graph.createNode('FRAME', pageId, {
      name: 'Parent',
      width: 200,
      height: 200
    })
    let deletedParent = false
    const stopDelete = onFirstRenderYield(store, () => {
      deletedParent = true
      store.recordEdit({ label: 'Delete' }, () => store.graph.deleteNode(parentFrame.id))
    })
    try {
      await expect(
        runEditorTool({
          store,
          figma: makeFigmaFromStore(store, pageId),
          def: renderTool(),
          args: { parent_id: parentFrame.id, jsx: fiveCardJsx('Inside Parent') },
          source: 'MCP'
        })
      ).rejects.toThrow(/removed while rendering/i)
    } finally {
      stopDelete()
    }
    expect(deletedParent).toBe(true)
    expect(store.graph.getNode(parentFrame.id)).toBeUndefined()
    expect(store.graph.getChildren(pageId)).toEqual([])

    // 2. Switch page mid-render: lands on target page, user stays on second page.
    const page2 = store.graph.addPage('Page 2')
    let switched = false
    let switchDone: Promise<void> | undefined
    const stopSwitch = onFirstRenderYield(store, () => {
      switched = true
      switchDone = store.switchPage(page2.id)
    })
    try {
      await runEditorTool({
        store,
        figma: makeFigmaFromStore(store, pageId),
        def: renderTool(),
        args: { jsx: fiveCardJsx('On Page 1') },
        source: 'MCP'
      })
      await switchDone
    } finally {
      stopSwitch()
    }
    expect(switched).toBe(true)
    expect(store.state.currentPageId).toBe(page2.id)
    expect(store.graph.getChildren(pageId).map((node) => node.name)).toEqual(['On Page 1'])
    expect(store.graph.getChildren(page2.id)).toEqual([])

    // 3. Close tab (dispose store) mid-render: completes without unhandled error.
    let disposed = false
    const stopClose = onFirstRenderYield(store, () => {
      disposed = true
      store.dispose()
    })
    try {
      await runEditorTool({
        store,
        figma: makeFigmaFromStore(store, pageId),
        def: renderTool(),
        args: { jsx: fiveCardJsx('Closing Tab') },
        source: 'MCP',
        isLive: () => !disposed
      })
    } finally {
      stopClose()
    }
    expect(disposed).toBe(true)
  })
})

test('Cmd+Z and Cmd+Shift+Z pressed mid-render stay isolated from the agent step', async () => {
  await withYieldingClock(async () => {
    const pageId = store.state.currentPageId
    const box = store.graph.createNode('RECTANGLE', pageId, {
      name: 'Box',
      x: 10,
      width: 40,
      height: 40
    })
    store.updateNodeWithUndo(box.id, { x: 90 }, 'Move box')
    expect(store.graph.getNode(box.id)?.x).toBe(90)

    let undid = false
    const stopUndo = onFirstRenderYield(store, () => {
      undid = true
      store.undoAction()
    })
    try {
      await runEditorTool({
        store,
        figma: makeFigmaFromStore(store, pageId),
        def: renderTool(),
        args: { jsx: fiveCardJsx('With Undo') },
        source: 'MCP'
      })
    } finally {
      stopUndo()
    }

    expect(undid).toBe(true)
    expect(store.graph.getNode(box.id)?.x).toBe(10)
    // Undoing the agent render must NOT jump box back to 90.
    expect(store.undo.undoLabel).toBe('MCP: render')
    store.undoAction()
    expect(store.graph.getNode(box.id)?.x).toBe(10)

    // Redo mid-render: redo Move box while a second render yields.
    store.updateNodeWithUndo(box.id, { x: 75 }, 'Move box 2')
    store.undoAction()
    expect(store.graph.getNode(box.id)?.x).toBe(10)
    let redid = false
    const stopRedo = onFirstRenderYield(store, () => {
      redid = true
      store.redoAction()
    })
    try {
      await runEditorTool({
        store,
        figma: makeFigmaFromStore(store, pageId),
        def: renderTool(),
        args: { jsx: fiveCardJsx('With Redo') },
        source: 'MCP'
      })
    } finally {
      stopRedo()
    }

    expect(redid).toBe(true)
    expect(store.graph.getNode(box.id)?.x).toBe(75)
    store.undoAction()
    expect(store.graph.getNode(box.id)?.x).toBe(75)
  })
})

test('a second agent render arriving mid-render waits for the first via the document lock', async () => {
  await withYieldingClock(async () => {
    const pageId = store.state.currentPageId
    const figma = makeFigmaFromStore(store, pageId)
    const createdOrder: string[] = []
    const stop = store.onEditorEvent('node:created', (node) => {
      if (node.name === 'First Grid' || node.name === 'Second Grid') {
        createdOrder.push(node.name)
      }
    })

    const first = runEditorTool({
      store,
      figma,
      def: renderTool(),
      args: { jsx: fiveCardJsx('First Grid') },
      source: 'MCP'
    })
    const second = runEditorTool({
      store,
      figma,
      def: renderTool(),
      args: { jsx: fiveCardJsx('Second Grid') },
      source: 'MCP'
    })

    try {
      await Promise.all([first, second])
    } finally {
      stop()
    }

    expect(createdOrder).toEqual(['First Grid', 'Second Grid'])
    expect(store.graph.getChildren(pageId).map((node) => node.name)).toEqual([
      'First Grid',
      'Second Grid'
    ])
    store.undoAction()
    expect(store.graph.getChildren(pageId).map((node) => node.name)).toEqual(['First Grid'])
    store.undoAction()
    expect(store.graph.getChildren(pageId)).toEqual([])
  })
})

test('subtree-scoped layout handles auto-layout siblings, hug ancestors, constraints, instances, and undo/redo', async () => {
  const pageId = store.state.currentPageId
  const figma = makeFigmaFromStore(store, pageId)

  // 1 & 3 & 5: Render into nested HUG auto-layout ancestors with an existing sibling, then undo/redo.
  const outer = store.graph.createNode('FRAME', pageId, {
    name: 'Outer',
    layoutMode: 'VERTICAL',
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG',
    paddingTop: 10,
    paddingBottom: 10,
    paddingLeft: 10,
    paddingRight: 10
  })
  const row = store.graph.createNode('FRAME', outer.id, {
    name: 'Row',
    layoutMode: 'HORIZONTAL',
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG',
    itemSpacing: 12
  })
  const sibling = store.graph.createNode('RECTANGLE', row.id, {
    name: 'Sibling',
    width: 40,
    height: 30
  })
  store.runLayoutForNode(outer.id)
  expect(store.graph.getNode(sibling.id)?.x).toBe(0)
  expect(store.graph.getNode(outer.id)).toMatchObject({ width: 60, height: 50 })

  await runEditorTool({
    store,
    figma,
    def: renderTool(),
    args: {
      parent_id: row.id,
      insert_index: 0,
      jsx: '<Frame name="Inserted" style={{width: 80, height: 70}} />'
    },
    source: 'MCP'
  })

  // Sibling reflowed right by 80 + 12 = 92; both HUG ancestors grew.
  expect(store.graph.getNode(sibling.id)?.x).toBe(92)
  expect(store.graph.getNode(row.id)).toMatchObject({ width: 132, height: 70 })
  expect(store.graph.getNode(outer.id)).toMatchObject({ width: 152, height: 90 })

  // Undo restores original sibling position and HUG ancestor dimensions.
  store.undoAction()
  expect(store.graph.getNode(sibling.id)?.x).toBe(0)
  expect(store.graph.getNode(row.id)).toMatchObject({ width: 40, height: 30 })
  expect(store.graph.getNode(outer.id)).toMatchObject({ width: 60, height: 50 })

  // Redo restores the inserted child, sibling reflow, and HUG growth.
  store.redoAction()
  expect(store.graph.getNode(sibling.id)?.x).toBe(92)
  expect(store.graph.getNode(outer.id)).toMatchObject({ width: 152, height: 90 })

  // 2: Non-auto-layout frame resized by an edit updates a right/bottom-constrained child.
  const resizeTool = expectDefined(
    ALL_TOOLS.find((tool) => tool.name === 'node_resize'),
    'node_resize'
  )
  const box = store.graph.createNode('FRAME', pageId, {
    name: 'ConstrainedBox',
    layoutMode: 'NONE',
    width: 200,
    height: 100
  })
  const pinned = store.graph.createNode('RECTANGLE', box.id, {
    name: 'Pinned',
    x: 160,
    y: 70,
    width: 30,
    height: 20,
    horizontalConstraint: 'MAX',
    verticalConstraint: 'MAX'
  })
  await runEditorTool({
    store,
    figma,
    def: resizeTool,
    args: { id: box.id, width: 300, height: 150 },
    source: 'MCP'
  })
  expect(store.graph.getNode(pinned.id)).toMatchObject({ x: 260, y: 120 })

  // 4: Component edit via render propagates to its instance on the page.
  const comp = store.graph.createNode('COMPONENT', pageId, {
    name: 'CardComp',
    layoutMode: 'VERTICAL',
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG',
    width: 100,
    height: 40
  })
  store.graph.createNode('RECTANGLE', comp.id, { name: 'Base', width: 100, height: 40 })
  const inst = expectDefined(store.graph.createInstance(comp.id, pageId), 'instance')
  store.runLayoutForNode(comp.id)
  store.runLayoutForNode(inst.id)
  expect(store.graph.getNode(inst.id)?.childIds).toHaveLength(1)

  await runEditorTool({
    store,
    figma,
    def: renderTool(),
    args: {
      parent_id: comp.id,
      jsx: '<Frame name="Badge" style={{width: 100, height: 30}} />'
    },
    source: 'MCP'
  })
  // Component sync runs on a microtask/flush.
  await new Promise((resolve) => setTimeout(resolve, 20))
  expect(store.graph.getNode(inst.id)?.childIds).toHaveLength(2)
  expect(store.graph.getNode(inst.id)?.height).toBe(70)
})
