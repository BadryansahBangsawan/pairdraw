/**
 * Converts the scene-graph test traces (`trace/trace-preload.ts`, `TRACE_SCOPES=1`, full results)
 * of graphs that call S2 members into S2 driver scripts, as `core/convert-traces.ts` does for S1.
 *
 * A graph converts when it calls at least one S2 member, every other top-level call is an S1
 * operation, no argument is a function, it creates no variables, writes no table outside graph
 * methods and its ids map one to one onto the driver's counter ids. It is kept when every result
 * the trace can compare equals `runSpatialScript`'s, so a kept script replays the test's calls.
 * `Set` arguments become id lists and `hitTestDropTarget`'s options its `componentSetIds`.
 *
 * Usage (Bun): bun rust/parity/scene-graph/spatial/convert-traces.ts <trace dir> <out.jsonl>
 * Writes one `{"file","graph","script"}` per kept graph and prints the counts as JSON.
 */
import { createReadStream, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

import { toUint8Array } from 'js-base64'

import { isRecord } from '../core/codec.ts'
import { runSpatialScript } from '../spatial.ts'

type TraceValue = unknown
interface Call {
  s: number
  p?: number
  m: string
  a: TraceValue[]
  r?: TraceValue
  e?: string
}
interface Graph {
  id: number
  file: string
  ctorSeen: boolean
  calls: Call[]
  end?: Record<string, unknown>
}

const BAD_MARKERS = new Set(['$fn', '$iter', '$trunc', '$cycle', '$promise', '$graph', '$big'])

/** Driver op field names per method, S1's (`core/convert-traces.ts`) and the S2 members. */
const S1: Record<string, string[]> = {
  addPage: ['name'],
  getPages: ['includeInternal'],
  getNode: ['id'],
  countDescendants: ['id'],
  getChildren: ['id'],
  isContainer: ['id'],
  isDescendant: ['id', 'ancestor'],
  pageOf: ['id'],
  clearAbsPosCache: [],
  getAbsolutePosition: ['id'],
  getAbsoluteBounds: ['id'],
  isEntityIdTaken: ['id'],
  flattenTree: ['parentId', 'depth'],
  createNode: ['type', 'parent', 'overrides'],
  createNodeWithId: ['id', 'type', 'parent', 'overrides'],
  cloneTree: ['id', 'parent', 'overrides'],
  updateNode: ['id', 'changes'],
  updateNodePreview: ['id', 'changes'],
  updateNodePositionPreview: ['id', 'x', 'y'],
  restoreNodeProperties: ['id', 'changes', 'absent'],
  reparentNode: ['id', 'parent'],
  insertChildAt: ['id', 'parent', 'index'],
  deleteNode: ['id'],
  takeSourceMarks: [],
  addSourceMarks: ['id', 'fields'],
  removeSourceMarks: ['id', 'fields'],
  willChangeVariables: [],
  withLayoutMutations: ['$scope'],
  applyDerivedLayoutDuring: ['$scope'],
  applyComponentDerivedDuring: ['$scope'],
  preserveSourceMetadataDuring: ['$scope'],
  withBufferedEvents: ['$scope'],
  runPreviewUpdates: ['$scope']
}
const S2: Record<string, string[]> = {
  hitTest: ['px', 'py', 'scopeId'],
  hitTestDeep: ['px', 'py', 'scopeId', 'pad'],
  hitTestSelectable: ['px', 'py', 'scopeId', 'selectedIds', 'pad', 'locked'],
  hitTestOpenContainer: ['px', 'py', 'scopeId'],
  isOpenContainer: ['nodeId'],
  isPointInNode: ['nodeId', 'px', 'py'],
  hitTestDropTarget: ['px', 'py', 'excludeIds', 'scopeId', '$options']
}
const PARAMS = { ...S1, ...S2 }
const NODE_RESULT = new Set(['addPage', 'createNode', 'createNodeWithId', 'cloneTree', ...Object.keys(S2)])
const NODE_LIST_RESULT = new Set(['getChildren', 'getPages'])

function hasMarker(value: TraceValue): boolean {
  if (Array.isArray(value)) return value.some(hasMarker)
  if (!isRecord(value)) return false
  return Object.keys(value).some((key) => BAD_MARKERS.has(key) || hasMarker(value[key]))
}

function strings(value: TraceValue, out: Set<string>): void {
  if (typeof value === 'string') out.add(value)
  else if (Array.isArray(value)) for (const item of value) strings(item, out)
  else if (isRecord(value))
    for (const key of Object.keys(value)) {
      out.add(key)
      strings(value[key], out)
    }
}

/** A trace value as a driver value, ids mapped; a `Set` becomes its list. */
function toDriver(value: TraceValue, id: (s: string) => string): TraceValue {
  if (typeof value === 'string') return id(value)
  if (Array.isArray(value)) return value.map((item) => toDriver(item, id))
  if (!isRecord(value)) return value
  const keys = Object.keys(value)
  if (keys.length === 1) {
    const [key] = keys
    const inner = value[key]
    if (key === '$u') return { $undefined: true }
    if (key === '$num') {
      const names: Record<string, string> = { Inf: 'Infinity', '-Inf': '-Infinity' }
      return { $num: typeof inner === 'string' ? (names[inner] ?? inner) : inner }
    }
    if (key === '$bytes' && typeof inner === 'string') return { $bytes: [...toUint8Array(inner)] }
    if (key === '$node' && typeof inner === 'string') return id(inner)
    if (key === '$set') return toDriver(inner, id)
    if (key === '$map') return { $map: toDriver(inner, id) }
  }
  const out: Record<string, TraceValue> = {}
  for (const key of keys) out[id(key)] = toDriver(value[key], id)
  return out
}

function isUndefinedMarker(value: TraceValue): boolean {
  return isRecord(value) && value.$u === 1 && Object.keys(value).length === 1
}

async function readGraphs(file: string): Promise<Graph[]> {
  const graphs = new Map<number, Graph>()
  const lines = createInterface({ input: createReadStream(file), crlfDelay: Infinity })
  for await (const line of lines) {
    if (!line) continue
    const record: unknown = JSON.parse(line)
    if (!isRecord(record) || typeof record.g !== 'number') continue
    if (record.k === 'ctor')
      graphs.set(record.g, {
        id: record.g,
        file: String(record.file).replace(/:\d+$/, ''),
        ctorSeen: record.ctorSeen === true,
        calls: []
      })
    else if (record.k === 'c') {
      const graph = graphs.get(record.g)
      if (graph && typeof record.m === 'string' && typeof record.s === 'number')
        graph.calls.push({
          s: record.s,
          p: typeof record.p === 'number' ? record.p : undefined,
          m: record.m,
          a: Array.isArray(record.a) ? record.a : [],
          r: record.r,
          e: typeof record.e === 'string' ? record.e : undefined
        })
    } else if (record.k === 'end') {
      const graph = graphs.get(record.g)
      if (graph) graph.end = record
    }
  }
  return [...graphs.values()]
}

function childrenOf(calls: Call[]): Map<number | undefined, Call[]> {
  const kids = new Map<number | undefined, Call[]>()
  for (const call of calls) {
    const list = kids.get(call.p) ?? []
    list.push(call)
    kids.set(call.p, list)
  }
  for (const list of kids.values()) list.sort((a, b) => a.s - b.s)
  return kids
}

type Expected = { ok: TraceValue } | { error: string } | null

function expectedResult(call: Call, id: (s: string) => string, quoted: (s: string) => string): Expected {
  if (call.e !== undefined) return { error: quoted(call.e) }
  const r = call.r
  if (NODE_RESULT.has(call.m)) {
    if (isRecord(r) && typeof r.id === 'string') return { ok: id(r.id) }
    if (isRecord(r) && typeof r.$node === 'string') return { ok: id(r.$node) }
    return { ok: toDriver(r, id) }
  }
  if (NODE_LIST_RESULT.has(call.m) && Array.isArray(r))
    return { ok: r.map((node) => (isRecord(node) ? id(String(node.id ?? node.$node)) : node)) }
  if (call.m === 'flattenTree') return null
  return { ok: toDriver(r, id) }
}

function convert(calls: Call[], id: (s: string) => string, quoted: (s: string) => string) {
  const kids = childrenOf(calls)
  const expected: Expected[] = []
  const build = (call: Call): TraceValue => {
    const params = PARAMS[call.m]
    const op: Record<string, TraceValue> = { op: call.m }
    call.a.forEach((arg, i) => {
      const name = params[i]
      if (name === '$scope' || isUndefinedMarker(arg)) return
      if (name === '$options') {
        if (isRecord(arg) && arg.componentSetIds !== undefined) op.componentSetIds = toDriver(arg.componentSetIds, id)
        return
      }
      op[name] = toDriver(arg, id)
    })
    if (params.includes('$scope')) op.ops = (kids.get(call.s) ?? []).map(build)
    if (call.m === 'restoreNodeProperties' && op.absent === undefined) op.absent = []
    expected.push(expectedResult(call, id, quoted))
    return op
  }
  return { script: (kids.get(undefined) ?? []).map(build), expected }
}

function errorMessage(text: string): string {
  const at = text.indexOf(': ')
  return at === -1 ? text : text.slice(at + 2)
}

const counts = { graphs: 0, withS2: 0, rejected: 0, notEqual: 0, kept: 0 }
const [dir, outFile] = process.argv.slice(2)
if (!dir || !outFile) throw new Error('usage: convert-traces.ts <trace dir> <out.jsonl>')
const lines: string[] = []
for (const name of readdirSync(dir).filter((f) => f.endsWith('.jsonl')).sort()) {
  for (const graph of await readGraphs(join(dir, name))) {
    counts.graphs++
    const calls = graph.calls.filter((c) => !(c.s === 0 && c.m === 'addPage'))
    if (!calls.some((c) => c.p === undefined && c.m in S2)) continue
    counts.withS2++
    const end = graph.end
    if (
      !end ||
      !graph.ctorSeen ||
      calls.some((c) => hasMarker(c.a) || !(c.m in PARAMS)) ||
      end.vars !== 0 ||
      end.directWrites !== 0 ||
      end.mapReplaced !== 0
    ) {
      counts.rejected++
      continue
    }
    const minted = Array.isArray(end.minted) ? end.minted.map(String) : []
    const forward = new Map(minted.map((m, i) => [m, `0:${i + 1}`]))
    const back = new Set(forward.values())
    const seen = new Set<string>()
    for (const call of calls) {
      strings(call.a, seen)
      strings(call.r, seen)
    }
    if (forward.size !== minted.length || [...seen].some((s) => !forward.has(s) && back.has(s))) {
      counts.rejected++
      continue
    }
    const id = (s: string) => forward.get(s) ?? s
    const quoted = (s: string) => s.replace(/[^\s"()]+/g, (token) => id(token))
    const { script, expected } = convert(calls, id, quoted)
    const output: unknown = JSON.parse(runSpatialScript(JSON.stringify(script)))
    const results = isRecord(output) && Array.isArray(output.results) ? output.results : []
    const equal =
      results.length === expected.length &&
      expected.every((want, i) => {
        const got: unknown = results[i]
        if (want === null) return true
        if ('error' in want)
          return isRecord(got) && typeof got.error === 'string' && errorMessage(got.error) === want.error
        return isRecord(got) && JSON.stringify(got.ok) === JSON.stringify(want.ok)
      })
    if (!equal) {
      counts.notEqual++
      continue
    }
    counts.kept++
    lines.push(JSON.stringify({ file: graph.file, graph: graph.id, script }))
  }
}
writeFileSync(outFile, lines.length ? `${lines.join('\n')}\n` : '')
console.log(JSON.stringify(counts))
