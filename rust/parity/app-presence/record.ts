/**
 * Records what `src/app/presence/cursor-motion.ts` draws, for `rust/shared/app-presence`:
 * scripts of moves on a clock this file holds, and after every move and every wake the cursors,
 * the view and when it wants to be woken next.
 *
 * Usage, from the repository root:
 *   bun rust/parity/app-presence/record.ts > rust/shared/app-presence/tests/fixtures/motion.json
 */
let now = 1000
type Wake = { frame: boolean; at: number; run: () => void }
let wake: Wake | null = null
let count = 0
Object.defineProperty(performance, 'now', { value: () => now, configurable: true })
const later = (frame: boolean, at: number, run: () => void) => {
  wake = { frame, at, run }
  return ++count
}
const real = globalThis.setTimeout
globalThis.requestAnimationFrame = (run) => later(true, now + 16, () => run(now))
globalThis.cancelAnimationFrame = () => void (wake = null)

const { showCursors, glideViewTo, stopViewGlide } = await import('@/app/presence/cursor-motion')
const { updateAnimationPreference } = await import('@/app/settings/preferences/store')
type Store = Parameters<typeof showCursors>[0]
type Targets = Parameters<typeof showCursors>[1]

type Op =
  | { op: 'show'; targets: { id: string; x: number; y: number }[] }
  | { op: 'glide'; x: number; y: number; zoom: number }
  | { op: 'stop' }
  | { op: 'animate'; on: boolean }
  | { op: 'visible'; on: boolean }
  | { op: 'zoom'; zoom: number }
/** Runs `ops` at their times, waking the motion whenever it asks, until `end`. */
function record(ops: [number, Op][], end: number) {
  now = 1000
  wake = null
  updateAnimationPreference('system')
  const view = { x: 0, y: 0 }
  const state = { zoom: 1, panX: 0, panY: 0, showRemoteCursors: true, presenceCursors: [] as { id: string; x: number; y: number; status?: string }[] }
  const store = {
    state,
    requestRepaint() {},
    viewportCanvasCenter: () => ({ x: view.x * state.zoom + state.panX, y: view.y * state.zoom + state.panY })
  } as unknown as Store
  const rows: unknown[] = []
  const snap = (op: Op | null) =>
    rows.push({
      now,
      op,
      cursors: state.presenceCursors.map(({ id, x, y, status }) => ({ id, x, y, status: status ?? null })),
      view: { ...view, zoom: state.zoom },
      wake: wake && { frame: wake.frame, after: wake.at - now }
    })
  const queue = ops.map(([at, op]) => ({ at: 1000 + at, op }))
  for (;;) {
    const next = queue[0]
    const waking = wake as Wake | null
    if (waking && waking.at <= 1000 + end && (!next || waking.at <= next.at)) {
      now = waking.at
      wake = null
      waking.run()
      snap(null)
    } else if (next) {
      queue.shift()
      now = next.at
      const op = next.op
      if (op.op === 'show')
        showCursors(store, op.targets.map((t) => ({ ...t, kind: 'agent', name: t.id, activity: 'writing', color: { r: 0, g: 0, b: 0, a: 1 } })) as Targets)
      else if (op.op === 'glide')
        glideViewTo(store, { x: op.x, y: op.y }, op.zoom, (x, y, zoom) => {
          view.x = x
          view.y = y
          state.zoom = zoom
        })
      else if (op.op === 'stop') stopViewGlide(store)
      else if (op.op === 'animate') updateAnimationPreference(op.on ? 'system' : 'off')
      else if (op.op === 'visible') state.showRemoteCursors = op.on
      else state.zoom = op.zoom
      snap(op)
    } else break
  }
  return rows
}

const at = (id: string, x: number, y: number) => ({ id, x, y })
const show = (...targets: { id: string; x: number; y: number }[]): Op => ({ op: 'show', targets })
globalThis.setTimeout = ((run: () => void, delay = 0) => later(false, now + delay, run)) as typeof setTimeout
globalThis.clearTimeout = (() => void (wake = null)) as typeof clearTimeout
const scripts = {
  rest: record([[0, show(at('a', 40, 60))]], 4200),
  'lone move': record([[0, show(at('a', 0, 0))], [900, show(at('a', 300, -120))]], 2600),
  stream: record([[0, show(at('a', 0, 0))], [500, show(at('a', 100, 0))], [650, show(at('a', 220, 40))], [670, show(at('a', 230, 90))], [1000, show(at('a', 10, 10))]], 1500),
  'move out of a float': record([[0, show(at('a', 40, 60))], [1733, show(at('a', 80, 60))]], 2300),
  'three agents': record([[0, show(at('a', 0, 0), at('b', 50, 50))], [300, show(at('b', 90, 50), at('c', 7, 7), at('a', 0, 0))], [1600, show(at('c', 9, 7))]], 3000),
  'float at a zoom': record([[0, { op: 'zoom', zoom: 0.25 }], [0, show(at('a', 40, 60))]], 2000),
  'reduced motion': record([[0, { op: 'animate', on: false }], [0, show(at('a', 40, 60))], [100, show(at('a', 400, 60))], [200, { op: 'glide', x: 5, y: 6, zoom: 2 }], [1500, show(at('a', 1, 1))]], 3000),
  hidden: record([[0, { op: 'visible', on: false }], [0, show(at('a', 40, 60))], [600, show(at('a', 80, 60))], [1000, { op: 'visible', on: true }], [1000, show(at('a', 80, 60))]], 1400),
  'view glides': record([[0, show(at('a', 40, 60))], [100, { op: 'glide', x: 500, y: 300, zoom: 1 }], [220, { op: 'glide', x: -200, y: 40, zoom: 4 }], [600, { op: 'glide', x: -200, y: 40, zoom: 4 }], [700, { op: 'glide', x: 0, y: 0, zoom: 0.5 }], [800, { op: 'stop' }]], 1100)
}
globalThis.setTimeout = real
await Bun.write(Bun.stdout, JSON.stringify(scripts))
process.exit(0)
