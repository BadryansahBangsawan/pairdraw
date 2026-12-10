// Bun preload: trace SceneGraph method calls per graph instance into JSONL.
// Env: TRACE_OUT (dir), TRACE_LABEL, TRACE_ROOT (worktree root).
import { appendFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'

const ROOT = process.env.TRACE_ROOT ?? process.cwd()
const OUT = process.env.TRACE_OUT ?? '/tmp/trace'
const LABEL = process.env.TRACE_LABEL ?? 'run'
mkdirSync(OUT, { recursive: true })
const file = join(OUT, `trace-${LABEL}-${process.pid}.jsonl`)

const { SceneGraph } = await import(join(ROOT, 'packages/scene-graph/src/graph.ts'))
const { generateId } = await import(join(ROOT, 'packages/scene-graph/src/ids.ts'))

let buf: string[] = []
let bufLen = 0
function out(rec: unknown) {
  const s = JSON.stringify(rec)
  buf.push(s)
  bufLen += s.length
  if (bufLen > 4_000_000) flush()
}
function flush() {
  if (buf.length === 0) return
  appendFileSync(file, buf.join('\n') + '\n')
  buf = []
  bufLen = 0
}

type GState = {
  id: number
  seq: number
  minted: string[]
  nodesMap: unknown
  mapReplaced: number
  directWrites: number
  graph: any
}
const states = new WeakMap<object, GState>()
const allStates: GState[] = []
let nextGraph = 0
let depth = 0
let currentGraph: object | null = null

// Serialization flags for the current value
let flags = { fn: 0, bytes: 0, cycle: 0, iter: 0, nodeRef: 0, cls: 0, trunc: 0 }
let budget = 0

export function ser(v: any, g: any, stack: any[], topArg: boolean): any {
  if (--budget < 0) {
    flags.trunc++
    return { $trunc: 1 }
  }
  if (v === undefined) return { $u: 1 }
  if (typeof v === 'number') {
    if (Object.is(v, -0)) return { $num: '-0' }
    if (Number.isNaN(v)) return { $num: 'NaN' }
    if (!Number.isFinite(v)) return { $num: v > 0 ? 'Inf' : '-Inf' }
    return v
  }
  if (typeof v === 'bigint') return { $big: String(v) }
  if (typeof v === 'function') {
    flags.fn++
    return { $fn: v.name || 'anon' }
  }
  if (v === null || typeof v !== 'object') return v
  if (stack.includes(v)) {
    flags.cycle++
    return { $cycle: 1 }
  }
  if (topArg && g && typeof v.id === 'string' && g.nodes?.get?.(v.id) === v) {
    flags.nodeRef++
    return { $node: v.id }
  }
  if (v instanceof SceneGraph) {
    flags.cls++
    return { $graph: states.get(v)?.id ?? -1 }
  }
  if (ArrayBuffer.isView(v)) {
    flags.bytes++
    return { $bytes: Buffer.from(v.buffer, v.byteOffset, v.byteLength).toString('base64') }
  }
  stack.push(v)
  try {
    if (Array.isArray(v)) return v.map((x) => ser(x, g, stack, false))
    if (v instanceof Map) return { $map: [...v].map(([k, x]) => [ser(k, g, stack, false), ser(x, g, stack, false)]) }
    if (v instanceof Set) return { $set: [...v].map((x) => ser(x, g, stack, false)) }
    if (typeof v[Symbol.iterator] === 'function' || typeof v.next === 'function') {
      flags.iter++
      return { $iter: 1 }
    }
    if (v instanceof Promise) {
      flags.cls++
      return { $promise: 1 }
    }
    const proto = Object.getPrototypeOf(v)
    if (proto !== Object.prototype && proto !== null) flags.cls++
    const o: Record<string, unknown> = {}
    for (const k of Object.keys(v)) o[k] = ser(v[k], g, stack, false)
    return o
  } finally {
    stack.pop()
  }
}

function callerOf(): string {
  const st = new Error().stack ?? ''
  for (const line of st.split('\n').slice(1)) {
    if (line.includes('trace-preload')) continue
    if (line.includes('scene-graph/src/graph.ts') || line.includes('(native')) continue
    const m = line.match(/\((.*?):\d+:\d+\)|at (\/.*?):\d+:\d+/)
    const p = m?.[1] ?? m?.[2]
    if (p) return p.startsWith(ROOT) ? p.slice(ROOT.length + 1) : p
  }
  return '?'
}

function stateFor(g: any, method: string): GState {
  let s = states.get(g)
  if (s) return s
  const ctor = method === 'addPage' && g.nodes.size === 1
  s = {
    id: nextGraph++,
    seq: 0,
    minted: [g.rootId],
    nodesMap: g.nodes,
    mapReplaced: 0,
    directWrites: 0,
    graph: g
  }
  states.set(g, s)
  allStates.push(s)
  const st = s
  const inner = g.idGenerator
  const customGen = inner !== generateId
  g.idGenerator = () => {
    const id = inner()
    st.minted.push(id)
    return id
  }
  watchMaps(g, st)
  out({ k: 'ctor', g: s.id, ctorSeen: ctor, customGen, file: callerOf() })
  return s
}

function watchMaps(g: any, st: GState) {
  for (const field of ['nodes', 'variables', 'variableCollections', 'images', 'activeMode']) {
    const m = g[field]
    if (!(m instanceof Map)) continue
    for (const op of ['set', 'delete', 'clear'] as const) {
      const orig = (m as any)[op].bind(m)
      Object.defineProperty(m, op, {
        configurable: true,
        value: (...a: unknown[]) => {
          if (depth === 0) st.directWrites++
          return orig(...a)
        }
      })
    }
  }
}

const proto = SceneGraph.prototype
export const SCOPES = new Set(['withLayoutMutations', 'applyImportedStateDuring', 'applyDerivedLayoutDuring', 'applyComponentDerivedDuring', 'preserveSourceMetadataDuring', 'withBufferedEvents', 'runPreviewUpdates'])
const scopeStack: Array<{ g: object; seq: number }> = []
const SCOPED = !!process.env.TRACE_SCOPES
if (!process.env.TRACE_NOPATCH) for (const name of Object.getOwnPropertyNames(proto)) {
  if (name === 'constructor') continue
  const desc = Object.getOwnPropertyDescriptor(proto, name)
  if (!desc || typeof desc.value !== 'function') continue
  const orig = desc.value
  Object.defineProperty(proto, name, {
    ...desc,
    value: function (this: any, ...args: unknown[]) {
      const s = stateFor(this, name)
      if (this.nodes !== s.nodesMap) {
        s.mapReplaced++
        s.nodesMap = this.nodes
        watchMaps(this, s)
      }
      const d = depth
      const seq = s.seq++
      if (d > 0) {
        out({ k: 'n', g: s.id, s: seq, d, m: name })
        depth++
        try {
          return orig.apply(this, args)
        } finally {
          depth--
        }
      }
      flags = { fn: 0, bytes: 0, cycle: 0, iter: 0, nodeRef: 0, cls: 0, trunc: 0 }; budget = 200000
      const scope = SCOPED && SCOPES.has(name)
      const parent = scopeStack.at(-1)
      const p = parent && parent.g === this ? parent.seq : undefined
      if (scope) {
        args = args.map((x: any) =>
          typeof x === 'function'
            ? (...cb: unknown[]) => {
                const saved = depth
                depth = 0
                scopeStack.push({ g: this, seq })
                try {
                  return x(...cb)
                } finally {
                  depth = saved
                  scopeStack.pop()
                }
              }
            : x
        )
      }
      const a = args.map((x: any) => {
        if (scope && typeof x === 'function') return { $scope: 1 }
        if (x && typeof x === 'object' && typeof x.id === 'string' && this.nodes.get(x.id) === x) {
          flags.nodeRef++
          return { $node: x.id }
        }
        return ser(x, this, [], false)
      })
      const argFlags = flags
      const caller = callerOf()
      depth++
      let r: unknown
      try {
        r = orig.apply(this, args)
      } catch (e: any) {
        depth--
        out({ k: 'c', g: s.id, s: seq, p, m: name, a, af: argFlags, e: String(e?.message ?? e), caller })
        throw e
      }
      depth--
      flags = { fn: 0, bytes: 0, cycle: 0, iter: 0, nodeRef: 0, cls: 0, trunc: 0 }; budget = 200000
      const rs = ser(r, this, [], false)
      const rOut = process.env.TRACE_RESULT_MODE === 'hash' ? { $h: String(Bun.hash(JSON.stringify(rs) ?? 'u')) } : rs
      out({ k: 'c', g: s.id, s: seq, p, m: name, a, af: argFlags, r: rOut, rf: flags, caller })
      return r
    }
  })
}

export function resetBudget() {
  budget = 200000
}
export function snapshotHash(g: any) {
  budget = 1e12
  return String(Bun.hash(JSON.stringify(ser([[...g.nodes], [...g.variables], [...g.variableCollections], [...g.activeMode]], null, [], false))))
}
function finish() {
  for (const s of allStates) {
    const g = s.graph
    const minted = new Set(s.minted)
    let nodes = 0
    let mintedNodes = 0
    for (const id of g.nodes.keys()) {
      nodes++
      if (minted.has(id)) mintedNodes++
    }
    budget = 1e12
    const snap = JSON.stringify(ser([[...g.nodes], [...g.variables], [...g.variableCollections], [...g.activeMode]], null, [], false))
    out({ k: 'end', g: s.id, hash: String(Bun.hash(snap)), minted: s.minted, nodes, mintedNodes, vars: g.variables.size, mapReplaced: s.mapReplaced, directWrites: s.directWrites })
  }
  allStates.length = 0
  flush()
}
if (!process.env.TRACE_NOPATCH) process.on('exit', finish)
if (!process.env.TRACE_NOPATCH) try {
  const t = await import('bun:test')
  t.afterAll(finish)
} catch {}
process.on('beforeExit', flush)
