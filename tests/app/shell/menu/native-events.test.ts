import { afterEach, describe, expect, test } from 'bun:test'

import { effectScope } from 'vue'

import { useNativeMenuEvents } from '@/app/shell/menu/native-events'

import { clearTauriMocks, installTauriMockWindow } from '#tests/helpers/tauri/mocks'

type ListenerTarget = { kind: string; label?: string }
type Listener = { event: string; target: ListenerTarget; handler: number }

function isListener(value: unknown): value is Listener {
  if (typeof value !== 'object' || value === null) return false
  const target: unknown = Reflect.get(value, 'target')
  return (
    typeof Reflect.get(value, 'event') === 'string' &&
    typeof Reflect.get(value, 'handler') === 'number' &&
    typeof target === 'object' &&
    target !== null &&
    typeof Reflect.get(target, 'kind') === 'string'
  )
}

// Runs this webview as the window `label` and returns how the shell sends a menu command to one
// window: `app.emit_to(label, "menu-event", id)`. Tauri delivers such an event to listeners
// registered for that window and to every listener registered for any target (tauri 2.12,
// `event/listener.rs` `match_any_or_filter`).
async function runAsWindow(label: string) {
  installTauriMockWindow()
  const { mockIPC, mockWindows } = await import('@tauri-apps/api/mocks')
  const listeners: Listener[] = []
  const { promise: listening, resolve } = Promise.withResolvers<Listener>()
  mockIPC((cmd, args) => {
    if (cmd === 'plugin:event|listen' && isListener(args)) {
      listeners.push(args)
      resolve(args)
      return args.handler
    }
    return null
  })
  mockWindows(label)

  function emitTo(windowLabel: string, id: string) {
    const runCallback: unknown = Reflect.get(
      Reflect.get(window, '__TAURI_INTERNALS__'),
      'runCallback'
    )
    if (typeof runCallback !== 'function') throw new Error('Tauri mock has no runCallback')
    for (const listener of listeners) {
      if (listener.event !== 'menu-event') continue
      const { kind, label: target } = listener.target
      if (kind !== 'Any' && target !== windowLabel) continue
      runCallback(listener.handler, { event: 'menu-event', id: listener.handler, payload: id })
    }
  }
  return { listening, emitTo }
}

afterEach(async () => {
  await clearTauriMocks()
})

describe('useNativeMenuEvents', () => {
  test('runs only the menu commands sent to its own window', async () => {
    const { listening, emitTo } = await runAsWindow('main')
    const received: string[] = []
    const scope = effectScope()
    scope.run(() => {
      useNativeMenuEvents((id) => received.push(id))
    })
    await listening

    emitTo('editor-2', 'close')
    emitTo('main', 'save')
    scope.stop()

    expect(received).toEqual(['save'])
  })
})
