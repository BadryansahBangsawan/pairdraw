/**
 * Parity driver root for slice E10 of the Rust Core engine (`MAP.md` row 2.1): the tool layer
 * (`packages/core/src/tools/`) on the script's graph, chained after every E1 operation
 * (`editor/ops.ts`). The Rust counterpart is `rust/core-editor-e10-rs` on `rust/shared/core-editor`
 * (`src/e10/`).
 *
 * A tool is one driver op: its name and JSON arguments in, its JSON result or its error out, on
 * the script's editor and the Figma API it runs on, exactly as a host calls `loadFonts` and then
 * `execute` (`registry/`). The tool bodies are often async, so the driver runs the script one op
 * at a time and awaits `toolRun`; every other op is the E1 chain's own.
 *
 * E10 operations:
 * - `toolsCreate` (optional `pageId`, `selection`: ids, `viewport`: `{center, zoom}`): the tool
 *   host's `new FigmaAPI(graph, options)`, with host callbacks that log page, selection and
 *   viewport changes. It needs the script's editor (`editorCreate` first), as the API runs beside it.
 * - `toolRun` (`name`, optional `args`: any JSON value): `tool.loadFonts`, then `tool.execute`.
 *   With `designMemory`: `refuse`/`warn`, the call's edit is judged by the document's memory as
 *   `runHeadlessTool` judges it: a refusal is put back and answers with its result, warnings ride
 *   in `design_memory`, and a call that throws is put back too. Without a memory the field does
 *   nothing, as the Rust guard runs the tool plainly.
 *   `InvalidOp: unknown tool "<name>"` when no tool has that name.
 * - `toolTable` (optional `names`: tool names): the registry's metadata for those tools (all by
 *   default), in registry order: name, description, execution, exposure, capabilities,
 *   availability, mutates, content.
 * - `toolSchema` (`name`): the tool's input schema as the Valibot object describes itself, type by
 *   type (`describeSchema`).
 * - `designMemorySet` (`memory`: object or null): `editor.setDesignMemory`, the memory the next
 *   guarded calls are judged by.
 * - `toolEvents`: the host callbacks' log since the last call, as `[kind, ...args]` lists.
 */
import * as v from 'valibot'

import {
  createDesignGuard,
  DesignMemoryRefusalError
} from '../../../../packages/core/src/design-memory/index.ts'
import {
  applyDocumentChange,
  recordDocumentChange
} from '../../../../packages/core/src/editor/history/document-change.ts'
import { FigmaAPI } from '../../../../packages/core/src/figma-api/index.ts'
import { ALL_TOOLS } from '../../../../packages/core/src/tools/registry/index.ts'
import type { ToolDef } from '../../../../packages/core/src/tools/schema.ts'
import {
  cachedDesignMemory,
  type DesignMemory
} from '../../../../packages/scene-graph/src/design-memory/index.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { encode } from '../../scene-graph/core/codec.ts'
import { InvalidOpError, optionalText, text, textList, type Op } from '../../scene-graph/core.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from '../editor/ops.ts'

interface ToolsRun {
  api: FigmaAPI
  /** The host callbacks' calls since the last `toolEvents`. */
  log: unknown[][]
}

/** One canned answer of `toolsCreate`'s `fetch`, as the image fetcher returns it. */
type FetchReply = {
  status?: number
  bytes?: number[]
  contentLength?: number
  error?: string
}

/** `toolsCreate`'s `fetch` table as a host `ImageFetch`: unknown URLs reject as a dead network. */
function fakeImageFetch(table: Record<string, unknown>) {
  return async (input: string): Promise<Response> => {
    const reply = table[input]
    if (!isRecord(reply)) throw new TypeError('fetch failed')
    const entry = reply as FetchReply
    if (entry.error !== undefined) throw new Error(entry.error)
    const headers: Record<string, string> = {}
    if (entry.contentLength !== undefined) headers['content-length'] = String(entry.contentLength)
    return new Response(Uint8Array.from(entry.bytes ?? []), {
      status: entry.status ?? 200,
      headers
    })
  }
}

/** The `fetch` table of `toolsCreate`, checked against what {@link fakeImageFetch} reads. */
function fetchTable(value: unknown): Record<string, unknown> {
  if (!isRecord(value)) throw new InvalidOpError('"fetch" must be an object')
  for (const [url, reply] of Object.entries(value)) {
    if (!isRecord(reply)) throw new InvalidOpError(`"fetch.${url}" must be an object`)
    const entry = reply as FetchReply
    if (entry.status !== undefined && typeof entry.status !== 'number')
      throw new InvalidOpError(`"fetch.${url}.status" must be a number`)
    if (
      entry.bytes !== undefined &&
      (!Array.isArray(entry.bytes) ||
        !entry.bytes.every((byte) => Number.isInteger(byte) && byte >= 0 && byte <= 255))
    )
      throw new InvalidOpError(`"fetch.${url}.bytes" must be a list of bytes`)
    if (entry.contentLength !== undefined && typeof entry.contentLength !== 'number')
      throw new InvalidOpError(`"fetch.${url}.contentLength" must be a number`)
    if (entry.error !== undefined && typeof entry.error !== 'string')
      throw new InvalidOpError(`"fetch.${url}.error" must be a string`)
  }
  return value
}

