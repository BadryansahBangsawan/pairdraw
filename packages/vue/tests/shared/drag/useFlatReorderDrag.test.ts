import { afterAll, beforeAll, describe, expect, test } from 'bun:test'

import { Window } from 'happy-dom'
import { effectScope } from 'vue'

import { useFlatReorderDrag } from '#vue/shared/drag'

const DOM_GLOBALS = [
  'window',
  'document',
  'HTMLElement',
  'HTMLIFrameElement',
  'Element',
  'Node',
  'Event',
  'MouseEvent',
  'DragEvent',
  'DOMRect',
  'requestAnimationFrame',
  'cancelAnimationFrame'
] as const

let savedGlobals = new Map<(typeof DOM_GLOBALS)[number], PropertyDescriptor | undefined>()
let browser: Window
let pendingFrames: FrameRequestCallback[] = []

function flushFrames() {
  const callbacks = pendingFrames
  pendingFrames = []
  for (const callback of callbacks) callback(0)
}

beforeAll(() => {
  savedGlobals = new Map(
    DOM_GLOBALS.map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)])
  )

  browser = new Window()
  Object.assign(globalThis, {
    window: browser,
    document: browser.document,
    HTMLElement: browser.HTMLElement,
    HTMLIFrameElement: browser.HTMLIFrameElement,
    Element: browser.Element,
    Node: browser.Node,
    Event: browser.Event,
    MouseEvent: browser.MouseEvent,
    DragEvent: browser.MouseEvent,
    DOMRect: browser.DOMRect,
    requestAnimationFrame: (callback: FrameRequestCallback) => {
      pendingFrames.push(callback)
      return pendingFrames.length
    },
    cancelAnimationFrame: () => undefined
  })
})

afterAll(() => {
  for (const [key, descriptor] of savedGlobals) {
    if (descriptor) Object.defineProperty(globalThis, key, descriptor)
    else Reflect.deleteProperty(globalThis, key)
  }
  browser.close()
})

function createConnectedDiv(): HTMLElement {
  const el = document.createElement('div')
  document.body.appendChild(el)
  return el
}

function createDragEvent(type: string, coords?: { clientX: number; clientY: number }): Event {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    clientX: coords?.clientX ?? 0,
    clientY: coords?.clientY ?? 0
  })
  const store = new Map<string, string>()
  Object.defineProperty(event, 'dataTransfer', {
    value: {
      dropEffect: 'none',
      effectAllowed: 'all',
      types: [],
      items: [],
      files: [],
      setData: (format: string, data: string) => {
        store.set(format, data)
      },
      getData: (format: string) => store.get(format) ?? '',
      clearData: () => {
        store.clear()
      },
      setDragImage: () => undefined
    }
  })
  return event
}

