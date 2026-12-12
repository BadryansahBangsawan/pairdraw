/**
 * The body of the parity driver root for slice E11 (`MAP.md` row 2.1): the RPC commands
 * (`packages/core/src/rpc/`), the resource cache (`cache/resource.ts`), and the assembled editor:
 * one script runs every slice's operations (E1-E10) on one headless `createEditor`, so a long
 * mixed script proves the slices together. `../e11.ts` pins the id minter and loads this file.
 * The Rust counterpart is `rust/core-editor-e11-rs` on `rust/shared/core-editor` (`src/e11/`).
 *
 * The slice drivers keep their operations private, so each one's chained `ExtraOps` is taken
 * from its own runner once (`captureSlices`): the runner runs a one-op script whose op hands the
 * run's `extraOps` over. The chains are tried in slice order, E2 to E9, after this file's own
 * operations; each chain starts with E1's operations and ends with S4/S6/S3's, so where two
 * slices name the same op (`editorUpdateNode`: E2, E6; `figCompression`: E3, E9) the earlier
 * slice's runs. E10's tool operations are this file's own (copied from `e10.ts`), as `toolRun`
 * is awaited outside the chain. One counter stands in for `crypto.getRandomValues` and one for
 * `crypto.randomUUID` across the whole script.
 *
 * Fonts: the headless Rust editor sizes text by the glyph-width estimate and loads no faces
 * (measuring with a face is the renderer's, milestone 3). The faces `font-status` or a tool's
 * `loadFonts` load are forgotten after the op (`dropLoadedFonts`), and the editor's face
 * listeners are detached while the op runs (`detachFaceListeners`).
 *
 * E11 operations:
 * - `rpc` (`command`, optional `args`: an object): `executeRPCCommand(graph, command, args)`, as
 *   the app's RPC handler calls it, awaited only when it returns a promise (`font-status`,
 *   `query`, `tokens`), so the microtasks queued so far run where a host's await lets them. `args`
 *   keeps only the keys the commands read, each checked by type (`RPC_TEXT`, `RPC_NUMBERS`,
 *   `RPC_FLAGS`).
 * - Resource cache (`ResourceCache<string, {value, weight}>`, one per script): `cacheCreate`
 *   (optional `maxEntries`, `maxWeight`, `weighted`: the entry's own `weight` is its weight,
 *   `failDispose`: keys whose disposal throws), `cacheSet` (`key`, `value`, optional `weight`),
 *   `cacheGet`, `cachePeek`, `cacheHas`, `cacheDelete` (`key`), `cacheDeleteWhere` (`keys`),
 *   `cacheClear`, `cacheSetMaxWeight` (`maxWeight`), `cacheState` (size, weight, maxBytes,
 *   entries in iteration order), `cacheLog` (the disposals since the last call).
 * - `phaseTimer` (`steps`): a `PhaseTimer` session (`phaseTimerOp`), compared by structure.
 * - `e11State`: the whole editor at this point: every node, `editorState`, `editorView` and
 *   `variablesState`.
 * - `toolsCreate`, `toolRun`, `toolTable`, `toolSchema`, `toolEvents`: as `e10.ts`.
 */
import { createHash } from 'node:crypto'

import * as v from 'valibot'

