import 'fake-indexeddb/auto'
import { afterEach, beforeEach, describe, expect, spyOn, test } from 'bun:test'

import { shallowRef } from 'vue'

import { FigmaAPI } from '@pairdraw/core/figma-api'

import * as figmaFactory from '@/app/automation/bridge/figma-factory'
import { createEditorStore } from '@/app/editor/session/create'
import { installPlugin, removePlugin, setPluginEnabled } from '@/app/plugins/catalog'
import { PLUGIN_RUN_ENDED_MESSAGE } from '@/app/plugins/messages'
import {
  addPluginPointerPoint,
  beginPluginPointer,
  cancelPluginPointer,
  endPluginPointer,
  pluginPointerHolder
} from '@/app/plugins/pointer'
import { createPluginHost } from '@/app/plugins/sandbox/host'
import { PLUGIN_POINTER_CALL } from '@/app/plugins/sandbox/schema'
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
  cancelPluginPointer()
  factory.mockRestore()
  for (const store of stores.splice(0)) store.dispose()
})

function openDocument() {
  const store = createEditorStore()
  stores.push(store)
  return store
}

function installedPlugin(): InstalledPlugin[] {
  const installed = installPlugin(
    [],
    JSON.stringify({
      id: 'marks',
      name: 'Marks',
      version: '1.0.0',
      source: 'return 1',
      command: 'Mark',
      capabilities: ['document:read']
    })
  )
  if (!installed.ok) throw new Error(installed.message)
  return installed.plugins
}

function settleOutcome(promise: Promise<unknown>): Promise<unknown> {
  return Promise.race([
    promise.then(
      () => 'resolved',
      (error: unknown) => error
    ),
    new Promise((resolve) => {
      setTimeout(() => resolve('pending'), 100)
    })
  ])
}

describe('plugin pointer host boundaries', () => {
  test('a finished host refuses pointer requests and never leaks the canvas pointer', async () => {
    const host = createPluginHost(openDocument(), installedPlugin(), 'marks')
    host.finish(false)

    const outcome = await settleOutcome(host.call(PLUGIN_POINTER_CALL, {}))
    expect(outcome).toBeInstanceOf(Error)
    expect(outcome instanceof Error ? outcome.message : '').toBe(PLUGIN_RUN_ENDED_MESSAGE)
    expect(pluginPointerHolder.value).toBeNull()
  })

  test('disabling or removing a plugin mid-run revokes its access to the canvas pointer', async () => {
    const live: { plugins: readonly InstalledPlugin[] } = { plugins: installedPlugin() }
    const host = createPluginHost(openDocument(), live.plugins, 'marks', () => live.plugins)

    live.plugins = [...setPluginEnabled(live.plugins, 'marks', false)]
    const afterDisable = await settleOutcome(host.call(PLUGIN_POINTER_CALL, {}))
    expect(afterDisable).toBeInstanceOf(Error)
    expect(pluginPointerHolder.value).toBeNull()

    live.plugins = removePlugin(installedPlugin(), 'marks')
    const afterRemove = await settleOutcome(host.call(PLUGIN_POINTER_CALL, {}))
    expect(afterRemove).toBeInstanceOf(Error)
    expect(pluginPointerHolder.value).toBeNull()

    host.finish(true)
  })

  for (const [change, revoke] of [
    [
      'disabled',
      (plugins: readonly InstalledPlugin[]) => setPluginEnabled(plugins, 'marks', false)
    ],
    ['removed', (plugins: readonly InstalledPlugin[]) => removePlugin(plugins, 'marks')]
  ] as const) {
    test(`a pointer request pending when the plugin is ${change} is cancelled and frees the canvas`, async () => {
      const live = shallowRef<readonly InstalledPlugin[]>(installedPlugin())
      const host = createPluginHost(openDocument(), live.value, 'marks', () => live.value)
      try {
        const pending = host.call(PLUGIN_POINTER_CALL, {})
        expect(pluginPointerHolder.value).toBe('marks')

        live.value = [...revoke(live.value)]

        expect(await settleOutcome(pending)).toBe('resolved')
        expect(await pending).toBeNull()
        expect(pluginPointerHolder.value).toBeNull()

        // The next drag belongs to whoever asks next, not to the revoked plugin.
        const next = beginPluginPointer('other')
        const drag = next.request()
        addPluginPointerPoint({ x: 1, y: 2 })
        endPluginPointer()
        expect(await drag).toEqual([{ x: 1, y: 2 }])
        next.release()
      } finally {
        host.finish(true)
      }
    })
  }
})
