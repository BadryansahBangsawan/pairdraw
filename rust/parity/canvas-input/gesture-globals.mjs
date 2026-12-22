// Minimal DOM globals for the canvas-input gesture driver. It loads the Vue composables that
// the app uses (`useCanvasInput`) with fake window, document and canvas objects; there is no
// layout, rendering or browser state here.
import { performance } from 'node:perf_hooks'

export class FakeTarget {
  constructor() {
    this.listeners = new Map()
  }
  addEventListener(type, fn, options) {
    const capture = typeof options === 'boolean' ? options : Boolean(options && options.capture)
    const list = this.listeners.get(type) ?? []
    if (!list.some((entry) => entry.fn === fn && entry.capture === capture)) {
      list.push({ fn, capture })
      this.listeners.set(type, list)
    }
  }
  removeEventListener(type, fn, options) {
    const capture = typeof options === 'boolean' ? options : Boolean(options && options.capture)
    const list = this.listeners.get(type)
    if (!list) return
    this.listeners.set(
      type,
      list.filter((entry) => entry.fn !== fn || entry.capture !== capture)
    )
  }
  dispatch(type, event) {
    const list = [...(this.listeners.get(type) ?? [])].sort(
      (a, b) => Number(b.capture) - Number(a.capture)
    )
    const stop = () => {
      event.__stopped = true
    }
    event.stopImmediatePropagation = stop
    for (const entry of list) {
      if (event.__stopped) break
      entry.fn(event)
    }
  }
}

let now = 0
const realSetTimeout = globalThis.setTimeout
const realClearTimeout = globalThis.clearTimeout
let virtualTimers = false
let timers = []
let nextTimerId = 1

export function useVirtualTimers(on) {
  virtualTimers = on
  timers = []
  nextTimerId = 1
}

globalThis.setTimeout = (fn, delay, ...args) => {
  if (!virtualTimers) return realSetTimeout(fn, delay, ...args)
  const id = nextTimerId++
  const ms = Number(delay)
  timers.push({ id, seq: id, fn, args, due: now + (Number.isFinite(ms) ? Math.max(0, ms) : 0) })
  return id
}
globalThis.clearTimeout = (id) => {
  if (!virtualTimers) return realClearTimeout(id)
  timers = timers.filter((timer) => timer.id !== id)
  return undefined
}

export function setNow(value) {
  now = value
  if (!virtualTimers) return
  for (;;) {
    const due = timers
      .filter((timer) => timer.due <= now)
      .sort((a, b) => a.due - b.due || a.seq - b.seq)[0]
    if (!due) break
    timers = timers.filter((timer) => timer.id !== due.id)
    due.fn(...due.args)
  }
}
try {
  Object.defineProperty(performance, 'now', { value: () => now, writable: true, configurable: true })
} catch {
  // The global already exposes a writable now on this runtime.
  performance.now = () => now
}

export const windowTarget = new FakeTarget()
export const documentTarget = new FakeTarget()
documentTarget.createElement = () => ({
  style: {},
  content: {},
  appendChild() {},
  focus() {},
  select() {},
  setSelectionRange() {},
  getBoundingClientRect() {
    return { left: 0, top: 0, width: 0, height: 0 }
  },
  addEventListener() {},
  removeEventListener() {}
})
documentTarget.body = { appendChild() {}, removeChild() {} }
documentTarget.documentElement = {}
globalThis.window = windowTarget
globalThis.document = documentTarget

export function makeCanvas() {
  const canvas = new FakeTarget()
  Object.assign(canvas, {
    clientWidth: 800,
    clientHeight: 600,
    width: 800,
    height: 600,
    style: {},
    focus() {},
    blur() {},
    setPointerCapture() {},
    releasePointerCapture() {},
    hasPointerCapture() {
      return false
    },
    getBoundingClientRect() {
      return { left: 0, top: 0, width: 800, height: 600 }
    }
  })
  return canvas
}