import { ResourceCache } from '../../../../packages/core/src/cache/resource.ts'
import { FigmaAPI } from '../../../../packages/core/src/figma-api/index.ts'
import { FrameStats } from '../../../../packages/core/src/profiler/frame/stats.ts'
import type { GPUTimer } from '../../../../packages/core/src/profiler/gpu-timer.ts'
import {
  createCaptureSession,
  createFrameCapture,
  type CaptureSession
} from '../../../../packages/core/src/profiler/capture-session.ts'
import { PhaseTimer } from '../../../../packages/core/src/profiler/phase-timer.ts'
import { registerReaderSession } from '../../../../packages/core/src/kiwi/fig/session/document-state.ts'
import { executeRPCCommand } from '../../../../packages/core/src/rpc/index.ts'
import { fontManager } from '../../../../packages/core/src/text/font/manager.ts'
import { ALL_TOOLS } from '../../../../packages/core/src/tools/registry/index.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { encode, isRecord } from '../../scene-graph/core/codec.ts'
import {
  encodeNode,
  type ExtraOps,
  InvalidOpError,
  num,
  type Op,
  optionalBool,
  optionalNum,
  optionalText,
  text,
  textList
} from '../../scene-graph/core.ts'
import { runEditorE2Script } from '../e2.ts'
import { runEditorE3Script } from '../e3.ts'
import { runEditorE4Script } from '../e4.ts'
import { runEditorE5Script } from '../e5.ts'
import { runEditorE6Script } from '../e6.ts'
import { runEditorE7Script } from '../e7.ts'
import { runEditorE8Script } from '../e8.ts'
import { runEditorE9Script } from '../e9.ts'
import { pendingWrites, settleFigWrites } from '../e9/fig-write.ts'
import { pendingHtml, settleHtml } from '../e9/html.ts'
import { editorOf, runEditorScriptWith } from '../editor/ops.ts'
import type { ArrangeLayersOptions } from '../../../packages/core/src/layout/arrange/layers.ts'

fontManager.setOnlineFontProviders({})
fontManager.setWebFontFetch(null)

/** The font manager's records of the faces it has loaded. */
const LOADED_FONT_RECORDS = [
  'loadedFamilies',
  'loadedFamilyNames',
  'loadedFamilySources',
  'unavailableFaces',
  'supplementalFamilyData',
  'fileFamilies',
  'replacedFamilies',
  'replacedFileData',
  'remoteCoverage'
]

/**
 * Forgets the faces `font-status` and a tool's `loadFonts` loaded. The headless Rust editor sizes
 * text by the glyph-width estimate (`layout/text-measurement.ts`); measuring with a loaded face
 * is the renderer's (milestone 3). Without this, a face one op loads would size the text of every
 * later op, and of every later script in the process.
 */
/**
 * Detaches the font manager's face listeners until the returned function puts them back: the
 * editor's reaction to a face loading (`create.ts:128`, relaying out substituted text and
 * `font:loaded`) belongs with the renderer's text engine, and the headless Rust editor loads no
 * faces.
 */
function detachFaceListeners(): () => void {
  const listeners = ['faceListeners', 'unblockListeners'].map((name) => {
    const record: unknown = Reflect.get(fontManager, name)
    if (!(record instanceof Set)) throw new Error(`fontManager.${name} is not a Set`)
    const saved = [...record]
    record.clear()
    return { record, saved }
  })
  return () => {
    for (const { record, saved } of listeners) for (const listener of saved) record.add(listener)
  }
}

function dropLoadedFonts(): void {
  for (const name of LOADED_FONT_RECORDS) {
    const record: unknown = Reflect.get(fontManager, name)
    if (record instanceof Map || record instanceof Set) record.clear()
  }
}

interface GrabbedRun {
  graph: SceneGraph
  results: string[]
  runOne(op: unknown, rethrow: boolean): void
  output(): string
}

interface ArrangeOp {
  op: 'editorArrangeNodes'
  ids: string[]
  options: ArrangeLayersOptions
}

// ── the slice chains ──

const CAPTURE = '__e11capture'
let slices: ExtraOps[] | null = null

/** Each slice runner's chained `ExtraOps`, in slice order. */
async function captureSlices(): Promise<ExtraOps[]> {
  if (slices) return slices
  let proto: { runOne: (this: unknown, op: unknown, rethrow: boolean) => void } | null = null
  runEditorScriptWith('[{"op":"__grab"}]', (name, _op, run) => {
    if (name === '__grab') proto = Object.getPrototypeOf(run)
    return 'null'
  })
  if (!proto) throw new Error('no script run')
  const runs: { runOne: (this: unknown, op: unknown, rethrow: boolean) => void } = proto
  const original = runs.runOne
  let captured: ExtraOps | null = null
  runs.runOne = function (this: unknown, op: unknown, rethrow: boolean) {
    if (isRecord(op) && op.op === CAPTURE) {
      captured = Reflect.get(this as object, 'extraOps') as ExtraOps
      return
    }
    original.call(this, op, rethrow)
  }
  const found: ExtraOps[] = []
  const script = `[{"op":"${CAPTURE}"}]`
  const take = () => {
    if (!captured) throw new Error('slice chain not captured')
    found.push(captured)
    captured = null
  }
  try {
    for (const runner of [
      runEditorE2Script,
      runEditorE3Script,
      runEditorE4Script,
      runEditorE5Script,
      runEditorE6Script,
      runEditorE7Script,
      runEditorE8Script
    ]) {
      runner(script)
      take()
    }
    await runEditorE9Script(script)
    take()
  } finally {
    runs.runOne = original
  }
  slices = found
  return found
}

