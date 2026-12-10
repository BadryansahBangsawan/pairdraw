/**
 * Converts traces of the scene-graph test suite (`trace/trace-preload.ts`, recorded with
 * `TRACE_SCOPES=1` and full results) into S4 driver scripts: `core/convert-traces.ts` with the
 * instance members of `SceneGraph` added to the operations it accepts.
 *
 * A graph converts when every top-level call is an S1 or S4 operation, it calls at least one S4
 * member, no argument is a function, it
 * creates no variables, writes no table outside graph methods, and its ids map one to one onto the
 * driver's counter ids ("0:1", "0:2", ... in mint order). It is kept when it replays identically:
 * rerun on a `SceneGraph` that mints the recorded ids, every call's result or error and the final
 * snapshot hash equal the trace. Each kept script is then run through `runInstancesScript`, and
 * its results and final nodes (ids mapped back) are compared with the trace; scripts that reach a
 * member the driver leaves unported differ there and are kept all the same.
 *
 * Usage (Bun, for `Bun.hash`):
 *   TRACE_NOPATCH=1 bun rust/parity/scene-graph/instances/convert-traces.ts <trace dir> <out.jsonl>
 * Writes one `{"file","graph","script"}` per kept graph and prints the counts as JSON.
 */
import { createReadStream, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

import { toUint8Array } from 'js-base64'

import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { runInstancesScript } from '../instances.ts'
import { resetBudget, ser, snapshotHash } from '../trace/trace-preload.ts'
import { decode, isRecord } from '../core/codec.ts'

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

/** Driver op field names for each S1 method's positional arguments. */
const PARAMS: Record<string, string[]> = {
  addPage: ['name'],
  getPages: ['includeInternal'],
  getAllNodes: [],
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
  willChangeNode: ['id'],
  willChangeVariables: [],
  withLayoutMutations: ['$scope'],
  applyDerivedLayoutDuring: ['$scope'],
  applyComponentDerivedDuring: ['$scope'],
  preserveSourceMetadataDuring: ['$scope'],
  applyImportedStateDuring: ['$scope'],
  withBufferedEvents: ['$scope'],
  runPreviewUpdates: ['$scope'],
  createInstance: ['componentId', 'parent', 'overrides'],
  populateInstanceChildren: ['id', 'componentId', 'mode'],
  swapInstanceComponent: ['id', 'componentId', 'options'],
  syncInstances: ['componentId'],
  syncInstancesTogether: ['componentIds'],
  syncInstance: ['id'],
  detachInstance: ['id'],
  getMainComponent: ['id'],
  getInstances: ['componentId']
}

const S4_MEMBERS = new Set([
  'createInstance',
  'populateInstanceChildren',
  'swapInstanceComponent',
  'syncInstances',
  'syncInstancesTogether',
  'syncInstance',
  'detachInstance',
  'getMainComponent',
  'getInstances'
])

/** Methods whose result the driver gives as node ids. */
const NODE_RESULT = new Set(['addPage', 'createNode', 'createNodeWithId', 'cloneTree', 'createInstance', 'getMainComponent'])
const NODE_LIST_RESULT = new Set(['getChildren', 'getPages', 'getInstances'])
/** An id no graph holds, for `willChangeNode(undefined)`. */
const NO_NODE = '\u0000none'

function hasMarker(value: TraceValue, markers: Set<string>): string | null {
  if (Array.isArray(value)) {
    for (const item of value) {
      const found = hasMarker(item, markers)
      if (found) return found
    }
    return null
  }
  if (!isRecord(value)) return null
  for (const key of Object.keys(value)) {
    if (markers.has(key)) return key
    const found = hasMarker(value[key], markers)
    if (found) return found
  }
  return null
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

/** A trace value (`ser` markers) as a driver value (`codec.ts` markers), ids mapped by `id`. */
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
    if (key === '$bytes' && typeof inner === 'string')
      return { $bytes: [...toUint8Array(inner)] }
    if (key === '$node' && typeof inner === 'string') return id(inner)
    if (key === '$map' || key === '$set') return { [key]: toDriver(inner, id) }
  }
  const out: Record<string, TraceValue> = {}
  for (const key of keys) out[id(key)] = toDriver(value[key], id)
  return out
}

/** A decoded JS value with every string `id` maps replaced. */
function remapValue(value: unknown, id: (s: string) => string): unknown {
  if (typeof value === 'string') return id(value)
  if (Array.isArray(value)) return value.map((item) => remapValue(item, id))
  if (value instanceof Map)
    return new Map([...value].map(([k, v]) => [remapValue(k, id), remapValue(v, id)]))
  if (value instanceof Set) return new Set([...value].map((item) => remapValue(item, id)))
  if (value instanceof Uint8Array || !isRecord(value)) return value
  const out: Record<string, unknown> = {}
  for (const key of Object.keys(value)) out[id(key)] = remapValue(value[key], id)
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
      if (graph && typeof record.m === 'string' && typeof record.s === 'number') {
        graph.calls.push({
          s: record.s,
          p: typeof record.p === 'number' ? record.p : undefined,
          m: record.m,
          a: Array.isArray(record.a) ? record.a : [],
          r: record.r,
          e: typeof record.e === 'string' ? record.e : undefined
        })
      }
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

/** A serialized value with every object's keys sorted, so key order does not count. */
function sortedKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortedKeys)
  if (!isRecord(value)) return value
  const out: Record<string, unknown> = {}
  for (const key of Object.keys(value).sort()) out[key] = sortedKeys(value[key])
  return out
}

