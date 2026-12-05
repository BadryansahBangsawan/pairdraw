import { afterEach, expect, test } from 'bun:test'

import { Window } from 'happy-dom'
import { effectScope, ref, type EffectScope } from 'vue'

import { SceneGraph } from '@pairdraw/scene-graph'

import { createEditorStore } from '@/app/editor/session'
import { usePresentationStage } from '@/app/slides/stage'

import { asDouble } from '#tests/helpers/doubles'

let scope: EffectScope | null = null
let dom: Window | null = null
const savedGlobals = new Map<string, unknown>()

function installDOM() {
  const win = new Window()
  dom = win
  const keys = [
    'window',
    'document',
    'HTMLElement',
    'HTMLCanvasElement',
    'Element',
    'MouseEvent',
    'WheelEvent',
    'Event',
    'ResizeObserver',
    'requestAnimationFrame'
  ] as const
  for (const key of keys) {
    savedGlobals.set(key, Reflect.get(globalThis, key))
    Reflect.set(globalThis, key, Reflect.get(win, key))
  }
  return win
}

afterEach(() => {
  scope?.stop()
  scope = null
  for (const [key, value] of savedGlobals) {
    if (value === undefined) Reflect.deleteProperty(globalThis, key)
    else Reflect.set(globalThis, key, value)
  }
  savedGlobals.clear()
  dom?.close()
  dom = null
})

function setup(win: Window) {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const slides = [0, 1, 2].map((index) =>
    graph.createNode('FRAME', pageId, {
      name: `Slide ${index + 1}`,
      x: index * 900,
      width: 800,
      height: 600
    })
  )
  const store = createEditorStore(graph)
  expect(store.startPresentation(slides[0].id)).toBe(true)

  const stageEl = win.document.createElement('section')
  const canvasEl = win.document.createElement('canvas')
  stageEl.appendChild(canvasEl)
  win.document.body.appendChild(stageEl)
  scope = effectScope()
  scope.run(() => {
    usePresentationStage(store, ref(asDouble<HTMLElement>(stageEl)))
  })
  return { store, canvasEl, slides }
}

type DOMTarget = ReturnType<Window['document']['createElement']>

function fire(win: Window, target: DOMTarget, type: string, x = 0, y = 0) {
  target.dispatchEvent(
    new win.MouseEvent(type, {
      button: 0,
      clientX: x,
      clientY: y,
      bubbles: true,
      cancelable: true
    })
  )
}

test('the Select tool steps the deck on a press', () => {
  const win = installDOM()
  const { store, canvasEl, slides } = setup(win)
  store.setTool('SELECT')
  fire(win, canvasEl, 'mousedown')
  expect(store.getPresentation()?.slideId).toBe(slides[1].id)
  store.dispose()
})

// A browser cancels the Hand tool's `pointerdown`, which suppresses `mousedown`; the click that
// follows a press without movement is what steps. The Playwright slides spec covers it for real.
test('a Hand-tool click steps the deck once, in the order a browser fires events', () => {
  const win = installDOM()
  const { store, canvasEl, slides } = setup(win)
  store.setTool('HAND')
  fire(win, canvasEl, 'pointerdown', 100, 100)
  fire(win, canvasEl, 'click', 101, 100)
  expect(store.getPresentation()?.slideId).toBe(slides[1].id)
  store.dispose()
})

test('a Hand-tool drag does not step the deck', () => {
  const win = installDOM()
  const { store, canvasEl, slides } = setup(win)
  store.setTool('HAND')
  fire(win, canvasEl, 'pointerdown', 100, 100)
  fire(win, canvasEl, 'click', 300, 220)
  expect(store.getPresentation()?.slideId).toBe(slides[0].id)
  store.dispose()
})

// A Hand-tool press that ends outside the stage fires no click there; the next press, here with
// the Select tool, must not count it.
test('a Hand-tool press with no click does not make a later click step twice', () => {
  const win = installDOM()
  const { store, canvasEl, slides } = setup(win)
  store.setTool('HAND')
  fire(win, canvasEl, 'pointerdown', 100, 100)
  store.setTool('SELECT')
  fire(win, canvasEl, 'pointerdown', 100, 100)
  fire(win, canvasEl, 'mousedown', 100, 100)
  fire(win, canvasEl, 'click', 100, 100)
  expect(store.getPresentation()?.slideId).toBe(slides[1].id)
  store.dispose()
})
