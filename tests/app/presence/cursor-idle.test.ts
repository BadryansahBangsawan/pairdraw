import { afterEach, beforeEach, describe, expect, jest, spyOn, test } from 'bun:test'

import { createEditorStore } from '@/app/editor/session/create'
import { showCursors } from '@/app/presence/cursor-motion'
import { CURSOR_IDLE_MS } from '@/app/presence/idle'
import { updateAnimationPreference } from '@/app/settings/preferences/store'

const AGENT = {
  id: 'agent-1',
  kind: 'agent' as const,
  name: 'Fern',
  color: { r: 0.5, g: 0.3, b: 1, a: 1 },
  activity: 'writing' as const,
  x: 40,
  y: 60
}

let store: ReturnType<typeof createEditorStore>
let restoreRaf: (() => void) | null = null

beforeEach(() => {
  jest.useFakeTimers()
  // A display frame becomes a timer too, so advancing time drives glides and floats alike.
  const real = {
    request: globalThis.requestAnimationFrame,
    cancel: globalThis.cancelAnimationFrame
  }
  globalThis.requestAnimationFrame = (callback: FrameRequestCallback) =>
    Number(setTimeout(() => callback(performance.now()), 16))
  globalThis.cancelAnimationFrame = (handle: number) => clearTimeout(handle)
  restoreRaf = () => {
    globalThis.requestAnimationFrame = real.request
    globalThis.cancelAnimationFrame = real.cancel
  }
  store = createEditorStore()
})

afterEach(() => {
  store.dispose()
  restoreRaf?.()
  restoreRaf = null
  updateAnimationPreference('system')
  jest.useRealTimers()
})

function cursor() {
  return store.state.presenceCursors[0]
}

describe('an agent cursor at rest', () => {
  test('stays still and unlabelled until the idle wait passes', () => {
    showCursors(store, [AGENT])
    expect(cursor()).toMatchObject({ x: 40, y: 60 })
    expect(cursor()?.status).toBeUndefined()

    jest.advanceTimersByTime(CURSOR_IDLE_MS - 1)
    expect(cursor()?.status).toBeUndefined()
  })

  test('floats and steps its label dots once it has rested', () => {
    showCursors(store, [AGENT])
    jest.advanceTimersByTime(CURSOR_IDLE_MS)

    expect(cursor()?.status).toBe('Writing.')
    expect(cursor()?.x).toBeCloseTo(40)
    expect(cursor()?.y).toBeCloseTo(60)

    jest.advanceTimersByTime(450)
    expect(cursor()?.status).toBe('Writing..')
    expect(cursor()?.x).not.toBeCloseTo(40)
    expect(cursor()?.y).not.toBeCloseTo(60)
  })

  test('stops floating and clears its status the moment a new position arrives', () => {
    showCursors(store, [AGENT])
    jest.advanceTimersByTime(CURSOR_IDLE_MS + 500)
    expect(cursor()?.status).toBe('Writing..')
    showCursors(store, [{ ...AGENT, x: 80 }])
    expect(cursor()?.status).toBeUndefined()

    // The float eases out while the glide runs, and both settle.
    jest.advanceTimersByTime(400)
    expect(cursor()?.x).toBeCloseTo(80)
    expect(cursor()?.y).toBeCloseTo(60)
  })

  test('leaves no cursor or status once the agent rests', () => {
    showCursors(store, [AGENT])
    jest.advanceTimersByTime(CURSOR_IDLE_MS + 500)
    showCursors(store, [])
    expect(store.state.presenceCursors).toEqual([])
  })

  test('holds a static label with no float under reduced motion', () => {
    updateAnimationPreference('off')
    showCursors(store, [AGENT])
    jest.advanceTimersByTime(CURSOR_IDLE_MS)

    expect(cursor()?.status).toBe('Writing…')
    expect(cursor()?.x).toBeCloseTo(40)
    expect(cursor()?.y).toBeCloseTo(60)

    jest.advanceTimersByTime(3000)
    expect(cursor()?.x).toBeCloseTo(40)
    expect(cursor()?.y).toBeCloseTo(60)
  })

  test('stops asking for frames once no idle agent cursor is visible', () => {
    const repaint = spyOn(store, 'requestRepaint')
    showCursors(store, [AGENT])
    jest.advanceTimersByTime(CURSOR_IDLE_MS + 500)
    expect(repaint).toHaveBeenCalled()

    // Drop the agent, then let the one waiting frame land.
    showCursors(store, [])
    jest.advanceTimersByTime(100)
    repaint.mockClear()
    jest.advanceTimersByTime(5000)
    expect(repaint).not.toHaveBeenCalled()
  })
})