// ── values out ──

function compareUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

/** A result as data: object keys sorted, as the E8 and E10 drivers write their results. */
function encodeResult(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map((item) => encodeResult(item)).join(',')}]`
  if (value instanceof Uint8Array || value instanceof Map || value instanceof Set)
    return encode(value)
  if (typeof value === 'object' && value !== null) {
    const keys = Object.keys(value).sort(compareUnits)
    const fields = keys.map(
      (key) => `${JSON.stringify(key)}:${encodeResult(Reflect.get(value, key))}`
    )
    return `{${fields.join(',')}}`
  }
  return encode(value)
}

// ── rpc ──

const RPC_TEXT = [
  'page',
  'page_id',
  'name',
  'type',
  'selector',
  'id',
  'collection',
  'format',
  'scope',
  'category',
  'severity'
] as const
const RPC_NUMBERS = [
  'depth',
  'limit',
  'threshold',
  'minSize',
  'minCount',
  'min_area',
  'min_ratio'
] as const
const RPC_FLAGS = ['similar', 'include_hidden', 'include_locked', 'include_absolute'] as const

/** The command's arguments: the app passes `args ?? {}`; each known key keeps its type. */
function rpcArgs(op: Op): Record<string, unknown> {
  const given = op.args
  if (given === undefined || given === null) return {}
  if (!isRecord(given)) throw new InvalidOpError('"args" must be an object')
  const args: Record<string, unknown> = {}
  for (const key of RPC_TEXT) {
    const value = optionalText(given, key)
    if (value !== undefined) args[key] = value
  }
  for (const key of RPC_NUMBERS) {
    const value = optionalNum(given, key)
    if (value !== undefined) args[key] = value
  }
  for (const key of RPC_FLAGS) {
    const value = optionalBool(given, key)
    if (value !== undefined) args[key] = value
  }
  return args
}

function rpc(run: GrabbedRun, op: Op): string | Promise<string> {
  const command = text(op, 'command')
  const args = rpcArgs(op)
  const out = executeRPCCommand(run.graph, command, args)
  // Only the async commands are awaited, so the microtasks queued so far run where a host's
  // await would let them and nowhere else.
  return out instanceof Promise ? out.then(encodeResult) : encodeResult(out)
}

// ── resource cache ──

interface Entry {
  value: string
  weight: number
}

interface CacheRun {
  cache: ResourceCache<string, Entry>
  log: unknown[][]
}

const caches = new WeakMap<SceneGraph, CacheRun>()

function cacheOf(graph: SceneGraph): CacheRun {
  const found = caches.get(graph)
  if (!found) throw new InvalidOpError('no cache')
  return found
}

/**
 * `phaseTimer` (`steps`: `enable`, `disable`, `clear`, `begin:<phase>`, `end:<phase>`): a fresh
 * `PhaseTimer` runs the steps; the result is its phases in the order they were first timed and
 * the `performance.measure` entries it made (name, data type, track, track group, color). The
 * durations are left out: they read the clock.
 */
function phaseTimerOp(op: Op): string {
  const steps = textList(op, 'steps')
  const timer = new PhaseTimer()
  const measures: unknown[][] = []
  const measure = performance.measure
  performance.measure = ((measureName: string, options?: PerformanceMeasureOptions) => {
    const devtools: unknown = Reflect.get(Reflect.get(options ?? {}, 'detail') ?? {}, 'devtools')
    const field = (key: string) => (isRecord(devtools) ? devtools[key] : undefined)
    measures.push([
      measureName,
      field('dataType'),
      field('track'),
      field('trackGroup'),
      field('color')
    ])
    return undefined as unknown as PerformanceMeasure
  }) as typeof performance.measure
  try {
    for (const step of steps) {
      const at = step.indexOf(':')
      const action = at === -1 ? step : step.slice(0, at)
      const phase = at === -1 ? '' : step.slice(at + 1)
      if (action === 'enable') timer.enabled = true
      else if (action === 'disable') timer.enabled = false
      else if (action === 'clear') timer.clearPhases()
      else if (action === 'begin') timer.beginPhase(phase)
      else if (action === 'end') timer.endPhase(phase)
      else throw new InvalidOpError(`unknown phase step ${JSON.stringify(step)}`)
    }
  } finally {
    performance.measure = measure
  }
  return encodeResult({ phases: [...timer.averages.keys()], measures })
}

function cacheOps(name: string, op: Op, graph: SceneGraph): string | undefined {
  switch (name) {
    case 'cacheCreate': {
      if (caches.has(graph)) throw new InvalidOpError('cache already exists')
      const maxEntries = optionalNum(op, 'maxEntries')
      const maxWeight = optionalNum(op, 'maxWeight')
      const weighted = optionalBool(op, 'weighted') ?? false
      const failing = textList(op, 'failDispose')
      const log: unknown[][] = []
      const cache = new ResourceCache<string, Entry>({
        maxEntries,
        maxWeight,
        weight: weighted ? (entry) => entry.weight : undefined,
        dispose: (entry, key, reason) => {
          log.push([key, entry.value, reason])
          if (failing.includes(key)) throw new Error(`dispose failed: ${key}`)
        }
      })
      caches.set(graph, { cache, log })
      return encode(undefined)
    }
    case 'cacheSet': {
      const { cache } = cacheOf(graph)
      const key = text(op, 'key')
      const entry = { value: text(op, 'value'), weight: optionalNum(op, 'weight') ?? 1 }
      return encode(cache.set(key, entry))
    }
    case 'cacheGet':
      return encode(cacheOf(graph).cache.get(text(op, 'key'))?.value)
    case 'cachePeek':
      return encode(cacheOf(graph).cache.peek(text(op, 'key'))?.value)
    case 'cacheHas':
      return encode(cacheOf(graph).cache.has(text(op, 'key')))
    case 'cacheDelete':
      return encode(cacheOf(graph).cache.delete(text(op, 'key')))
    case 'cacheDeleteWhere': {
      const { cache } = cacheOf(graph)
      const keys = textList(op, 'keys')
      cache.deleteWhere((_entry, key) => keys.includes(key))
      return encode(undefined)
    }
    case 'cacheClear':
      cacheOf(graph).cache.clear()
      return encode(undefined)
    case 'cacheSetMaxWeight': {
      const { cache } = cacheOf(graph)
      cache.setMaxWeight(num(op, 'maxWeight'))
      return encode(undefined)
    }
    case 'cacheState': {
      const { cache } = cacheOf(graph)
      return encode({
        size: cache.size,
        weight: cache.weight,
        maxBytes: cache.maxBytes,
        entries: [...cache.entries()].map(([key, entry]) => [key, entry.value]),
        values: [...cache.values()].map((entry) => entry.value)
      })
    }
    case 'cacheLog':
      return encode(cacheOf(graph).log.splice(0))
    default:
      return undefined
  }
}

// ── tools (as e10.ts) ──

interface ToolsRun {
  api: FigmaAPI
  log: unknown[][]
}

const hosts = new WeakMap<SceneGraph, ToolsRun>()

function hostOf(graph: SceneGraph): ToolsRun {
  const found = hosts.get(graph)
  if (!found) throw new InvalidOpError('no figma api')
  return found
}

function isViewport(value: unknown): value is { center: { x: number; y: number }; zoom: number } {
  if (!isRecord(value) || typeof value.zoom !== 'number') return false
  const center = value.center
  return isRecord(center) && typeof center.x === 'number' && typeof center.y === 'number'
}

type Parts = {
  readonly type?: string
  readonly entries?: Record<string, unknown>
  readonly item?: unknown
  readonly wrapped?: unknown
  readonly options?: readonly unknown[]
  readonly pipe?: readonly unknown[]
  readonly expects?: string
  readonly message?: unknown
  readonly requirement?: unknown
  readonly description?: string
}

function parts(schema: unknown): Parts {
  return typeof schema === 'object' && schema !== null ? schema : {}
}

function describeSchema(schema: unknown): unknown {
  const s = parts(schema)
  const out: Record<string, unknown> = { type: s.type, expects: s.expects }
  if (s.entries)
    out.entries = Object.fromEntries(
      Object.entries(s.entries).map(([key, value]) => [key, describeSchema(value)])
    )
  if (s.item) out.item = describeSchema(s.item)
  if (s.wrapped) out.wrapped = describeSchema(s.wrapped)
  if (s.options)
    out.options = s.options.map((option) =>
      typeof option === 'object' && option !== null ? describeSchema(option) : option
    )
  if (s.pipe) out.pipe = s.pipe.slice(1).map(describeStep)
  return out
}

function describeStep(step: unknown): unknown {
  const p = parts(step) as Parts & { kind?: string }
  if (p.kind === 'schema') return { ...(describeSchema(step) as object), kind: 'schema' }
  if (p.type === 'description') return { type: 'description', description: p.description }
  const out: Record<string, unknown> = { type: p.type, kind: p.kind }
  if (typeof p.requirement === 'number' || typeof p.requirement === 'string')
    out.requirement = p.requirement
  else if (p.requirement instanceof RegExp) out.requirement = p.requirement.source
  return out
}

function toolNamed(name: string) {
  const tool = ALL_TOOLS.find((candidate) => candidate.name === name)
  if (!tool) throw new InvalidOpError(`unknown tool "${name}"`)
  return tool
}

function toolOps(name: string, op: Op, graph: SceneGraph): string | undefined {
  switch (name) {
    case 'toolsCreate': {
      editorOf(graph)
      if (hosts.has(graph)) throw new InvalidOpError('figma api already exists')
      const pageId = optionalText(op, 'pageId')
      const selection = op.selection === undefined ? undefined : textList(op, 'selection')
      const viewport = op.viewport === undefined ? undefined : op.viewport
      if (viewport !== undefined && !isViewport(viewport))
        throw new InvalidOpError('"viewport" must be {center: {x, y}, zoom}')
      const log: unknown[][] = []
      const api = new FigmaAPI(graph, {
        pageId,
        selection,
        viewport,
        onPageChange: (id) => {
          log.push(['page', id])
        },
        onSelectionChange: (ids, page) => {
          log.push(['selection', [...ids], page])
        },
        onViewportChange: (next) => {
          log.push(['viewport', next])
        }
      })
      hosts.set(graph, { api, log })
      return encode(undefined)
    }
    case 'toolTable': {
      const names = op.names === undefined ? undefined : textList(op, 'names')
      const wanted = names ?? ALL_TOOLS.map((tool) => tool.name)
      return encodeResult(
        wanted.map((tool) => {
          const def = toolNamed(tool)
          return {
            name: def.name,
            description: def.description,
            execution: def.execution,
            exposure: def.exposure,
            capabilities: def.capabilities,
            availability: def.availability,
            mutates: def.mutates,
            content: def.content
          }
        })
      )
    }
    case 'toolSchema':
      return encodeResult(describeSchema(toolNamed(text(op, 'name')).input))
    case 'toolEvents':
      return encodeResult(hostOf(graph).log.splice(0))
    default:
      return undefined
  }
}

async function toolRun(run: GrabbedRun, op: Op): Promise<string> {
  const { api } = hostOf(run.graph)
  const tool = toolNamed(text(op, 'name'))
  const args = op.args === undefined ? {} : op.args
  await tool.loadFonts(api, args as Record<string, unknown>)
  return encodeResult(await tool.execute(api, args as Record<string, unknown>))
}

// ── capture session (`profiler/frame/capture.ts`, `profiler/capture-session.ts`) ──

let capture: CaptureSession | null = null

/** Runs `run` with `performance.now()` reading `now`, as the ops' fake clock. */
function withClock<T>(now: number, run: () => T): T {
  const original = Object.getOwnPropertyDescriptor(performance, 'now')
  Object.defineProperty(performance, 'now', {
    value: () => now,
    configurable: true,
    writable: true
  })
  try {
    return run()
  } finally {
    if (original) Object.defineProperty(performance, 'now', original)
    else Reflect.deleteProperty(performance, 'now')
  }
}

function captureOf(): CaptureSession {
  if (!capture) throw new InvalidOpError('captureReset first')
  return capture
}

/** The capture-session ops: a stack the driver clocks by hand, and a whole frame's capture. */
function captureOp(name: string, op: Op, graph: SceneGraph): string | undefined {
  switch (name) {
    case 'captureReset':
      capture = createCaptureSession(num(op, 'frameStart'))
      return 'null'
    case 'captureBegin':
      withClock(num(op, 'now'), () =>
        captureOf().stack.begin(
          text(op, 'nodeId'),
          text(op, 'name'),
          text(op, 'type'),
          optionalBool(op, 'culled') ?? false
        )
      )
      return 'null'
    case 'captureEnd':
      withClock(num(op, 'now'), () => captureOf().stack.end(num(op, 'drawCalls')))
      return 'null'
    case 'captureState':
      return encodeResult(captureOf().stack.getRootProfiles())
    case 'frameCapture': {
      const now = num(op, 'now')
      const values = op.stats
      if (!isRecord(values)) throw new InvalidOpError('"stats" must be an object')
      const number = (key: string) => {
        const value = values[key]
        if (typeof value !== 'number') throw new InvalidOpError(`"stats.${key}" must be a number`)
        return value
      }
      const stats = new FrameStats()
      stats.cpuTime = number('cpuTime')
      stats.totalNodes = number('totalNodes')
      stats.culledNodes = number('culledNodes')
      stats.drawCalls = number('drawCalls')
      stats.scenePictureCacheHit = values.scenePictureCacheHit === true
      stats.scenePictureMode =
        typeof values.scenePictureMode === 'string'
          ? (values.scenePictureMode as FrameStats['scenePictureMode'])
          : 'none'
      stats.scenePictureMissReason =
        typeof values.scenePictureMissReason === 'string' ? values.scenePictureMissReason : ''
      stats.scenePictureDrawTime = number('scenePictureDrawTime')
      stats.scenePictureRecordTime = number('scenePictureRecordTime')
      stats.flushTime = number('flushTime')
      const gpuTimer = { lastGpuTimeMs: num(op, 'gpuTimeMs') } as unknown as GPUTimer
      return encodeResult(createFrameCapture(captureOf(), stats, gpuTimer, () => now))
    }
    case 'readerSession': {
      // `registerReaderSession(bytes, session, diagnostics)`: the graph keeps only the
      // diagnostics here, which is all `info` reads.
      const diagnostics = op.diagnostics ?? []
      if (!Array.isArray(diagnostics)) throw new InvalidOpError('"diagnostics" must be a list')
      registerReaderSession(
        new ArrayBuffer(0),
        { graph } as unknown as Parameters<typeof registerReaderSession>[1],
        diagnostics
      )
      return 'null'
    }
    default:
      return undefined
  }
}

// ── the assembled run ──
// ── the assembled run ──

function chained(chains: ExtraOps[]): ExtraOps {
  const all: ExtraOps = (name, op, run) => {
    if (name === 'e11State') return e11State(all, op, run)
    if (name === 'phaseTimer') return phaseTimerOp(op)
    const capture = captureOp(name, op, run.graph)
    if (capture !== undefined) return capture
    const own = cacheOps(name, op, run.graph) ?? toolOps(name, op, run.graph)
    if (own !== undefined) return own
    for (const chain of chains) {
      const result = chain(name, op, run)
      if (result !== undefined) return result
    }
    return undefined
  }
  return all
}

/**
 * The whole editor: every node, the editor's state and view, and the variables; as the first 16
 * hex digits of that text's SHA-256 and the node count unless `full` is set.
 */
function e11State(all: ExtraOps, op: Op, run: Parameters<ExtraOps>[2]): string {
  const full = optionalBool(op, 'full') ?? false
  const read = (name: string) => {
    const result = all(name, { op: name }, run)
    if (result === undefined) throw new InvalidOpError(`no ${name}`)
    return result
  }
  const editor = read('editorState')
  const view = read('editorView')
  const variables = read('variablesState')
  const nodes = [...run.graph.nodes.values()].map(encodeNode)
  const text = `{"nodes":[${nodes.join(',')}],"editor":${editor},"view":${view},"variables":${variables}}`
  if (full) return text
  const hash = createHash('sha256').update(text).digest('hex').slice(0, 16)
  return `{"hash":"${hash}","nodes":${nodes.length}}`
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

function countedBytes(): <A extends ArrayBufferView>(array: A) => A {
  let count = 0
  return <A extends ArrayBufferView>(array: A): A => {
    count += 1
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    bytes.fill(0)
    for (let i = 0, rest = count; i < bytes.length && rest > 0; i++, rest = Math.floor(rest / 256))
      bytes[bytes.length - 1 - i] = rest % 256
    return array
  }
}

function countedUuids(): () => `${string}-${string}-${string}-${string}-${string}` {
  let count = 0
  return () => {
    count += 1
    return `00000000-0000-4000-8000-${String(count).padStart(12, '0')}`
  }
}

async function withCounters<T>(run: () => Promise<T>): Promise<T> {
  const bytes = Object.getOwnPropertyDescriptor(globalThis.crypto, 'getRandomValues')
  const uuids = Object.getOwnPropertyDescriptor(globalThis.crypto, 'randomUUID')
  const stub = (key: string, value: unknown) =>
    Object.defineProperty(globalThis.crypto, key, { value, configurable: true, writable: true })
  stub('getRandomValues', countedBytes())
  stub('randomUUID', countedUuids())
  try {
    return await run()
  } finally {
    for (const [key, original] of [
      ['getRandomValues', bytes],
      ['randomUUID', uuids]
    ] as const) {
      if (original) Object.defineProperty(globalThis.crypto, key, original)
      else Reflect.deleteProperty(globalThis.crypto, key)
    }
  }
}

/** Runs `script` with every slice's operations and E11's on one fresh graph and editor. */
export async function runEditorE11Script(script: string): Promise<string> {
  const chains = await captureSlices()
  // E9's per-script reset (ids, `.fig` files) and E5's (pen session), as their runners do.
  await runEditorE9Script('[]')
  runEditorE5Script('[]')
  capture = null
  pendingWrites.length = 0
  pendingHtml.length = 0
  return withCounters(() => runScript(script, chains))
}

async function runScript(script: string, chains: ExtraOps[]): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  const all = chained(chains)
  let grabbed: GrabbedRun | null = null
  runEditorScriptWith('[{"op":"__grab"}]', (name, op, run) => {
    if (name === '__grab' && grabbed === null) {
      grabbed = run as unknown as GrabbedRun
      return 'null'
    }
    return all(name, op, run)
  })
  if (!grabbed) return '{"error":"failed to initialize script run"}'
  const run: GrabbedRun = grabbed
  run.results.splice(0)
  dropLoadedFonts()
  try {
    for (const item of parsed.output) {
      if (isRecord(item) && item.op === 'editorArrangeNodes') {
        // `arrangeNodes` awaits ELK before it records its step, as E5's runner does; the
        // assembled Rust driver runs the same op through E5's chain.
        const op = item as ArrangeOp
        try {
          const moved = await editorOf(run.graph).editor.arrangeNodes(op.ids, op.options)
          run.results.push(`{"ok":${encode(moved)}}`)
        } catch (error) {
          run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
        }
        continue
      }
      const awaited = isRecord(item) && (item.op === 'toolRun' || item.op === 'rpc')
      if (awaited) {
        const attach = detachFaceListeners()
        try {
          const pending = item.op === 'rpc' ? rpc(run, item) : toolRun(run, item)
          const out = pending instanceof Promise ? await pending : pending
          run.results.push(`{"ok":${out}}`)
        } catch (error) {
          run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
        } finally {
          attach()
        }
        dropLoadedFonts()
      } else run.runOne(item, false)
    }
    return settleHtml(await settleFigWrites(run.output()))
  } finally {
    runEditorScriptWith('[]')
  }
}
