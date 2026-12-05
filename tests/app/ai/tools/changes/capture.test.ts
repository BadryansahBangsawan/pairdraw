import 'fake-indexeddb/auto'
import { afterEach, beforeEach, expect, spyOn, test } from 'bun:test'

import type { ToolExecutionOptions } from 'ai'
import { toRaw } from 'vue'

import { FigmaAPI } from '@pairdraw/core/figma-api'

import { snapshotMessages, restoreMessages } from '@/app/ai/chat/history/messages'
import { changePreviewSize } from '@/app/ai/chat/preferences'
import { createAITools, startRun } from '@/app/ai/tools'
import { clipChangedJSX } from '@/app/ai/tools/changes/capture'
import * as images from '@/app/ai/tools/changes/images'
import { changePreviewsDrained } from '@/app/ai/tools/changes/previews'
import { clearToolChanges, readToolChange } from '@/app/ai/tools/changes/store'
import * as figmaFactory from '@/app/automation/bridge/figma-factory'
import { createEditorStore } from '@/app/editor/session/create'
import { appPreferences } from '@/app/settings/preferences/store'

type EditorStore = ReturnType<typeof createEditorStore>

let store: EditorStore
let previousPreferences: typeof appPreferences.value
let factory: ReturnType<typeof spyOn>

beforeEach(() => {
  previousPreferences = structuredClone(toRaw(appPreferences.value))
  // No canvas renders here; the structural record is the contract under test.
  changePreviewSize.value = 'off'
  store = createEditorStore()
  factory = spyOn(figmaFactory, 'makeFigmaFromStore').mockImplementation((editor, pageId) => {
    const api = new FigmaAPI(editor.graph)
    api.currentPage = api.wrapNode(pageId ?? editor.state.currentPageId)
    return api
  })
})

afterEach(() => {
  appPreferences.value = previousPreferences
  factory.mockRestore()
  clearToolChanges()
  store.dispose()
})

function call(toolCallId: string): ToolExecutionOptions<unknown> {
  return { toolCallId, messages: [], context: undefined }
}

async function execute(name: string, input: Record<string, unknown>, toolCallId: string) {
  const tool = createAITools(store)[name]
  if (!tool?.execute) throw new Error(`Missing ${name}`)
  return tool.execute(input, call(toolCallId))
}

test('records the layers a call changed with their JSX before and after', async () => {
  const pageId = store.state.currentPageId
  const card = store.graph.createNode('FRAME', pageId, { name: 'Card', width: 100, height: 60 })
  store.graph.createNode('RECTANGLE', pageId, { name: 'Untouched', x: 300 })

  await execute('set_fill', { id: card.id, color: '#ff0000' }, 'fill-call')

  const change = readToolChange('fill-call')
  expect(change?.nodeIds).toEqual([card.id])
  expect(change?.jsx.before).toContain('name="Card"')
  expect(change?.jsx.after).toContain('#FF0000')
  expect(change?.jsx.before).not.toContain('#FF0000')
  expect(change?.images).toBeUndefined()
})

test('records a call that changed only another page on that page', async () => {
  const second = store.graph.addPage('Settings')
  const card = store.graph.createNode('FRAME', second.id, { name: 'Profile', width: 100 })

  await execute('set_fill', { id: card.id, color: '#ff0000' }, 'other-page-call')

  const change = readToolChange('other-page-call')
  expect(change?.pageId).toBe(second.id)
  expect(change?.nodeIds).toEqual([card.id])
  expect(change?.jsx.after).toContain('#FF0000')
})

test('records nothing for calls that leave the page as it was', async () => {
  const card = store.graph.createNode('FRAME', store.state.currentPageId, { name: 'Card' })
  await execute('get_node', { id: card.id }, 'read-call')
  await execute('set_fill', { id: card.id, color: '#123456' }, 'first-fill')
  await execute('set_fill', { id: card.id, color: '#123456' }, 'same-fill')

  expect(readToolChange('read-call')).toBeNull()
  expect(readToolChange('first-fill')).not.toBeNull()
  expect(readToolChange('same-fill')).toBeNull()
})

test('keeps an undo step per structural call and records removed layers', async () => {
  const card = store.graph.createNode('FRAME', store.state.currentPageId, { name: 'Card' })

  await execute('delete_node', { id: card.id }, 'delete-call')

  const change = readToolChange('delete-call')
  expect(change?.nodeIds).toEqual([card.id])
  expect(change?.jsx.after).toBe('')
  store.undo.undo()
  expect(store.graph.getNode(card.id)?.name).toBe('Card')
})