const hosts = new WeakMap<SceneGraph, ToolsRun>()

function hostOf(graph: SceneGraph): ToolsRun {
  const found = hosts.get(graph)
  if (!found) throw new InvalidOpError('no figma api')
  return found
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isViewport(value: unknown): value is { center: { x: number; y: number }; zoom: number } {
  if (!isRecord(value) || typeof value.zoom !== 'number') return false
  const center = value.center
  return isRecord(center) && typeof center.x === 'number' && typeof center.y === 'number'
}

function compareUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

/** A result as data: object keys sorted, as the E8 driver writes its results. */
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

/** A Valibot schema as data: what `tools/list` and the argument errors read from it. */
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

/** One step of a pipe: a schema, or an action with its requirement where it is data. */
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

const e10Ops: SliceOps = (name, op: Op, run) => {
  switch (name) {
    case 'toolsCreate': {
      editorOf(run.graph)
      if (hosts.has(run.graph)) throw new InvalidOpError('figma api already exists')
      const pageId = optionalText(op, 'pageId')
      const selection = op.selection === undefined ? undefined : textList(op, 'selection')
      const viewport = op.viewport === undefined ? undefined : op.viewport
      if (viewport !== undefined && !isViewport(viewport))
        throw new InvalidOpError('"viewport" must be {center: {x, y}, zoom}')
      const fetch =
        op.fetch === undefined ? undefined : fakeImageFetch(fetchTable(op.fetch))
      const log: unknown[][] = []
      const api = new FigmaAPI(run.graph, {
        pageId,
        selection,
        viewport,
        fetch,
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
      hosts.set(run.graph, { api, log })
      return encode(undefined)
    }
    case 'toolTable': {
      const names = op.names === undefined ? undefined : textList(op, 'names')
      const wanted = names ?? ALL_TOOLS.map((tool) => tool.name)
      const rows = wanted.map((tool) => {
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
      return encodeResult(rows)
    }
    case 'toolSchema':
      return encodeResult(describeSchema(toolNamed(text(op, 'name')).input))
    case 'toolEvents': {
      const host = hostOf(run.graph)
      return encodeResult(host.log.splice(0))
    }
    case 'designMemorySet': {
      const raw = op.memory === undefined ? null : op.memory
      if (raw !== null && (typeof raw !== 'object' || Array.isArray(raw)))
        throw new InvalidOpError('"memory" must be an object or null')
      editorOf(run.graph).editor.setDesignMemory(raw as DesignMemory | null)
      return encode(undefined)
    }
    default:
      return undefined
  }
}

interface GrabbedRun {
  graph: SceneGraph
  results: string[]
  runOne(op: unknown, rethrow: boolean): void
  output(): string
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

/** `toolRun`'s result: the tool's own answer, awaited, written as data. */
async function toolRun(run: GrabbedRun, op: unknown): Promise<string> {
  const o = isRecord(op) ? op : {}
  const { api } = hostOf(run.graph)
  const tool = toolNamed(text(o, 'name'))
  const args = o.args === undefined ? {} : o.args
  await tool.loadFonts(api, args as Record<string, unknown>)
  if (o.designMemory === undefined || !cachedDesignMemory(run.graph)) {
    const result = await tool.execute(api, args as Record<string, unknown>)
    return encodeResult(result)
  }
  const result = await guardedToolRun(run.graph, api, tool, args, o.designMemory)
  return encodeResult(result)
}

/**
 * The call under the document's design memory, as `runHeadlessTool` runs one: its edit is
 * recorded, a refused one is put back and answers with the refusal, and warnings ride in the
 * result. A call that throws is put back too, as the app's `rollbackOnThrow` does.
 */
async function guardedToolRun(
  graph: SceneGraph,
  api: FigmaAPI,
  tool: ToolDef,
  args: unknown,
  mode: unknown
): Promise<unknown> {
  const recorder = recordDocumentChange(graph, api.currentPageId)
  const guard = createDesignGuard(graph, {
    content: tool.content,
    args: args as Record<string, unknown>,
    mode: mode === 'warn' ? 'warn' : 'refuse'
  })
  let result: unknown
  try {
    result = await tool.execute(api, args as Record<string, unknown>)
  } catch (error) {
    applyDocumentChange(graph, recorder.finish(), 'before')
    throw error
  }
  const change = recorder.finish()
  const refusal = guard.verifyChange(change)
  if (refusal instanceof DesignMemoryRefusalError) {
    applyDocumentChange(graph, change, 'before')
    return refusal.toResult()
  }
  return guard.annotate(result)
}

/**
 * `crypto.getRandomValues` as a counter, as the E8 driver stubs it: the n-th call fills its bytes
 * with n, big endian, so the component property ids a tool mints (`combine_as_variants`) are
 * `prop:0000000000000001`, ... on both sides.
 */
async function withCountedRandomValues<T>(run: () => Promise<T>): Promise<T> {
  const original = Object.getOwnPropertyDescriptor(globalThis.crypto, 'getRandomValues')
  let count = 0
  const counted = <A extends ArrayBufferView>(array: A): A => {
    count += 1
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    bytes.fill(0)
    for (let i = 0, rest = count; i < bytes.length && rest > 0; i++, rest = Math.floor(rest / 256))
      bytes[bytes.length - 1 - i] = rest % 256
    return array
  }
  Object.defineProperty(globalThis.crypto, 'getRandomValues', {
    value: counted,
    configurable: true,
    writable: true
  })
  try {
    return await run()
  } finally {
    if (original) Object.defineProperty(globalThis.crypto, 'getRandomValues', original)
    else Reflect.deleteProperty(globalThis.crypto, 'getRandomValues')
  }
}

/**
 * Runs `script` with the E1 editor operations and the tool layer on a fresh graph. The ops run as
 * `runGraphScriptWith` runs them, except that `toolRun` is awaited.
 */
export function runEditorE10Script(script: string): Promise<string> {
  // The minter `generateId()` reads, restarted per script (`ids.ts`), as the E9 driver does.
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') Reflect.apply(reset, undefined, [0])
  return withFixedDate(() => withCountedRandomValues(() => runScript(script)))
}

/**
 * `new Date()` and `Date.now()` at a fixed instant for the script, as the random stub pins
 * randomness: a tool that records a sync time is deterministic, and Rust reads the same instant
 * from `RUST_ANYTHING_NOW_MS` (`iso_now`).
 */
function withFixedDate<T>(run: () => Promise<T>): Promise<T> {
  const Original = globalThis.Date
  class FixedDate extends Original {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(0)
      else super(...(args as []))
    }
    static now(): number {
      return 0
    }
  }
  Object.defineProperty(globalThis, 'Date', {
    value: FixedDate,
    configurable: true,
    writable: true
  })
  const previous = process.env.RUST_ANYTHING_NOW_MS
  process.env.RUST_ANYTHING_NOW_MS = '0'
  return run().finally(() => {
    Object.defineProperty(globalThis, 'Date', {
      value: Original,
      configurable: true,
      writable: true
    })
    if (previous === undefined) delete process.env.RUST_ANYTHING_NOW_MS
    else process.env.RUST_ANYTHING_NOW_MS = previous
  })
}

/** Appends `fn:trace`'s printed text as the script output's `"trace"`, as the Rust port does. */
function insertTrace(output: string, trace: string): string {
  const at = output.lastIndexOf('}')
  if (at < 0) return output
  return `${output.slice(0, at)},"trace":${JSON.stringify(trace)}${output.slice(at)}`
}

async function runScript(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  let grabbed: GrabbedRun | null = null
  runEditorScriptWith('[{"op":"__grab"}]', (name, op, run) => {
    if (name === '__grab') {
      grabbed = run as unknown as GrabbedRun
      return 'null'
    }
    return e10Ops(name, op, run)
  })
  if (!grabbed) return '{"error":"failed to initialize script run"}'
  const run: GrabbedRun = grabbed
  // The grab op's own result is not the script's.
  run.results.splice(0)
  // `fn:trace` prints through `console.log`; the driver collects that output into the script's
  // result instead of stdout, as the Rust port collects it from `Eval`.
  const originalLog = console.log
  let printed = ''
  console.log = (...args: unknown[]) => {
    printed += `${args.map((arg) => (typeof arg === 'string' ? arg : String(arg))).join(' ')}\n`
  }
  try {
    for (const item of parsed.output) {
      if (isRecord(item) && item.op === 'toolRun') {
        try {
          run.results.push(`{"ok":${await toolRun(run, item)}}`)
        } catch (error) {
          run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
        }
      } else run.runOne(item, false)
    }
    const output = run.output()
    return printed ? insertTrace(output, printed) : output
  } finally {
    console.log = originalLog
    // Disposes the editors the script made.
    runEditorScriptWith('[]')
  }
}