/** A node table as `snapshotHash` serializes it, keys sorted. */
function tableText(nodes: Iterable<[string, unknown]>): string {
  resetBudget()
  return JSON.stringify(sortedKeys(ser([...nodes], null, [], false)))
}

/**
 * Reruns the calls on a graph minting the recorded ids; the replayed graph's node table
 * (`tableText`) when everything matches the trace, else null.
 */
function replaysIdentically(graph: Graph, calls: Call[], minted: string[]): string | null {
  let next = 0
  const sceneGraph = new SceneGraph(() => minted[next++] ?? `overrun:${next}`)
  const kids = childrenOf(calls)
  let same = true
  const nodeArg = (value: TraceValue): unknown => {
    if (isRecord(value) && typeof value.$node === 'string') return sceneGraph.getNode(value.$node)
    return decodeTrace(value)
  }
  const runList = (list: Call[] | undefined) => {
    for (const call of list ?? []) {
      let result: unknown
      let error: string | undefined
      try {
        const args = call.a.map((arg) =>
          isRecord(arg) && arg.$scope === 1 ? () => runList(kids.get(call.s)) : nodeArg(arg)
        )
        const method: unknown = Reflect.get(sceneGraph, call.m)
        if (typeof method !== 'function') throw new Error(`no method ${call.m}`)
        result = Reflect.apply(method, sceneGraph, args)
      } catch (caught) {
        error = caught instanceof Error ? caught.message : String(caught)
      }
      if ((error === undefined) !== (call.e === undefined)) same = false
      if (error !== undefined) {
        if (error !== call.e) same = false
        if (call.p !== undefined) throw new Error(error)
        continue
      }
      resetBudget()
      if (JSON.stringify(ser(result, sceneGraph, [], false)) !== JSON.stringify(call.r)) same = false
    }
  }
  try {
    runList(kids.get(undefined))
  } catch {
    same = false
  }
  if (next > minted.length) same = false
  return same && snapshotHash(sceneGraph) === graph.end?.hash ? tableText(sceneGraph.nodes) : null
}

/** A trace value as the JS value it stands for. */
function decodeTrace(value: TraceValue): unknown {
  return decode(toDriver(value, (s) => s))
}

interface Converted {
  script: TraceValue[]
  /** Expected driver results in completion order, or null where the trace cannot say. */
  expected: Array<{ ok: TraceValue } | { error: string } | null>
}

function convert(calls: Call[], id: (s: string) => string, quoted: (s: string) => string) {
  const kids = childrenOf(calls)
  const expected: Converted['expected'] = []
  const build = (call: Call): TraceValue => {
    const params = PARAMS[call.m]
    const op: Record<string, TraceValue> = { op: call.m }
    call.a.forEach((arg, i) => {
      const name = params[i]
      if (name === '$scope') return
      if (call.m === 'willChangeNode') {
        op.id = isRecord(arg) && typeof arg.$node === 'string' ? id(arg.$node) : NO_NODE
        return
      }
      if (isUndefinedMarker(arg)) return
      op[name] = toDriver(arg, id)
    })
    if (params.includes('$scope')) op.ops = (kids.get(call.s) ?? []).map(build)
    if (call.m === 'restoreNodeProperties' && op.absent === undefined) op.absent = []
    expected.push(expectedResult(call, id, quoted))
    return op
  }
  const script = (kids.get(undefined) ?? []).map(build)
  return { script, expected }
}

function expectedResult(
  call: Call,
  id: (s: string) => string,
  quoted: (s: string) => string
): { ok: TraceValue } | { error: string } | null {
  if (call.e !== undefined) return { error: quoted(call.e) }
  const r = call.r
  // An iterator, or a result the trace cut short.
  if (call.m === 'getAllNodes' || hasMarker(r, new Set(['$trunc', '$iter']))) return null
  if (NODE_RESULT.has(call.m)) {
    if (isRecord(r) && typeof r.id === 'string') return { ok: id(r.id) }
    return { ok: toDriver(r, id) }
  }
  if (NODE_LIST_RESULT.has(call.m) && Array.isArray(r))
    return { ok: r.map((node) => (isRecord(node) ? id(String(node.id)) : node)) }
  if (call.m === 'flattenTree' && Array.isArray(r))
    return {
      ok: r.map((entry) =>
        isRecord(entry) && isRecord(entry.node)
          ? { id: id(String(entry.node.id)), depth: entry.depth }
          : entry
      )
    }
  return { ok: toDriver(r, id) }
}