test('a preview copies the changed layer and the layers drawn over or under it', async () => {
  changePreviewSize.value = 'small'
  const pageId = store.state.currentPageId
  const backdrop = store.graph.createNode('RECTANGLE', pageId, { name: 'Backdrop', width: 400 })
  const card = store.graph.createNode('FRAME', pageId, { name: 'Card', x: 20, y: 20, width: 100 })
  const far = store.graph.createNode('FRAME', pageId, { name: 'Far', x: 2000, width: 100 })
  const regions: images.ChangeRegion[] = []
  const render = spyOn(images, 'renderToolChangeImages').mockImplementation(async (_, region) => {
    regions.push(region)
    return null
  })
  try {
    await execute('set_fill', { id: card.id, color: '#ff0000' }, 'preview-call')
    await changePreviewsDrained(store)
  } finally {
    render.mockRestore()
  }

  const [region] = regions
  expect(regions).toHaveLength(1)
  expect(region?.beforeGraph.getNode(card.id)?.fills).toEqual([])
  expect(region?.afterGraph.getNode(card.id)?.fills).toHaveLength(1)
  expect(region?.beforeGraph.getNode(backdrop.id)?.name).toBe('Backdrop')
  expect(region?.afterGraph.getNode(backdrop.id)?.name).toBe('Backdrop')
  expect(region?.afterGraph.getNode(far.id)).toBeUndefined()
})

test('diff_changes compares the run page with its state before the run first edited it', async () => {
  const pageId = store.state.currentPageId
  const card = store.graph.createNode('FRAME', pageId, { name: 'Card', width: 100, height: 60 })
  startRun(store, 10)

  await execute('set_fill', { id: card.id, color: '#ff0000' }, 'first')
  await execute('node_resize', { id: card.id, width: 240, height: 60 }, 'second')
  const result = (await execute('diff_changes', {}, 'check')) as { diff: string | null }

  // Both calls show up against the state before the first one.
  expect(result.diff).toBe(`@@ /Page 1/Card #${card.id}\n-w={100}\n+w={240}\n+bg="#FF0000"`)
})

test('saves recorded changes with the conversation and restores them', async () => {
  const card = store.graph.createNode('FRAME', store.state.currentPageId, { name: 'Card' })
  await execute('set_fill', { id: card.id, color: '#00ff00' }, 'saved-call')
  const recorded = readToolChange('saved-call')

  const rows = snapshotMessages([
    {
      id: 'assistant',
      role: 'assistant',
      parts: [
        {
          type: 'tool-set_fill',
          toolCallId: 'saved-call',
          state: 'output-available',
          input: { id: card.id, color: '#00ff00' },
          output: { id: card.id }
        }
      ]
    }
  ])
  clearToolChanges()
  expect(readToolChange('saved-call')).toBeNull()

  restoreMessages(rows)
  expect(readToolChange('saved-call')).toEqual(recorded)
})

test('concurrent calls in one step each undo only their own edit', async () => {
  const pageId = store.state.currentPageId
  const left = store.graph.createNode('FRAME', pageId, { name: 'Left', width: 100, height: 60 })
  const right = store.graph.createNode('FRAME', pageId, { name: 'Right', width: 100, height: 60 })
  const tools = createAITools(store)
  const resize = (id: string, width: number, toolCallId: string) =>
    tools.node_resize?.execute?.({ id, width, height: 60 }, call(toolCallId))

  await Promise.all([resize(left.id, 200, 'left'), resize(right.id, 300, 'right')])
  expect(store.graph.getNode(left.id)?.width).toBe(200)
  expect(store.graph.getNode(right.id)?.width).toBe(300)

  store.undo.undo()
  expect(store.graph.getNode(right.id)?.width).toBe(100)
  expect(store.graph.getNode(left.id)?.width).toBe(200)
  store.undo.undo()
  expect(store.graph.getNode(left.id)?.width).toBe(100)

  // Overlapping page snapshots would make redoing the first call bring back the second too.
  store.undo.redo()
  expect(store.graph.getNode(left.id)?.width).toBe(200)
  expect(store.graph.getNode(right.id)?.width).toBe(100)
})

test('long sources keep the changed region instead of their beginning', () => {
  const head = Array.from({ length: 3000 }, (_, index) => `<Rectangle name="R${index}" />`).join(
    '\n'
  )
  const [before, after] = clipChangedJSX(`${head}\n<Text>Old</Text>`, `${head}\n<Text>New</Text>`)
  expect(before).toContain('<Text>Old</Text>')
  expect(after).toContain('<Text>New</Text>')
  expect(before.startsWith('…\n')).toBe(true)
  expect(before.length).toBeLessThan(head.length)
  expect(clipChangedJSX('<A />', '<B />')).toEqual(['<A />', '<B />'])
})

test('changeBounds covers a nested child inside a 90° rotated frame', () => {
  const pageId = store.state.currentPageId
  const frame = store.graph.createNode('FRAME', pageId, {
    x: 100,
    y: 100,
    width: 200,
    height: 100,
    rotation: 90
  })
  const child = store.graph.createNode('RECTANGLE', frame.id, {
    x: 10,
    y: 20,
    width: 60,
    height: 30
  })

  const bounds = images.changeBounds(store.graph, store.graph, [child.id])
  expect(bounds?.minX).toBeCloseTo(200 - 16, 6)
  expect(bounds?.minY).toBeCloseTo(60 - 16, 6)
  expect(bounds?.maxX).toBeCloseTo(230 + 16, 6)
  expect(bounds?.maxY).toBeCloseTo(120 + 16, 6)
})
