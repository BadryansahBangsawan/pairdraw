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

test('clicking a presented slide advances to the next slide even when the Hand tool is active', () => {
  const win = installDOM()
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const slide1 = graph.createNode('FRAME', pageId, { name: 'Slide 1', width: 800, height: 600 })
  const slide2 = graph.createNode('FRAME', pageId, {
    name: 'Slide 2',
    x: 900,
    width: 800,
    height: 600
  })

  const store = createEditorStore(graph)
  store.setTool('HAND')
  expect(store.startPresentation(slide1.id)).toBe(true)
  expect(store.getPresentation()?.slideId).toBe(slide1.id)

  const stageEl = win.document.createElement('section')
  const canvasEl = win.document.createElement('canvas')
  stageEl.appendChild(canvasEl)
  win.document.body.appendChild(stageEl)

  scope = effectScope()
  scope.run(() => {
    usePresentationStage(store, ref(asDouble<HTMLElement>(stageEl)))
  })

  // Control: with the Select tool active, clicking the canvas advances to Slide 2.
  store.setTool('SELECT')
  canvasEl.dispatchEvent(
    new win.MouseEvent('mousedown', { button: 0, bubbles: true, cancelable: true })
  )
  expect(store.getPresentation()?.slideId).toBe(slide2.id)

  // Now switch back to Slide 1 with the Hand tool active: clicking should still advance.
  store.presentSlide(slide1.id)
  store.setTool('HAND')
  canvasEl.dispatchEvent(
    new win.MouseEvent('mousedown', { button: 0, bubbles: true, cancelable: true })
  )

  expect(store.getPresentation()?.slideId).toBe(slide2.id)
  store.dispose()
})