function errorMessage(text: string): string {
  const at = text.indexOf(': ')
  return at === -1 ? text : text.slice(at + 2)
}

const counts = {
  graphs: 0,
  noEnd: 0,
  notFromConstructor: 0,
  functionArgument: 0,
  notS1: 0,
  noS4: 0,
  variables: 0,
  directTableWrites: 0,
  idsNotOneToOne: 0,
  notIdentical: 0,
  converted: 0,
  equal: 0,
  notEqualResults: 0,
  notEqualFinalState: 0,
  resultsCompared: 0,
  resultsNotComparable: 0
}
const notS1Methods = new Map<string, number>()
const notEqualFiles = new Map<string, number>()
const bump = (map: Map<string, number>, key: string) => map.set(key, (map.get(key) ?? 0) + 1)

const [dir, outFile] = process.argv.slice(2)
if (!dir || !outFile) throw new Error('usage: convert-traces.ts <trace dir> <out.jsonl>')
const lines: string[] = []
for (const name of readdirSync(dir).filter((f) => f.endsWith('.jsonl')).sort()) {
  for (const graph of await readGraphs(join(dir, name))) {
    counts.graphs++
    const end = graph.end
    if (!end) {
      counts.noEnd++
      continue
    }
    if (!graph.ctorSeen) {
      counts.notFromConstructor++
      continue
    }
    // The constructor's own `addPage` is the first traced call.
    const calls = graph.calls.filter((c) => !(c.s === 0 && c.m === 'addPage'))
    if (calls.some((c) => hasMarker(c.a, BAD_MARKERS))) {
      counts.functionArgument++
      continue
    }
    const foreign = calls.find((c) => !(c.m in PARAMS))
    if (foreign) {
      counts.notS1++
      bump(notS1Methods, foreign.m)
      continue
    }
    if (!calls.some((c) => S4_MEMBERS.has(c.m))) {
      counts.noS4++
      continue
    }
    if (end.vars !== 0) {
      counts.variables++
      continue
    }
    if (end.directWrites !== 0 || end.mapReplaced !== 0) {
      counts.directTableWrites++
      continue
    }
    const minted = Array.isArray(end.minted) ? end.minted.map(String) : []
    const forward = new Map(minted.map((m, i) => [m, `0:${i + 1}`]))
    const back = new Map([...forward].map(([m, t]) => [t, m]))
    const seen = new Set<string>()
    for (const call of calls) {
      strings(call.a, seen)
      strings(call.r, seen)
      if (call.e) seen.add(call.e)
    }
    const collides = [...seen].some((s) => !forward.has(s) && back.has(s))
    if (forward.size !== minted.length || collides) {
      counts.idsNotOneToOne++
      continue
    }
    const replayed = replaysIdentically(graph, calls, minted)
    if (replayed === null) {
      counts.notIdentical++
      continue
    }
    const id = (s: string) => forward.get(s) ?? s
    // Ids inside error messages, quoted or not.
    const quoted = (s: string) => s.replace(/[^\s"()]+/g, (token) => id(token))
    const { script, expected } = convert(calls, id, quoted)
    counts.converted++
    lines.push(JSON.stringify({ file: graph.file, graph: graph.id, script }))

    const output: unknown = JSON.parse(runInstancesScript(JSON.stringify(script)))
    const results = isRecord(output) && Array.isArray(output.results) ? output.results : []
    for (const want of expected) {
      if (want === null) counts.resultsNotComparable++
      else counts.resultsCompared++
    }
    const resultsEqual =
      results.length === expected.length &&
      expected.every((want, i) => {
        const got: unknown = results[i]
        if (want === null) return true
        if ('error' in want)
          return isRecord(got) && typeof got.error === 'string' && errorMessage(got.error) === want.error
        return isRecord(got) && JSON.stringify(got.ok) === JSON.stringify(want.ok)
      })
    const nodes = isRecord(output) && Array.isArray(output.nodes) ? output.nodes : []
    const table = new Map<string, unknown>()
    for (const node of nodes) {
      const value = remapValue(decode(node), (s) => back.get(s) ?? s)
      if (isRecord(value) && typeof value.id === 'string') table.set(value.id, value)
    }
    // The driver's nodes are canonical (keys sorted), so both tables are compared keys sorted.
    const stateEqual = tableText(table) === replayed
    if (resultsEqual && stateEqual) counts.equal++
    else {
      if (!resultsEqual) counts.notEqualResults++
      if (process.env.DEBUG)
        expected.forEach((want, i) => {
          if (want !== null && JSON.stringify(want) !== JSON.stringify(results[i]))
            console.error(graph.file, i, JSON.stringify(want).slice(0, 300), JSON.stringify(results[i]).slice(0, 300))
        })
      if (!stateEqual) counts.notEqualFinalState++
      bump(notEqualFiles, graph.file)
    }
  }
}
writeFileSync(outFile, lines.length ? `${lines.join('\n')}\n` : '')
console.log(JSON.stringify({ counts, notS1Methods: [...notS1Methods], notEqualFiles: [...notEqualFiles] }))
