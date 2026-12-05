import 'fake-indexeddb/auto'
import { afterEach, beforeEach, describe, expect, spyOn, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'

import * as figmaFactory from '@/app/automation/bridge/figma-factory'
import { createEditorStore } from '@/app/editor/session/create'
import { installPlugin, removePlugin, setPluginEnabled } from '@/app/plugins/catalog'
import { grantPlugin } from '@/app/plugins/grants'
import { createPluginHost } from '@/app/plugins/sandbox/host'
import type { InstalledPlugin } from '@/app/plugins/schema'

const stores: ReturnType<typeof createEditorStore>[] = []
let factory: ReturnType<typeof spyOn>

beforeEach(() => {
  factory = spyOn(figmaFactory, 'makeFigmaFromStore').mockImplementation((editor, pageId) => {
    const api = new FigmaAPI(editor.graph)
    api.currentPage = api.wrapNode(pageId ?? editor.state.currentPageId)
    return api
  })
})

afterEach(() => {
  factory.mockRestore()
  for (const store of stores.splice(0)) store.dispose()
})

function openDocument() {
  const store = createEditorStore()
  stores.push(store)
  return store
}

function grantedWritePlugin(): InstalledPlugin[] {
  const installed = installPlugin(
    [],
    JSON.stringify({
      id: 'marks',
      name: 'Marks',
      version: '1.0.0',
      source: 'return 1',
      command: 'Mark',
      capabilities: ['document:write']
    })
  )
  if (!installed.ok) throw new Error(installed.message)
  const granted = grantPlugin(installed.plugins, 'marks', ['document:write'])
  if (!granted.ok) throw new Error(granted.message)
  return granted.plugins
}

const shape = { type: 'RECTANGLE', x: 0, y: 0, width: 40, height: 20 }

describe('in-flight plugin write revocation', () => {
  test('disabling or revoking a plugin while a write call awaits font loading prevents the mutation', async () => {
    const store = openDocument()
    const live: { plugins: readonly InstalledPlugin[] } = { plugins: grantedWritePlugin() }
    const host = createPluginHost(store, live.plugins, 'marks', () => live.plugins)

    // `perform` awaits `def.loadFonts` before mutating; revoking while in flight must block the edit.
    const pendingDisabled = host.call('create_shape', shape)
    live.plugins = [...setPluginEnabled(live.plugins, 'marks', false)]
    await expect(pendingDisabled).rejects.toThrow('was not granted')
    expect(store.graph.getChildren(store.state.currentPageId)).toHaveLength(0)

    live.plugins = grantedWritePlugin()
    const pendingRemoved = host.call('create_shape', shape)
    live.plugins = removePlugin(live.plugins, 'marks')
    await expect(pendingRemoved).rejects.toThrow('was not granted')
    expect(store.graph.getChildren(store.state.currentPageId)).toHaveLength(0)

    host.finish(false)
  })
})
