import { afterAll, afterEach, describe, expect, test } from 'bun:test'

import { Window } from 'happy-dom'
import { defineComponent, h, nextTick, ref, type App } from 'vue'

import { CanvasStartError } from '@pairdraw/vue/canvas'

import {
  classifyCanvasFailure,
  createCanvasFailureState,
  useCanvasFailureFocus
} from '@/app/editor/canvas/failure'

import { asDouble } from '#tests/helpers/doubles'
import { createDOMTestRenderer } from '#tests/helpers/vue/renderer'

const DOM_GLOBALS = [
  'window',
  'document',
  'navigator',
  'Node',
  'Element',
  'HTMLElement',
  'HTMLButtonElement',
  'HTMLCanvasElement',
  'Text',
  'Comment',
  'DocumentFragment'
] as const

function installDOM() {
  const previous = DOM_GLOBALS.map(
    (name) => [name, Reflect.get(globalThis, name) as unknown] as const
  )
  const window = new Window({ url: 'http://localhost/' })
  Object.assign(globalThis, {
    window,
    document: window.document,
    navigator: window.navigator,
    Node: window.Node,
    Element: window.Element,
    HTMLElement: window.HTMLElement,
    HTMLButtonElement: window.HTMLButtonElement,
    HTMLCanvasElement: window.HTMLCanvasElement,
    Text: window.Text,
    Comment: window.Comment,
    DocumentFragment: window.DocumentFragment
  })
  return {
    window,
    restore() {
      for (const [name, value] of previous) {
        if (value === undefined) Reflect.deleteProperty(globalThis, name)
        else Reflect.set(globalThis, name, value)
      }
    }
  }
}

async function flush() {
  await nextTick()
  await Promise.resolve()
  await Promise.resolve()
}

let dom: ReturnType<typeof installDOM> | undefined
let mountedApp: App | undefined
let hostContainer: ReturnType<Window['document']['createElement']> | undefined

afterEach(() => {
  mountedApp?.unmount()
  hostContainer?.remove()
  mountedApp = undefined
  hostContainer = undefined
})

afterAll(() => {
  dom?.restore()
  dom = undefined
})

