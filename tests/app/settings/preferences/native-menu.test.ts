import { afterEach, expect, test } from 'bun:test'

import { nextTick, shallowReactive, shallowRef } from 'vue'

import {
  followNativeAutosaveMenu,
  followNativeCanvasViewMenu
} from '@/app/settings/preferences/native-menu'

import { clearTauriMocks, mockTauriIPC } from '#tests/helpers/tauri/mocks'

afterEach(clearTauriMocks)

/** Lets a change reach the watcher and its chained native calls finish. */
async function settle() {
  await nextTick()
  // The Tauri API is imported on first use, so the calls answer a moment after the change.
  await new Promise((resolve) => {
    setTimeout(resolve, 20)
  })
}

function documentShowing(showRulers: boolean, showPixelGrid?: boolean, showLayoutGrids?: boolean) {
  return { state: shallowReactive({ showRulers, showPixelGrid, showLayoutGrids }) }
}

test('the native Rulers, Pixel Grid, and Layout Grids items follow the active document', async () => {
  const checked = new Map<string, boolean>()
  await mockTauriIPC((command, args) => {
    expect(command).toBe('set_native_menu_checked')
    const { id, checked: value } = args as { id: string; checked: boolean }
    checked.set(id, value)
  })
  const first = documentShowing(true)
  const active = shallowRef<ReturnType<typeof documentShowing> | undefined>(first)
  const stop = followNativeCanvasViewMenu(active)
  await settle()
  expect(Object.fromEntries(checked)).toEqual({
    'view-rulers': true,
    'view-pixel-grid': true,
    'view-layout-grids': true
  })

  // A key or the zoom menu toggles the document's state, not the native item.
  first.state.showRulers = false
  first.state.showPixelGrid = false
  first.state.showLayoutGrids = false
  await settle()
  expect(Object.fromEntries(checked)).toEqual({
    'view-rulers': false,
    'view-pixel-grid': false,
    'view-layout-grids': false
  })

  active.value = documentShowing(true, true, true)
  await settle()
  expect(Object.fromEntries(checked)).toEqual({
    'view-rulers': true,
    'view-pixel-grid': true,
    'view-layout-grids': true
  })
  stop()
})

test('the native items end on the latest state however their calls are answered', async () => {
  const checked = new Map<string, boolean>()
  const answers: (() => void)[] = []
  await mockTauriIPC((_command, args) => {
    const { id, checked: value } = args as { id: string; checked: boolean }
    // Every call waits until the test answers it, so the first sync is still running below.
    return new Promise<void>((resolve) => {
      answers.push(() => {
        checked.set(id, value)
        resolve()
      })
    })
  })
  const shown = documentShowing(true, true, true)
  const stop = followNativeCanvasViewMenu(shallowRef(shown))
  // The Tauri API is imported on first use; wait for the first pair of calls to go out.
  while (answers.length < 3) await settle()
  shown.state.showRulers = false
  await nextTick()
  // The second sync waits for the first, so only the first pair has been sent.
  expect(answers).toHaveLength(3)

  // Answering the calls in reverse order still cannot leave the earlier value behind.
  while (answers.length > 0) {
    answers.pop()?.()
    await settle()
  }
  expect(Object.fromEntries(checked)).toEqual({
    'view-rulers': false,
    'view-pixel-grid': true,
    'view-layout-grids': true
  })
  stop()
})

test('the native File > Autosave item follows the active document autosave state', async () => {
  const checked = new Map<string, boolean>()
  await mockTauriIPC((command, args) => {
    expect(command).toBe('set_native_menu_checked')
    const { id, checked: value } = args as { id: string; checked: boolean }
    checked.set(id, value)
  })
  const first = { state: shallowReactive({ autosaveEnabled: false }) }
  const active = shallowRef<{ state: { autosaveEnabled: boolean } } | undefined>(first)
  const stop = followNativeAutosaveMenu(active)
  await settle()
  expect(checked.get('autosave')).toBe(false)

  first.state.autosaveEnabled = true
  await settle()
  expect(checked.get('autosave')).toBe(true)

  active.value = { state: shallowReactive({ autosaveEnabled: false }) }
  await settle()
  expect(checked.get('autosave')).toBe(false)
  stop()
})