describe('useFlatReorderDrag', () => {
  test('keeps drag handlers attached when Vue unmounts the old row node after mounting its replacement', () => {
    const scope = effectScope()
    const drag = scope.run(() =>
      useFlatReorderDrag({
        items: () => [{ id: 'SELECT' }, { id: 'FRAME' }, { id: 'SECTION' }],
        onMove: () => undefined
      })
    )
    if (!drag) throw new Error('expected effectScope to return drag state')

    const oldEl = createConnectedDiv()
    const newEl = createConnectedDiv()
    try {
      drag.setupItem(oldEl, () => ({ id: 'SECTION' }))
      expect(oldEl.getAttribute('draggable')).toBe('true')
      expect(oldEl.getAttribute('data-drop-target-for-element')).toBe('true')

      // Vue mounts the moved row in an earlier box before running the old node's ref(null) cleanup.
      drag.setupItem(newEl, () => ({ id: 'SECTION' }))
      oldEl.remove()
      drag.setupItem(null, () => ({ id: 'SECTION' }))

      expect(oldEl.getAttribute('draggable')).toBeNull()
      expect(newEl.getAttribute('draggable')).toBe('true')
      expect(newEl.getAttribute('data-drop-target-for-element')).toBe('true')

      // A genuine unmount after the element leaves the document still cleans up its handlers.
      newEl.remove()
      drag.setupItem(null, () => ({ id: 'SECTION' }))
      expect(newEl.getAttribute('draggable')).toBeNull()
      expect(newEl.getAttribute('data-drop-target-for-element')).toBeNull()
    } finally {
      scope.stop()
      oldEl.remove()
      newEl.remove()
    }
  })

  test('turns drag off when the caller disables an item while its element stays mounted', () => {
    const scope = effectScope()
    const drag = scope.run(() =>
      useFlatReorderDrag({
        items: () => [{ id: 'SECTION' }],
        onMove: () => undefined
      })
    )
    if (!drag) throw new Error('expected effectScope to return drag state')

    const el = createConnectedDiv()
    try {
      drag.setupItem(el, () => ({ id: 'SECTION' }))
      expect(el.getAttribute('draggable')).toBe('true')
      expect(el.getAttribute('data-drop-target-for-element')).toBe('true')

      // A document becoming read-only disables the same, still mounted slide.
      drag.setupItem(el, () => ({ id: 'SECTION' }), false)
      expect(el.getAttribute('draggable')).toBeNull()
      expect(el.getAttribute('data-drop-target-for-element')).toBeNull()
    } finally {
      scope.stop()
      el.remove()
    }
  })

  test('calls onMove on same-index neighbor edge drops when allowSameIndexMove is enabled', () => {
    const moves: Array<{ sourceId: string; targetIndex: number }> = []
    const scope = effectScope()
    const drag = scope.run(() =>
      useFlatReorderDrag({
        items: () => [{ id: 'SCALE' }, { id: 'FRAME' }, { id: 'SECTION' }, { id: 'RECTANGLE' }],
        allowSameIndexMove: true,
        onMove: (sourceId, targetIndex) => {
          moves.push({ sourceId, targetIndex })
        }
      })
    )
    if (!drag) throw new Error('expected effectScope to return drag state')

    const els = [0, 1, 2, 3].map((rowIndex) => {
      const el = createConnectedDiv()
      el.getBoundingClientRect = () => ({
        x: 0,
        y: rowIndex * 40,
        width: 200,
        height: 40,
        top: rowIndex * 40,
        left: 0,
        right: 200,
        bottom: (rowIndex + 1) * 40,
        toJSON: () => ({})
      })
      return el
    })
    const [scaleEl, frameEl, sectionEl, rectEl] = els
    try {
      drag.setupItem(scaleEl, () => ({ id: 'SCALE' }))
      drag.setupItem(frameEl, () => ({ id: 'FRAME' }))
      drag.setupItem(sectionEl, () => ({ id: 'SECTION' }))
      drag.setupItem(rectEl, () => ({ id: 'RECTANGLE' }))

      // Drag FRAME (index 1) onto the bottom edge of SCALE (index 0) -> flat targetIndex is 1.
      frameEl.dispatchEvent(createDragEvent('dragstart'))
      flushFrames()
      scaleEl.dispatchEvent(createDragEvent('dragenter', { clientX: 50, clientY: 36 }))
      scaleEl.dispatchEvent(createDragEvent('dragover', { clientX: 50, clientY: 36 }))
      flushFrames()
      expect(drag.instruction.value?.operation).toBe('reorder-after')
      scaleEl.dispatchEvent(createDragEvent('drop', { clientX: 50, clientY: 36 }))
      frameEl.dispatchEvent(createDragEvent('dragend'))

      // Drag SECTION (index 2) onto the top edge of RECTANGLE (index 3) -> flat targetIndex is 2.
      sectionEl.dispatchEvent(createDragEvent('dragstart'))
      flushFrames()
      rectEl.dispatchEvent(createDragEvent('dragenter', { clientX: 50, clientY: 124 }))
      rectEl.dispatchEvent(createDragEvent('dragover', { clientX: 50, clientY: 124 }))
      flushFrames()
      expect(drag.instruction.value?.operation).toBe('reorder-before')
      rectEl.dispatchEvent(createDragEvent('drop', { clientX: 50, clientY: 124 }))
      sectionEl.dispatchEvent(createDragEvent('dragend'))

      expect(moves).toEqual([
        { sourceId: 'FRAME', targetIndex: 1 },
        { sourceId: 'SECTION', targetIndex: 2 }
      ])
    } finally {
      scope.stop()
      for (const el of els) el.remove()
    }
  })

  test('ignores same-index neighbor edge drops by default', () => {
    const moves: Array<{ sourceId: string; targetIndex: number }> = []
    const scope = effectScope()
    const drag = scope.run(() =>
      useFlatReorderDrag({
        items: () => [{ id: 'A' }, { id: 'B' }],
        onMove: (sourceId, targetIndex) => {
          moves.push({ sourceId, targetIndex })
        }
      })
    )
    if (!drag) throw new Error('expected effectScope to return drag state')

    const els = [0, 1].map((rowIndex) => {
      const el = createConnectedDiv()
      el.getBoundingClientRect = () => ({
        x: 0,
        y: rowIndex * 40,
        width: 200,
        height: 40,
        top: rowIndex * 40,
        left: 0,
        right: 200,
        bottom: (rowIndex + 1) * 40,
        toJSON: () => ({})
      })
      return el
    })
    const [aEl, bEl] = els
    try {
      drag.setupItem(aEl, () => ({ id: 'A' }))
      drag.setupItem(bEl, () => ({ id: 'B' }))

      bEl.dispatchEvent(createDragEvent('dragstart'))
      flushFrames()
      aEl.dispatchEvent(createDragEvent('dragenter', { clientX: 50, clientY: 36 }))
      aEl.dispatchEvent(createDragEvent('dragover', { clientX: 50, clientY: 36 }))
      flushFrames()
      aEl.dispatchEvent(createDragEvent('drop', { clientX: 50, clientY: 36 }))
      bEl.dispatchEvent(createDragEvent('dragend'))

      expect(moves).toEqual([])
    } finally {
      scope.stop()
      for (const el of els) el.remove()
    }
  })
})