describe('a canvas that cannot start', () => {
  test('keeps the reason until the canvas draws or the person tries again', () => {
    const state = createCanvasFailureState()
    expect(state.failure.value).toBeNull()

    state.fail('webgl')
    expect(state.failure.value).toBe('webgl')

    state.ready()
    expect(state.failure.value).toBeNull()

    state.fail('unknown')
    state.retry()
    expect(state.failure.value).toBeNull()
  })

  test('every retry starts the canvases again', () => {
    const state = createCanvasFailureState()
    expect(state.attempt.value).toBe(0)
    state.retry()
    state.retry()
    expect(state.attempt.value).toBe(2)
    state.fail('webgl')
    state.retry()
    expect(state.attempt.value).toBe(3)
  })

  test('remembers failure across retry until the next canvas draws', () => {
    const state = createCanvasFailureState()
    expect(state.ready()).toBe(false)

    state.retry()
    expect(state.ready()).toBe(false)

    state.fail('webgl')
    state.retry()
    expect(state.failure.value).toBeNull()
    expect(state.ready()).toBe(true)
    expect(state.ready()).toBe(false)

    state.fail('webgl')
    state.retry()
    state.fail('webgl')
    state.retry()
    expect(state.ready()).toBe(true)
  })

  async function mountFocusHost() {
    dom ??= installDOM()
    const document = dom.window.document
    const renderer = createDOMTestRenderer(asDouble<Document>(document))
    const failure = createCanvasFailureState()
    const canvasRef = ref<HTMLCanvasElement | null>(null)
    const retryButton = ref<HTMLButtonElement | null>(null)
    const fieldRef = ref<HTMLInputElement | null>(null)
    let restoreOnReady: (hadFailure: boolean) => void = () => undefined

    const Host = defineComponent({
      setup() {
        const focus = useCanvasFailureFocus(failure, canvasRef, retryButton)
        restoreOnReady = focus.restoreOnReady
        return () =>
          h('div', [
            h('canvas', {
              key: `overlays-${failure.attempt.value}`,
              ref: canvasRef,
              tabindex: '-1'
            }),
            h('input', { ref: fieldRef, 'aria-label': 'Layer name' }),
            failure.failure.value
              ? h('button', { ref: retryButton, type: 'button' }, 'Try again')
              : null
          ])
      }
    })

    const container = document.createElement('div')
    hostContainer = container
    document.body.append(container)
    mountedApp = renderer.createApp(Host)
    mountedApp.mount(asDouble<Element>(container))
    await flush()
    return {
      document,
      failure,
      canvasRef,
      retryButton,
      fieldRef,
      restore: (hadFailure: boolean) => restoreOnReady(hadFailure)
    }
  }

  test('focuses Try again on failure, then returns focus to the replacement canvas element', async () => {
    const { document, failure, canvasRef, retryButton, restore } = await mountFocusHost()

    const initialCanvas = canvasRef.value
    if (!initialCanvas) throw new Error('Expected initial canvas to mount')

    const initialHadFailure = failure.ready()
    expect(initialHadFailure).toBe(false)
    restore(initialHadFailure)
    await flush()
    expect(document.activeElement === asDouble(initialCanvas)).toBe(false)

    failure.fail('webgl')
    await flush()
    if (!retryButton.value) throw new Error('Expected retry button to mount')
    expect(document.activeElement === asDouble(retryButton.value)).toBe(true)

    failure.retry()
    const hadFailure = failure.ready()
    expect(hadFailure).toBe(true)
    restore(hadFailure)
    await flush()

    const recoveredCanvas = canvasRef.value
    if (!recoveredCanvas) throw new Error('Expected replacement canvas to mount')
    expect(recoveredCanvas === initialCanvas).toBe(false)
    expect(document.activeElement === asDouble(recoveredCanvas)).toBe(true)
  })

  test('leaves focus where the person put it while the canvas recovers', async () => {
    const { document, failure, canvasRef, fieldRef, restore } = await mountFocusHost()
    failure.fail('webgl')
    await flush()
    failure.retry()
    const hadFailure = failure.ready()
    expect(hadFailure).toBe(true)

    const field = fieldRef.value
    if (!field) throw new Error('Expected the field to mount')
    field.focus()
    expect(document.activeElement === asDouble(field)).toBe(true)

    restore(hadFailure)
    await flush()
    expect(document.activeElement === asDouble(field)).toBe(true)
    const recoveredCanvas = canvasRef.value
    if (!recoveredCanvas) throw new Error('Expected the replacement canvas to mount')
    expect(document.activeElement === asDouble(recoveredCanvas)).toBe(false)
  })

  test('does not focus a canvas that a later retry replaced', async () => {
    const { document, failure, canvasRef, restore } = await mountFocusHost()
    failure.fail('webgl')
    await flush()
    failure.retry()
    const hadFailure = failure.ready()
    restore(hadFailure)
    failure.retry()
    await flush()
    const currentCanvas = canvasRef.value
    if (!currentCanvas) throw new Error('Expected a canvas to mount')
    expect(document.activeElement === asDouble(currentCanvas)).toBe(false)
  })

  test('does not focus a canvas that failed again before recovery settled', async () => {
    const { document, failure, canvasRef, retryButton, restore } = await mountFocusHost()
    failure.fail('webgl')
    await flush()
    failure.retry()
    const hadFailure = failure.ready()
    restore(hadFailure)
    failure.fail('webgl')
    await flush()
    if (!retryButton.value) throw new Error('Expected the retry button to mount again')
    expect(document.activeElement === asDouble(retryButton.value)).toBe(true)
    const currentCanvas = canvasRef.value
    if (!currentCanvas) throw new Error('Expected a canvas to mount')
    expect(document.activeElement === asDouble(currentCanvas)).toBe(false)
  })
})

describe('the reason a canvas cannot start', () => {
  test('classifies the loader failures the banner localizes', () => {
    expect(
      classifyCanvasFailure(new Error('WebGL is unavailable, so the canvas cannot draw'))
    ).toBe('webgl')
    expect(classifyCanvasFailure(new Error('Failed to fetch'))).toBe('unknown')
    expect(classifyCanvasFailure('WebGL is unavailable')).toBe('webgl')
    expect(classifyCanvasFailure(new CanvasStartError('webgl'))).toBe('webgl')
    expect(classifyCanvasFailure(new CanvasStartError('unknown'))).toBe('unknown')
  })
})
