import { spawn } from 'node:child_process'
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { dirname, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { fromUint8Array } from 'js-base64'

import {
  openHeadlessFigma,
  type HeadlessToolDocument
} from '../../../packages/cli/src/tool-data.ts'
import { createStdioRPCBridge } from '../../../packages/mcp/src/stdio/bridge.ts'
import { installRecordedWebFonts } from '../fonts-hermetic.ts'
import { dumpGraphState } from './dump.ts'
import { InMemoryJsonRpcClient } from './generate-manifest.ts'
import {
  CONSOLIDATED_TOOLS,
  InMemoryTransport,
  createConsolidatedServer,
  type RPCSender,
  type ShimRuntime
} from './shim.ts'

// ADR-043: the TS MCP server runs with the product's web-font providers on (Google and
// Fontsource), answered from the committed bodies in `rust/parity/fonts` so a recording never
// changes with what a CDN serves. Each transcript line is one fresh MCP server session (its own
// Node process): font state starts empty, opening the document resolves its fonts as
// `openHeadlessFigma` does, and the faces a call loads persist across the calls of that
// transcript but never leak into the next one.
installRecordedWebFonts()

async function loadHeadlessMcpDocument(filePath: string): Promise<HeadlessToolDocument> {
  // The TS MCP server's open: `loadDocument` (measureTextHeadlessly before a format that lays
  // out on read), populate, then `measureDocumentText` resolves the document's fonts.
  return openHeadlessFigma(filePath)
}

// Deterministic wall-clock & crypto at the source (so PDF CreationDate/ID, import_code
// SceneGraph UUIDs, and sync_tokens syncedAt/id are identical across runs).
const FIXED_EPOCH_MS = Date.parse('2026-12-11T00:00:00.000Z')
const RealDate = Date
class FixedDate extends RealDate {
  constructor(...args: unknown[]) {
    if (args.length === 0) super(FIXED_EPOCH_MS)
    else super(...(args as [string | number]))
  }
  static override now(): number {
    return FIXED_EPOCH_MS
  }
}
globalThis.Date = FixedDate as DateConstructor

let cryptoCounter = 0
let mathRandState = 0x12345678
function resetDeterministicCrypto(): void {
  cryptoCounter = 0
  mathRandState = 0x12345678
}
Math.random = () => {
  mathRandState = (mathRandState + 0x6d2b79f5) | 0
  let t = Math.imul(mathRandState ^ (mathRandState >>> 15), 1 | mathRandState)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
Object.defineProperty(globalThis.crypto, 'randomUUID', {
  configurable: true,
  value: () => {
    cryptoCounter += 1
    return `00000000-0000-4000-8000-${cryptoCounter.toString(16).padStart(12, '0')}`
  }
})
Object.defineProperty(globalThis.crypto, 'getRandomValues', {
  configurable: true,
  value: <T extends ArrayBufferView>(array: T): T => {
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    for (let i = 0; i < bytes.length; i++) {
      cryptoCounter = (cryptoCounter * 1664525 + 1013904223) >>> 0
      bytes[i] = (cryptoCounter >>> 16) & 0xff
    }
    return array
  }
})

const RESET_IDS_SYMBOL = Symbol.for('pairdraw.ids.reset')
const resetIds = (globalThis as Record<symbol, ((session?: number | string) => void) | undefined>)[
  RESET_IDS_SYMBOL
]

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..')
const FIXTURE_DIR = 'rust/parity/fixtures'
const FIXTURE_PEN = `${FIXTURE_DIR}/pencil_simple.pen`
const FIXTURE_PEN_VARS = `${FIXTURE_DIR}/pen-variables.pen`
const FIXTURE_FIG_CIRCLE = `${FIXTURE_DIR}/circle-text.fig`
const FIXTURE_FIG_DS = `${FIXTURE_DIR}/design-system.fig`
// `pencil_simple.pen` saved as a `.fig` with a design memory on the document node (font sizes
// 12 and 32 allowed, enforcing): the guard's refused and passed edits need a file that has one.
const FIXTURE_FIG_MEMORY = `${FIXTURE_DIR}/pencil-memory.fig`
// A `.fig` whose image paints carry adjustment filters, so the SVG and PDF exports bake them.
const FIXTURE_ADJUSTED_IMAGE = 'rust/app-cases/fixtures/adjusted-image.fig'
const FIXTURE_CSS_TOKENS = `${FIXTURE_DIR}/theme-shadcn-globals.css`

const TINY_PNG_BASE64 =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII='

const FIXED_SEED = 0x5eedcafe

// --- Seeded PRNG ---

interface Rng {
  next(): number
  int(min: number, max: number): number
  bool(p?: number): boolean
  pick<T>(items: readonly T[]): T
}

function createRng(seed: number): Rng {
  let state = seed >>> 0
  const next = () => {
    state = (state + 0x6d2b79f5) | 0
    let t = Math.imul(state ^ (state >>> 15), 1 | state)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  return {
    next,
    int: (min, max) => min + Math.floor(next() * (max - min + 1)),
    bool: (p = 0.5) => next() < p,
    pick: (items) => items[Math.floor(next() * items.length)]!
  }
}

// --- Fixture metadata ---

interface FixtureInfo {
  file: string
  frameIds: string[]
  visibleFrameIds: string[]
  samePageFramePairs: { sourceId: string; destId: string }[]
  frameChildPairs: { frameId: string; childId: string }[]
  variantPairs: { sourceId: string; destId: string }[]
  textIds: string[]
  vectorIds: string[]
  allNodeIds: string[]
  pageIds: string[]
  pageNames: string[]
  variableIds: string[]
  variableDetails: { id: string; type: string; modeId: string }[]
  collectionIds: string[]
  componentIds: string[]
  styleNames: string[]
}

async function inspectFixture(file: string): Promise<FixtureInfo> {
  resetIds?.(2)
  const { graph } = await loadHeadlessMcpDocument(resolve(REPO_ROOT, file))
  const frameIds: string[] = []
  const visibleFrameIds: string[] = []
  const textIds: string[] = []
  const vectorIds: string[] = []
  const allNodeIds: string[] = []
  const componentIds: string[] = []
  for (const node of graph.nodes.values()) {
    if (node.parentId === null || node.type === 'DOCUMENT' || node.type === 'CANVAS') continue
    allNodeIds.push(node.id)
    if (node.type === 'FRAME') {
      frameIds.push(node.id)
      if (node.visible && node.width > 0 && node.height > 0) {
        visibleFrameIds.push(node.id)
      }
    }
    if (node.type === 'TEXT') textIds.push(node.id)
    if (node.type === 'VECTOR' || node.type === 'ELLIPSE') vectorIds.push(node.id)
    if (node.type === 'COMPONENT') componentIds.push(node.id)
  }
  const pages = graph.getPages()
  const pageIds = pages.map((p) => p.id)
  const pageNames = pages.map((p) => p.name)
  const samePageFramePairs: { sourceId: string; destId: string }[] = []
  const frameChildPairs: { frameId: string; childId: string }[] = []
  const variantPairs: { sourceId: string; destId: string }[] = []
  for (const page of pages) {
    const pageChildren = graph.getChildren(page.id)
    const topFrames = pageChildren.filter((n) => n.type === 'FRAME')
    for (const src of topFrames) {
      for (const dst of topFrames) {
        if (src.id !== dst.id) {
          samePageFramePairs.push({ sourceId: src.id, destId: dst.id })
        }
      }
      const kids = graph.getChildren(src.id)
      if (kids.length > 0) {
        frameChildPairs.push({ frameId: src.id, childId: kids[0]!.id })
      }
    }
    for (const child of pageChildren) {
      if (child.type === 'COMPONENT_SET') {
        const variants = graph.getChildren(child.id).filter((n) => n.type === 'COMPONENT')
        if (variants.length >= 2) {
          variantPairs.push({ sourceId: variants[0]!.id, destId: variants[1]!.id })
          variantPairs.push({ sourceId: variants[1]!.id, destId: variants[0]!.id })
        }
      }
    }
  }
  const variableIds = [...graph.variables.keys()]
  const variableDetails = [...graph.variables.values()].map((v) => {
    const col = graph.variableCollections.get(v.collectionId)
    return {
      id: v.id,
      type: v.type,
      modeId: col?.modes[0]?.modeId ?? 'default'
    }
  })
  const collectionIds = [...graph.variableCollections.keys()]
  return {
    file,
    frameIds,
    visibleFrameIds,
    samePageFramePairs,
    frameChildPairs,
    variantPairs,
    textIds,
    vectorIds,
    allNodeIds,
    pageIds,
    pageNames,
    variableIds,
    variableDetails,
    collectionIds,
    componentIds,
    styleNames: []
  }
}

// --- Fake HTTP /rpc server (packages/cli/tests/commands/app.test.ts pattern) ---

export interface FakeRPCContext {
  /** A real-app recording checks that every seed actually ran. */
  onSeedReply?: (
    request: { command: string; args?: Record<string, unknown> },
    reply: unknown
  ) => void
  requests: { command: string; args: Record<string, unknown> }[]
  sendRPC: RPCSender
  close(): Promise<void>
}

async function startFakeRPCServer(mcpRoot: string): Promise<FakeRPCContext> {
  const requests: { command: string; args: Record<string, unknown> }[] = []
  const target = {
    documentId: 'doc-1',
    documentName: 'Oracle Design',
    pageId: '0:1',
    pageName: 'Page 1'
  }
  const canned: Record<string, unknown> = {
    list_documents: {
      documents: [
        {
          id: 'doc-1',
          name: 'Oracle Design',
          path: join(mcpRoot, 'design.fig'),
          active: true,
          currentPageId: '0:1',
          pages: [{ id: '0:1', name: 'Page 1' }]
        }
      ]
    },
    open_file: { diagnostics: { warnings: [] } },
    new_document: {},
    save_file: {},
    close_file: { closed: true },
    activate_document: {},
    list_recent_files: {
      files: [
        {
          path: join(mcpRoot, 'design.fig'),
          name: 'design.fig',
          updated_at: '2026-12-01T00:00:00.000Z'
        },
        {
          path: '/outside/secret.fig',
          name: 'secret.fig',
          updated_at: '2026-12-01T00:00:00.000Z'
        }
      ]
    },
    undo: { undone: true, label: 'Edit node' },
    redo: { redone: true, label: 'Edit node' },
    browser_load_page: { loaded: true, url: 'https://example.com', title: 'Example' },
    browser_screenshot: { base64: TINY_PNG_BASE64, mimeType: 'image/png' },
    browser_element: {},
    browser_read_element: { tag: 'button', text: 'Buy now', styles: { color: '#111111' } },
    browser_read_outline: { url: 'https://example.com', headings: ['Example Domain'] },
    browser_screenshot_to_canvas: {},
    browser_snapshot: { id: 'snap:1' }
  }

  const server: Server = createServer((req, res) => {
    let body = ''
    req.on('data', (chunk: Buffer) => {
      body += chunk.toString()
    })
    req.on('end', () => {
      const parsed = JSON.parse(body) as { command: string; args: Record<string, unknown> }
      requests.push(parsed)
      res.writeHead(200, { 'Content-Type': 'application/json' })
      if (parsed.args.document_id === 'missing-doc') {
        res.end(JSON.stringify({ ok: false, error: 'Document "missing-doc" not found' }))
        return
      }
      res.end(
        JSON.stringify({
          ok: true,
          result: canned[parsed.command] ?? {},
          target
        })
      )
    })
  })

  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  const port = (server.address() as AddressInfo).port
  const url = `http://127.0.0.1:${port}/rpc`

  const sendRPC: RPCSender = async (body, signal) => {
    const resp = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
      signal
    })
    return resp.json()
  }

  return {
    requests,
    sendRPC,
    close: () => new Promise<void>((done) => server.close(() => done()))
  }
}

// --- Case definition & runner ---

export interface ToolCallSpec {
  tool: string
  args: Record<string, unknown>
}

export interface CaseSpec {
  case: string
  file: string | null
  calls: ToolCallSpec[]
  useRPC?: boolean
  filesystemEnabled?: boolean
  useMcpRoot?: boolean
  /** Index of the composition call whose rollback should be verified against pre-call state. */
  verifyRollbackAtCall?: number
  /** The calls run on the real app: consolidated writes send their core steps over RPC. */
  app?: boolean
  /** RPC requests sent before the calls (a real-app recording seeds its own undo history). */
  seed?: { command: string; args: Record<string, unknown> }[]
  /**
   * App state the calls observe that no RPC creates: an editor-made top step, or vector edit
   * mode. The recorder produces it with real keyboard input; both replay harnesses apply the
   * same state to the host before the calls.
   */
  ui?: { editorStep?: string; vectorEdit?: true }
  /** Runs after `seed` and before the calls, for the recorder's keyboard actions. */
  onSeedSent?: () => Promise<void>
  /**
   * The calls go through the product's stdio bridge with no app to reach, so an app command
   * fails the way `pairdraw-mcp` fails without a running app.
   */
  noApp?: true
}

export interface TranscriptLine {
  case: string
  file: string | null
  calls: ToolCallSpec[]
  /** RPC requests replayed before the calls (real-app undo history seeds). */
  seed?: { command: string; args: Record<string, unknown> }[]
  /** Replayed without an app behind the server (`CaseSpec.noApp`). */
  noApp?: true
  /** Recorded without an MCP root (`CaseSpec.useMcpRoot === false`). */
  useMcpRoot?: false
  /** Files written under `mcpRoot` during the case (relative path -> base64 bytes). */
  writtenFiles?: Record<string, string>
  replies: unknown[]
  finalDump: unknown
}

function extractWrittenPath(result: unknown): string | null {
  if (typeof result !== 'object' || result === null) return null
  const content = (result as { content?: unknown }).content
  if (!Array.isArray(content) || content.length !== 1) return null
  const first = content[0]
  if (
    typeof first !== 'object' ||
    first === null ||
    (first as { type?: unknown }).type !== 'text'
  ) {
    return null
  }
  const text = (first as { text?: unknown }).text
  if (typeof text !== 'string' || !text.includes('"written"')) return null
  try {
    const parsed: unknown = JSON.parse(text)
    if (typeof parsed !== 'object' || parsed === null) return null
    const written = (parsed as { written?: unknown }).written
    return typeof written === 'string' ? written : null
  } catch {
    return null
  }
}

export async function runCase(
  spec: CaseSpec,
  mcpRoot: string,
  rpcCtx: FakeRPCContext
): Promise<TranscriptLine> {
  const runtime: ShimRuntime = {
    designMemory: 'refuse',
    ...(spec.useMcpRoot !== false ? { mcpRoot } : {}),
    ...(spec.useRPC ? { sendRPC: rpcCtx.sendRPC } : {}),
    ...(spec.app ? { app: true } : {})
  }
  // A socket nothing listens on: the bridge never becomes ready and rejects every command.
  const noAppBridge = spec.noApp
    ? createStdioRPCBridge({ socketPath: join(mcpRoot, 'no-app.sock'), authToken: null })
    : null
  if (noAppBridge) runtime.sendRPC = noAppBridge.sendRPC

  resetDeterministicCrypto()
  // A `file` means the in-process headless runtime; a real-app recording names the document it
  // opened for the replay host to load, and its calls go over RPC.
  if (spec.file && !spec.useRPC) {
    resetIds?.(2)
    runtime.headless = await loadHeadlessMcpDocument(resolve(REPO_ROOT, spec.file))
  }

  const rpcStart = rpcCtx.requests.length
  for (const request of spec.seed ?? []) {
    const reply = await rpcCtx.sendRPC(request)
    rpcCtx.onSeedReply?.(request, reply)
  }
  await spec.onSeedSent?.()
  const server = createConsolidatedServer({
    filesystemEnabled: spec.filesystemEnabled ?? true,
    scope: 'document',
    runtime
  })
  const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair() as [
    Parameters<(typeof InMemoryJsonRpcClient)['prototype']['start']> extends never ? never : any,
    any
  ]
  const client = new InMemoryJsonRpcClient(clientTransport)
  await server.connect(serverTransport)
  await client.start()

  await client.request('initialize', {
    protocolVersion: '2025-11-25',
    capabilities: {},
    clientInfo: { name: 'pairdraw-oracle', version: '1.0.0' }
  })
  await client.notify('notifications/initialized')

  const replies: unknown[] = []
  const writtenFiles: Record<string, string> = {}
  let rollbackBeforeDump: string | null = null

  for (let i = 0; i < spec.calls.length; i++) {
    const call = spec.calls[i]!
    if (spec.verifyRollbackAtCall === i && runtime.headless) {
      rollbackBeforeDump = JSON.stringify(
        dumpGraphState(runtime.headless.graph, runtime.headless.figma)
      )
    }
    const resp = await client.request('tools/call', {
      name: call.tool,
      arguments: call.args
    })
    if (resp.error !== undefined) {
      replies.push({ jsonrpcError: resp.error })
    } else {
      replies.push(resp.result)
      const writtenPath = extractWrittenPath(resp.result)
      if (writtenPath !== null && spec.useMcpRoot !== false) {
        const relPath = relative(mcpRoot, writtenPath).replaceAll('\\', '/')
        const fileBytes = new Uint8Array(await readFile(writtenPath))
        writtenFiles[relPath] = fromUint8Array(fileBytes)
      }
    }
  }

  await client.close()
  await server.close()
  noAppBridge?.close()

  let finalDump: unknown = null
  if (runtime.headless) {
    finalDump = dumpGraphState(runtime.headless.graph, runtime.headless.figma)
    if (rollbackBeforeDump !== null) {
      const afterStr = JSON.stringify(finalDump)
      if (afterStr !== rollbackBeforeDump) {
        throw new Error(
          `Rollback verification failed for case "${spec.case}": document state changed after failing composition`
        )
      }
    }
  } else if (spec.useRPC) {
    finalDump = { rpcRequests: rpcCtx.requests.slice(rpcStart) }
  }

  return {
    case: spec.case,
    file: spec.file,
    calls: spec.calls,
    ...(spec.seed ? { seed: spec.seed } : {}),
    ...(spec.ui ? { ui: spec.ui } : {}),
    ...(spec.noApp ? { noApp: true as const } : {}),
    ...(spec.useMcpRoot === false ? { useMcpRoot: false as const } : {}),
    ...(Object.keys(writtenFiles).length > 0 ? { writtenFiles } : {}),
    replies,
    finalDump
  }
}

// --- Per-tool case builders ---

function buildCases(
  fixtures: Record<string, FixtureInfo>,
  cssTokenText: string,
  rng: Rng
): Map<string, CaseSpec[]> {
  const pen = fixtures[FIXTURE_PEN]!
  const penVars = fixtures[FIXTURE_PEN_VARS]!
  const figCircle = fixtures[FIXTURE_FIG_CIRCLE]!
  const figDs = fixtures[FIXTURE_FIG_DS]!
  const figMemory = fixtures[FIXTURE_FIG_MEMORY]!

  const byTool = new Map<string, CaseSpec[]>()
  const add = (tool: string, c: CaseSpec) => {
    const list = byTool.get(tool) ?? []
    list.push(c)
    byTool.set(tool, list)
  }
  const single = (
    tool: string,
    caseName: string,
    file: string | null,
    args: Record<string, unknown>,
    opts: Partial<CaseSpec> = {}
  ) => {
    add(tool, { case: caseName, file, calls: [{ tool, args }], ...opts })
  }

  // 1. list_documents (0-arg app RPC)
  single('list_documents', 'valid_default', null, {}, { useRPC: true })
  single('list_documents', 'rpc_error', null, {}, { noApp: true })
  single('list_documents', 'err_extra_key', null, { unexpected: true }, { useRPC: true })

  // 2. read_skill (20+ cases)
  single('read_skill', 'valid_default', null, {})
  single('read_skill', 'valid_skill_md', null, { path: 'SKILL.md' })
  single('read_skill', 'valid_reference', null, { path: 'references/design-authoring.md' })
  single('read_skill', 'err_invalid_path', null, { path: 'OTHER.md' })
  single('read_skill', 'err_wrong_type', null, { path: 123 })
  single('read_skill', 'err_extra_key', null, { path: 'SKILL.md', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const p = rng.bool() ? 'SKILL.md' : 'references/design-authoring.md'
    single('read_skill', `rand_${i}`, null, rng.bool(0.3) ? {} : { path: p })
  }

  // 3. get_codegen_prompt (0-arg)
  single('get_codegen_prompt', 'valid_default', null, {})
  single('get_codegen_prompt', 'err_extra_key', null, { extra: 'x' })

  // 4. get_style
  single('get_style', 'valid_default', figDs.file, {})
  single('get_style', 'valid_query', figDs.file, { query: 'button' })
  single('get_style', 'err_wrong_type', figDs.file, { appearance: 'yes' })
  single('get_style', 'err_extra_key', figDs.file, { bogus: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figDs, figCircle])
    single(
      'get_style',
      `rand_${i}`,
      f.file,
      rng.bool(0.7) ? { query: rng.pick(['a', 'btn', 'card', 'text']) } : {}
    )
  }

  // 5. get_page_tree
  single('get_page_tree', 'valid_default', pen.file, {})
  single('get_page_tree', 'valid_depth_and_types', figDs.file, {
    depth: 2,
    node_types: ['FRAME', 'TEXT']
  })
  single('get_page_tree', 'err_wrong_depth_type', pen.file, { depth: true })
  single('get_page_tree', 'err_extra_key', pen.file, { extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figDs, figCircle])
    single('get_page_tree', `rand_${i}`, f.file, {
      ...(rng.bool() ? { depth: rng.int(1, 4) } : {}),
      ...(rng.bool(0.4) ? { root_id: rng.pick(f.frameIds) } : {}),
      ...(rng.bool(0.3) ? { node_types: [rng.pick(['FRAME', 'TEXT', 'VECTOR'])] } : {})
    })
  }

  // 6. find_nodes
  single('find_nodes', 'valid_all', pen.file, {})
  single('find_nodes', 'valid_by_type', figDs.file, { type: 'COMPONENT' })
  single('find_nodes', 'err_wrong_type', pen.file, { name: 42 })
  single('find_nodes', 'err_extra_key', pen.file, { unknown: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figDs, figCircle])
    single('find_nodes', `rand_${i}`, f.file, {
      ...(rng.bool() ? { name: rng.pick(['a', 'btn', 'frame', 'text', 'card']) } : {}),
      ...(rng.bool() ? { type: rng.pick(['FRAME', 'TEXT', 'VECTOR', 'COMPONENT']) } : {})
    })
  }

  // 7. describe
  single('describe', 'valid_default', pen.file, { id: pen.frameIds[0] })
  single('describe', 'valid_id_grid', figCircle.file, {
    id: figCircle.frameIds[0],
    depth: 2,
    grid: 100
  })
  single('describe', 'err_wrong_type', pen.file, { grid: 'true' })
  single('describe', 'err_extra_key', pen.file, { foo: 'bar' })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle, figDs])
    single('describe', `rand_${i}`, f.file, {
      ...(rng.bool() ? { id: rng.pick(f.allNodeIds) } : { ids: [rng.pick(f.allNodeIds)] }),
      ...(rng.bool() ? { depth: rng.int(1, 3) } : {}),
      ...(rng.bool(0.5) ? { grid: rng.pick([100, 200]) } : {})
    })
  }

  // 8. render
  single('render', 'valid_basic', figCircle.file, {
    jsx: '<Frame name="Card" width={200} height={100} fill="#ffffff"><Text>Hello</Text></Frame>',
    x: 10,
    y: 20
  })
  single('render', 'valid_icon_and_svg', figCircle.file, {
    jsx: '<Frame name="Art" width={64} height={40} fill="#ffffff"><Icon name="lucide:star" /><svg viewBox="0 0 10 10"><rect width="5" height="5" fill="#000000" /></svg></Frame>'
  })
  add('render', {
    case: 'pen_set_text_then_render',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'render', args: { jsx: '<Frame w={10} h={10} />' } }
    ]
  })
  single('render', 'circle_web_font_frame_stays_unlaid_out', figCircle.file, {
    jsx: '<Frame layout="HORIZONTAL" padding={8}><Text fontFamily="Geist" fontWeight={400}>345 Slo</Text></Frame>'
  })
  add('render', {
    case: 'render_galada_then_render_wrapping_text',
    file: figCircle.file,
    calls: [
      { tool: 'render', args: { jsx: '<Text fontFamily="Galada" size={16}>Aa</Text>' } },
      {
        tool: 'render',
        args: {
          jsx: '<Text fontFamily="Galada" size={16} w={100} textAutoResize="height">AaAaAaAaAaAa</Text>'
        }
      }
    ]
  })
  add('render', {
    case: 'render_auto_layout_empty_text_font_metrics',
    file: figCircle.file,
    calls: [
      { tool: 'render', args: { jsx: '<Text fontFamily="Galada" size={16}>Aa</Text>' } },
      {
        tool: 'render',
        args: {
          jsx: '<Frame flex="row" p={8}><Text fontFamily="Inter" fontWeight={400} size={32}></Text></Frame>'
        }
      }
    ]
  })
  add('render', {
    case: 'render_error_message_class_word',
    file: figCircle.file,
    calls: [
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { throw new Error("TypeError: bad") })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("boom"); e.name = "AggregateError"; throw e })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { throw new TypeError("TypeError: bad") })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { throw "TypeError: bad" })()}</Frame>'
        }
      }
    ]
  })
  add('render', {
    case: 'render_error_message_custom_class_names',
    file: figCircle.file,
    calls: [
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("TypeError: bad"); e.name = "Custom"; throw e })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("TypeError: bad"); e.name = ""; throw e })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("TypeError: bad"); e.name = "DOMException"; throw e })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("boom"); e.name = "Custom"; throw e })()}</Frame>'
        }
      }
    ]
  })
  add('render', {
    case: 'render_error_message_name_separator',
    file: figCircle.file,
    calls: [
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("boom"); e.name = "A\\u001fB"; throw e })()}</Frame>'
        }
      },
      {
        tool: 'render',
        args: {
          jsx: '<Frame>{(() => { const e = new Error("boom\\u001fA"); e.name = "A\\u001fB"; throw e })()}</Frame>'
        }
      }
    ]
  })
  add('render', {
    case: 'render_galada_aa_then_fonts_status',
    file: pen.file,
    calls: [
      { tool: 'render', args: { jsx: '<Text font="Galada" size={16}>Aa</Text>' } },
      { tool: 'fonts', args: { action: 'status' } }
    ]
  })
  add('render', {
    case: 'pen_set_text_then_render_missing',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'hello\nworld' } },
      { tool: 'render', args: { replace_id: 'missing', jsx: '<Frame />' } }
    ]
  })
  add('render', {
    case: 'render_throw_leaves_text_unsized',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      }
    ]
  })
  add('render', {
    case: 'render_throw_then_render_sizes_text',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      { tool: 'render', args: { jsx: '<Frame w={10} h={10} />' } }
    ]
  })
  add('render', {
    case: 'component_render_parent',
    file: figDs.file,
    calls: [
      {
        tool: 'render',
        args: { parent_id: '1715122401:24', jsx: '<Frame name="Added" width={10} height={10} />' }
      }
    ]
  })
  add('render', {
    case: 'component_render_replace_inside',
    file: figDs.file,
    calls: [
      {
        tool: 'render',
        args: { replace_id: '1715122401:25', jsx: '<Text name="Replaced">Replaced</Text>' }
      }
    ]
  })
  single('render', 'err_missing_jsx', figCircle.file, {})
  single('render', 'err_wrong_type', figCircle.file, { jsx: 123 })
  single('render', 'err_extra_key', figCircle.file, { jsx: '<Frame />', bogus: 1 })
  for (let i = 0; i < 20; i++) {
    const w = rng.int(80, 400)
    const h = rng.int(40, 240)
    const color = rng.pick(['#111111', '#2563eb', '#10b981', '#f59e0b'])
    single('render', `rand_${i}`, figCircle.file, {
      jsx: `<Frame name="Box_${i}" width={${w}} height={${h}} fill="${color}"><Text>Item ${i}</Text></Frame>`,
      x: rng.int(-100, 300),
      y: rng.int(-100, 300)
    })
  }

  // 9. batch_update
  single('batch_update', 'valid_array', pen.file, {
    operations: [{ id: pen.frameIds[0], props: { name: 'RenamedFrame', opacity: 0.8 } }]
  })
  single('batch_update', 'valid_json_string', pen.file, {
    operations: JSON.stringify([{ id: pen.frameIds[0], props: { opacity: 0.5 } }])
  })
  single('batch_update', 'err_missing_operations', pen.file, {})
  single('batch_update', 'err_wrong_type', pen.file, { operations: 123 })
  single('batch_update', 'err_extra_key', pen.file, { operations: [], extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    const id = rng.pick(f.frameIds)
    const op = {
      id,
      props: {
        name: `Batch_${i}`,
        opacity: Number((0.2 + rng.next() * 0.8).toFixed(2)),
        spacing: rng.int(0, 24),
        padding: rng.int(0, 16)
      }
    }
    single('batch_update', `rand_${i}`, f.file, {
      operations: rng.bool() ? [op] : JSON.stringify([op])
    })
  }
  single('batch_update', 'valid_auto_resize_text', pen.file, {
    operations: [{ id: pen.textIds[0]!, props: { auto_resize: 'HEIGHT' } }]
  })

  // 10. set_image_fill
  single('set_image_fill', 'valid_data_url', figCircle.file, {
    id: figCircle.frameIds[0],
    image_data: TINY_PNG_BASE64,
    scale_mode: 'FILL'
  })
  add('set_image_fill', {
    case: 'pen_set_text_then_set_image_fill_missing',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'set_image_fill', args: { id: 'missing', image_data: 'AAAA' } }
    ]
  })
  add('set_image_fill', {
    case: 'render_throw_then_set_image_fill_missing',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      { tool: 'set_image_fill', args: { id: 'missing', image_data: 'AAAA' } }
    ]
  })
  add('set_image_fill', {
    case: 'render_throw_then_set_image_fill_bad_base64',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      { tool: 'set_image_fill', args: { id: 'vyafU', image_data: 'A' } }
    ]
  })
  single('set_image_fill', 'err_missing_id', figCircle.file, { image_data: TINY_PNG_BASE64 })
  single('set_image_fill', 'err_bad_scale_mode', figCircle.file, {
    id: figCircle.frameIds[0],
    image_data: TINY_PNG_BASE64,
    scale_mode: 'INVALID'
  })
  single('set_image_fill', 'err_extra_key', figCircle.file, {
    id: figCircle.frameIds[0],
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    single('set_image_fill', `rand_${i}`, f.file, {
      id: rng.pick(f.frameIds),
      image_data: TINY_PNG_BASE64,
      scale_mode: rng.pick(['FILL', 'FIT', 'CROP', 'TILE', 'STRETCH'])
    })
  }

  // 11. set_reactions
  const navPair = figDs.samePageFramePairs[0]!
  const scrollPair = figDs.frameChildPairs[0]!
  const variantPair = figDs.variantPairs[0]!

  // Success case for every trigger type accepted by set_reactions:
  // ON_CLICK, ON_HOVER, ON_PRESS, AFTER_TIMEOUT, MOUSE_ENTER, MOUSE_LEAVE
  // and every navigation type: NAVIGATE, OVERLAY, CHANGE_TO, SCROLL_TO (plus clear []).
  single('set_reactions', 'valid_on_click_navigate', figDs.file, {
    id: navPair.sourceId,
    reactions: [
      {
        trigger: { type: 'ON_CLICK' },
        actions: [{ type: 'NODE', destinationId: navPair.destId, navigation: 'NAVIGATE' }]
      }
    ]
  })
  single('set_reactions', 'valid_on_hover_overlay', figDs.file, {
    id: navPair.sourceId,
    reactions: [
      {
        trigger: { type: 'ON_HOVER' },
        actions: [
          {
            type: 'NODE',
            destinationId: navPair.destId,
            navigation: 'OVERLAY',
            overlayRelativePosition: 'CENTER'
          }
        ]
      }
    ]
  })
  single('set_reactions', 'valid_on_press_scroll_to', figDs.file, {
    id: scrollPair.frameId,
    reactions: [
      {
        trigger: { type: 'ON_PRESS' },
        actions: [{ type: 'NODE', destinationId: scrollPair.childId, navigation: 'SCROLL_TO' }]
      }
    ]
  })
  single('set_reactions', 'valid_after_timeout_navigate', figDs.file, {
    id: navPair.sourceId,
    reactions: [
      {
        trigger: { type: 'AFTER_TIMEOUT', timeout: 0.5 },
        actions: [
          {
            type: 'NODE',
            destinationId: navPair.destId,
            navigation: 'NAVIGATE',
            transition: { type: 'DISSOLVE', duration: 0.3 }
          }
        ]
      }
    ]
  })
  single('set_reactions', 'valid_mouse_enter_change_to', figDs.file, {
    id: variantPair.sourceId,
    reactions: [
      {
        trigger: { type: 'MOUSE_ENTER', delay: 0.1 },
        actions: [
          {
            type: 'NODE',
            destinationId: variantPair.destId,
            navigation: 'CHANGE_TO',
            transition: { type: 'SMART_ANIMATE', duration: 0.2 }
          }
        ]
      }
    ]
  })
  single('set_reactions', 'valid_mouse_leave_back', figDs.file, {
    id: navPair.sourceId,
    reactions: [
      {
        trigger: { type: 'MOUSE_LEAVE', delay: 0.1 },
        actions: [{ type: 'BACK' }]
      }
    ]
  })
  single('set_reactions', 'valid_clear', figDs.file, {
    id: navPair.sourceId,
    reactions: []
  })
  // Real error branch: CANVAS (page) destination is rejected
  single('set_reactions', 'err_canvas_destination', figDs.file, {
    id: navPair.sourceId,
    reactions: [
      {
        trigger: { type: 'ON_CLICK' },
        actions: [{ type: 'NODE', destinationId: figDs.pageIds[0], navigation: 'NAVIGATE' }]
      }
    ]
  })
  single('set_reactions', 'err_missing_reactions', figDs.file, { id: navPair.sourceId })
  single('set_reactions', 'err_wrong_trigger', figDs.file, {
    id: navPair.sourceId,
    reactions: [{ trigger: { type: 'BOGUS' }, actions: [{ type: 'BACK' }] }]
  })
  single('set_reactions', 'err_extra_key', figDs.file, {
    id: navPair.sourceId,
    reactions: [],
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    const trigger = rng.pick([
      { type: 'ON_CLICK' },
      { type: 'ON_HOVER' },
      { type: 'ON_PRESS' },
      { type: 'AFTER_TIMEOUT', timeout: Number((0.1 + rng.next() * 0.9).toFixed(2)) },
      { type: 'MOUSE_ENTER', delay: Number((rng.next() * 0.3).toFixed(2)) },
      { type: 'MOUSE_LEAVE', delay: Number((rng.next() * 0.3).toFixed(2)) }
    ])
    const transitionType = rng.pick(['INSTANT', 'DISSOLVE', 'SMART_ANIMATE'] as const)
    const transition = {
      type: transitionType,
      duration: transitionType === 'INSTANT' ? 0 : 0.25
    }
    const navKind = rng.pick(['NAVIGATE', 'OVERLAY', 'SCROLL_TO', 'CHANGE_TO'] as const)
    if (i % 5 === 0) {
      single('set_reactions', `rand_${i}`, figDs.file, {
        id: rng.pick(figDs.samePageFramePairs).sourceId,
        reactions: []
      })
    } else if (navKind === 'CHANGE_TO') {
      const vp = rng.pick(figDs.variantPairs)
      single('set_reactions', `rand_${i}`, figDs.file, {
        id: vp.sourceId,
        reactions: [
          {
            trigger,
            actions: [
              { type: 'NODE', destinationId: vp.destId, navigation: 'CHANGE_TO', transition }
            ]
          }
        ]
      })
    } else if (navKind === 'SCROLL_TO') {
      const sp = rng.pick(figDs.frameChildPairs)
      single('set_reactions', `rand_${i}`, figDs.file, {
        id: sp.frameId,
        reactions: [
          {
            trigger,
            actions: [
              { type: 'NODE', destinationId: sp.childId, navigation: 'SCROLL_TO', transition }
            ]
          }
        ]
      })
    } else {
      const np = rng.pick(figDs.samePageFramePairs)
      single('set_reactions', `rand_${i}`, figDs.file, {
        id: np.sourceId,
        reactions: [
          {
            trigger,
            actions: [
              {
                type: 'NODE',
                destinationId: np.destId,
                navigation: navKind,
                transition,
                ...(navKind === 'OVERLAY' ? { overlayRelativePosition: 'CENTER' } : {})
              }
            ]
          }
        ]
      })
    }
  }

  // 12. delete_node
  single('delete_node', 'valid_delete', pen.file, { id: pen.textIds[0] })
  single('delete_node', 'err_missing_id', pen.file, {})
  single('delete_node', 'err_not_found', pen.file, { id: 'nonexistent:999' })
  single('delete_node', 'err_extra_key', pen.file, { id: pen.textIds[0], extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    const candidates = [...f.textIds, ...f.vectorIds]
    single('delete_node', `rand_${i}`, f.file, { id: rng.pick(candidates) })
  }

  // 13. export_image
  single('export_image', 'valid_png_inline', figCircle.file, {
    ids: [figCircle.frameIds[0]],
    format: 'png',
    scale: 1
  })
  single('export_image', 'valid_write_file', figCircle.file, {
    ids: [figCircle.frameIds[0]],
    format: 'png',
    path: 'out/circle.png'
  })
  single(
    'export_image',
    'err_no_root_with_path',
    figCircle.file,
    {
      ids: [figCircle.frameIds[0]],
      path: 'out/circle.png'
    },
    { useMcpRoot: false }
  )
  single('export_image', 'err_bad_format', figCircle.file, { format: 'gif' })
  single('export_image', 'err_extra_key', figCircle.file, { extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([figCircle, pen])
    single('export_image', `rand_${i}`, f.file, {
      ids: [rng.pick(f.visibleFrameIds)],
      format: rng.pick(['png', 'jpg', 'webp']),
      scale: rng.pick([0.5, 1, 2]),
      ...(rng.bool(0.3) ? { path: `out/rand-${i}.png` } : {})
    })
  }

  // 14. reparent_node
  single('reparent_node', 'valid_reparent', pen.file, {
    id: pen.textIds[0],
    parent_id: pen.frameIds[1] ?? pen.frameIds[0]
  })
  single('reparent_node', 'err_missing_parent', pen.file, { id: pen.textIds[0] })
  single('reparent_node', 'err_extra_key', pen.file, {
    id: pen.textIds[0],
    parent_id: pen.frameIds[0],
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    single('reparent_node', `rand_${i}`, pen.file, {
      id: rng.pick(pen.textIds),
      parent_id: rng.pick(pen.frameIds)
    })
  }

  // 15. set_layout
  single('set_layout', 'valid_vertical', pen.file, {
    id: pen.frameIds[0],
    direction: 'VERTICAL',
    gap: 12,
    padding: 16
  })
  single('set_layout', 'err_missing_id', pen.file, { direction: 'HORIZONTAL' })
  single('set_layout', 'err_bad_mode', pen.file, { id: pen.frameIds[0], direction: 'DIAGONAL' })
  single('set_layout', 'err_extra_key', pen.file, { id: pen.frameIds[0], extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    single('set_layout', `rand_${i}`, f.file, {
      id: rng.pick(f.frameIds),
      direction: rng.pick(['HORIZONTAL', 'VERTICAL']),
      gap: rng.int(0, 32),
      padding: rng.int(0, 24)
    })
  }

  // 16. update_node (composition: core + set_layout_child + set_radius)
  single('update_node', 'valid_core_only', pen.file, {
    id: pen.frameIds[0],
    name: 'CoreOnly',
    opacity: 0.9
  })
  single('update_node', 'valid_composition_all', pen.file, {
    id: pen.frameIds[1] ?? pen.frameIds[0],
    name: 'Composed',
    width: 180,
    grow: 1,
    radius: { radius: 8 }
  })
  add('update_node', {
    case: 'fail_composition_rollback',
    file: pen.file,
    verifyRollbackAtCall: 0,
    calls: [
      {
        tool: 'update_node',
        args: {
          id: pen.frameIds[0],
          name: 'ShouldRollBack',
          // Step 1 (update_node) succeeds, step 3 (set_radius) fails on negative radius or invalid align_self
          align_self: 'STRETCH',
          radius: { top_left: -10 }
        }
      }
    ]
  })
  add('update_node', {
    case: 'pen_set_text_then_update_node_missing',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'update_node', args: { id: 'missing', name: 'x' } }
    ]
  })
  add('update_node', {
    case: 'render_throw_then_update_node_missing',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      { tool: 'update_node', args: { id: 'missing', name: 'x' } }
    ]
  })
  single('update_node', 'err_missing_id', pen.file, { name: 'NoId' })
  single('update_node', 'err_bad_radius', pen.file, {
    id: pen.frameIds[0],
    radius: { bogus: 5 }
  })
  single('update_node', 'err_extra_key', pen.file, { id: pen.frameIds[0], bogus: 1 })
  // An agent's edit answers to the document's design memory; the recorder runs tools as an agent.
  // A frame's corner radius keeps text metrics out of the case: only the radius changes.
  const memoryFrame = figMemory.frameIds[0]!
  single('update_node', 'design_memory_refused', figMemory.file, {
    id: memoryFrame,
    corner_radius: 7
  })
  single('update_node', 'design_memory_passed', figMemory.file, {
    id: memoryFrame,
    corner_radius: 4
  })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    single('update_node', `rand_${i}`, f.file, {
      id: rng.pick(f.frameIds),
      name: `Upd_${i}`,
      x: rng.int(0, 200),
      y: rng.int(0, 200),
      ...(rng.bool() ? { grow: rng.pick([0, 1]) } : {}),
      ...(rng.bool() ? { radius: { radius: rng.int(0, 24) } } : {})
    })
  }

  // 17. set_text (composition: update_node(text) + set_text_properties; use figDs Inter font)
  single('set_text', 'valid_composition_all', figDs.file, {
    id: figDs.textIds[0],
    content: 'Updated text',
    align_horizontal: 'CENTER',
    auto_resize: 'HEIGHT'
  })
  single('set_text', 'valid_props_only', figDs.file, {
    id: figDs.textIds[0],
    align_horizontal: 'RIGHT',
    text_decoration: 'UNDERLINE'
  })
  add('set_text', {
    case: 'fail_composition_rollback',
    file: figDs.file,
    verifyRollbackAtCall: 0,
    calls: [
      {
        tool: 'set_text',
        args: {
          id: figDs.textIds[0],
          content: 'ShouldRollBack',
          hyperlink: 'not-a-valid-url-scheme://'
        }
      }
    ]
  })
  single('set_text', 'err_missing_id', figDs.file, { content: 'Hi' })
  single('set_text', 'err_bad_align', figDs.file, {
    id: figDs.textIds[0],
    align_horizontal: 'MIDDLE'
  })
  single('set_text', 'err_extra_key', figDs.file, { id: figDs.textIds[0], bogus: 1 })
  for (let i = 0; i < 20; i++) {
    single('set_text', `rand_${i}`, figDs.file, {
      id: rng.pick(figDs.textIds),
      content: `Hello ${i}`,
      align_horizontal: rng.pick(['LEFT', 'CENTER', 'RIGHT']),
      auto_resize: rng.pick(['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT'])
    })
  }

  // 18. set_appearance (composition: set_fill + set_stroke + set_effects)
  single('set_appearance', 'valid_composition_all', pen.file, {
    id: pen.frameIds[0],
    fill: { color: '#2563eb' },
    stroke: { color: '#1e40af', weight: 2 },
    effect: { type: 'DROP_SHADOW', color: '#00000040', offset_x: 0, offset_y: 4, radius: 8 }
  })
  add('set_appearance', {
    case: 'fail_composition_rollback',
    file: pen.file,
    verifyRollbackAtCall: 0,
    calls: [
      {
        tool: 'set_appearance',
        args: {
          id: pen.frameIds[0],
          // Step 1 (fill #ffffff) succeeds, step 2 (stroke invalid color) fails -> whole call rolls back!
          fill: { color: '#ffffff' },
          stroke: { color: 'not-a-color', weight: 2 }
        }
      }
    ]
  })
  add('set_appearance', {
    case: 'fail_composition_rollback_fig',
    file: figCircle.file,
    verifyRollbackAtCall: 0,
    calls: [
      {
        tool: 'set_appearance',
        args: {
          id: figCircle.frameIds[0],
          fill: { color: '#ffffff' },
          stroke: { color: 'not-a-color', weight: 2 }
        }
      }
    ]
  })
  single('set_appearance', 'err_empty_args', pen.file, { id: pen.frameIds[0] })
  single('set_appearance', 'err_missing_id', pen.file, { fill: { color: '#000000' } })
  single('set_appearance', 'err_bad_fill', pen.file, {
    id: pen.frameIds[0],
    fill: { bogus: 1 }
  })
  single('set_appearance', 'err_extra_key', pen.file, {
    id: pen.frameIds[0],
    fill: { color: '#000000' },
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    const colors = ['#111827', '#2563eb', '#10b981', '#f59e0b', '#ef4444']
    single('set_appearance', `rand_${i}`, f.file, {
      id: rng.pick(f.frameIds),
      fill: { color: rng.pick(colors) },
      ...(rng.bool(0.6) ? { stroke: { color: rng.pick(colors), weight: rng.int(1, 4) } } : {}),
      ...(rng.bool(0.4)
        ? {
            effect: {
              type: 'DROP_SHADOW',
              color: '#00000033',
              offset_x: 0,
              offset_y: rng.int(1, 8),
              radius: rng.int(2, 16)
            }
          }
        : {})
    })
  }

  // 19. document (app RPC)
  single('document', 'action_open', null, { action: 'open', path: 'design.fig' }, { useRPC: true })
  single('document', 'action_new', null, { action: 'new', path: 'new-doc.fig' }, { useRPC: true })
  single('document', 'action_save', null, { action: 'save', path: 'saved.fig' }, { useRPC: true })
  single(
    'document',
    'action_close',
    null,
    { action: 'close', unsaved: 'discard' },
    { useRPC: true }
  )
  single(
    'document',
    'action_activate',
    null,
    { action: 'activate', document_id: 'doc-1' },
    { useRPC: true }
  )
  single('document', 'action_recent', null, { action: 'recent' }, { useRPC: true })
  single('document', 'err_open_missing_path', null, { action: 'open' }, { useRPC: true })
  single(
    'document',
    'err_open_outside_root',
    null,
    { action: 'open', path: '../../etc/passwd' },
    { useRPC: true }
  )
  single('document', 'err_activate_missing_id', null, { action: 'activate' }, { useRPC: true })
  single(
    'document',
    'err_no_fs_open',
    null,
    { action: 'open', path: 'design.fig' },
    { useRPC: true, filesystemEnabled: false }
  )
  single('document', 'err_bad_action', null, { action: 'bogus' }, { useRPC: true })
  for (let i = 0; i < 20; i++) {
    const act = rng.pick(['open', 'new', 'save', 'close', 'activate', 'recent'] as const)
    const args: Record<string, unknown> = { action: act }
    if (act === 'open') args.path = `sub/doc_${i}.fig`
    if (act === 'new' && rng.bool()) args.path = `sub/new_${i}.fig`
    if (act === 'save' && rng.bool()) args.path = `sub/save_${i}.fig`
    if (act === 'close' && rng.bool()) args.unsaved = rng.pick(['error', 'save', 'discard'])
    if (act === 'activate') args.document_id = 'doc-1'
    single('document', `rand_${i}`, null, args, { useRPC: true })
  }

  // 20. history (app RPC)
  single('history', 'action_undo', null, { action: 'undo' }, { useRPC: true })
  single('history', 'action_redo', null, { action: 'redo' }, { useRPC: true })
  single('history', 'err_bad_action', null, { action: 'clear' }, { useRPC: true })
  single('history', 'err_missing_action', null, {}, { useRPC: true })
  single('history', 'err_extra_key', null, { action: 'undo', extra: 1 }, { useRPC: true })
  for (let i = 0; i < 20; i++) {
    single(
      'history',
      `rand_${i}`,
      null,
      {
        action: rng.pick(['undo', 'redo']),
        ...(rng.bool() ? { document_id: 'doc-1' } : {})
      },
      { useRPC: true }
    )
  }

  // 21. get_node
  for (const view of [
    'node',
    'bounds',
    'ancestors',
    'children',
    'reactions',
    'behaviour'
  ] as const) {
    single('get_node', `view_${view}`, figDs.file, {
      id: view === 'behaviour' ? figDs.componentIds[0] : figDs.frameIds[0],
      view
    })
  }
  add('get_node', {
    case: 'pen_set_text_then_get_node',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'get_node', args: { id: 'C5Srv' } }
    ]
  })
  add('get_node', {
    case: 'gradient_fill_style_run',
    file: 'rust/app-cases/fixtures/gradient-run.fig',
    calls: [
      {
        tool: 'get_node',
        args: { id: '326645420:1', include_text_runs: true }
      }
    ]
  })
  single('get_node', 'noise_effect_extra_keys', 'rust/parity/fixtures/svg-grain.fig', {
    id: '1775920180:4'
  })
  add('get_node', {
    case: 'set_text_then_behaviour_kinds',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'hello\nworld' } },
      { tool: 'get_node', args: { view: 'behaviour' } }
    ]
  })
  add('get_node', {
    case: 'render_text_length_order',
    file: figCircle.file,
    calls: [
      {
        tool: 'render',
        args: {
          jsx: '<Text lineHeight={30} letterSpacing={4}>Aa<Span lineHeight={32} letterSpacing={5}>Bb</Span></Text>'
        }
      },
      { tool: 'get_node', args: { id: '2:1', include_text_runs: true } }
    ]
  })
  add('get_node', {
    case: 'design_memory_refused_then_get_node',
    file: figMemory.file,
    calls: [
      { tool: 'update_node', args: { id: '1:7', font_size: 13 } },
      { tool: 'get_node', args: { id: '1:7' } }
    ]
  })
  single('get_node', 'err_bad_view', figDs.file, { id: figDs.frameIds[0], view: 'bindings' })
  single('get_node', 'err_missing_id', figDs.file, { view: 'bounds' })
  single('get_node', 'err_extra_key', figDs.file, { id: figDs.frameIds[0], bogus: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figDs, figCircle])
    const view = rng.pick(['node', 'bounds', 'ancestors', 'children', 'reactions'])
    single('get_node', `rand_${i}`, f.file, {
      id: rng.pick(f.allNodeIds),
      view,
      ...(view === 'node' && rng.bool() ? { depth: rng.int(0, 2) } : {})
    })
  }

  // 22. get_code
  single('get_code', 'format_jsx', figCircle.file, { format: 'jsx', id: figCircle.frameIds[0] })
  single('get_code', 'format_jsx_path', figCircle.file, {
    format: 'jsx',
    id: figCircle.frameIds[0],
    path: 'out/code.tsx'
  })
  single('get_code', 'format_css', figCircle.file, { format: 'css', id: figCircle.frameIds[0] })
  single('get_code', 'err_jsx_missing_id', figCircle.file, { format: 'jsx' })
  single('get_code', 'err_bad_format', figCircle.file, { format: 'html' })
  single('get_code', 'err_extra_key', figCircle.file, { format: 'css', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    const format = rng.pick(['jsx', 'css'])
    single('get_code', `rand_${i}`, f.file, {
      format,
      id: rng.pick(f.frameIds),
      ...(format === 'css' && rng.bool() ? { depth: rng.int(1, 3) } : {})
    })
  }

  // 23. selection
  single('selection', 'action_get', pen.file, { action: 'get' })
  single('selection', 'action_set', pen.file, { action: 'set', ids: [pen.frameIds[0]] })
  single('selection', 'err_set_missing_ids', pen.file, { action: 'set' })
  single('selection', 'err_bad_action', pen.file, { action: 'clear' })
  single('selection', 'err_extra_key', pen.file, { action: 'get', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    const action = rng.pick(['get', 'set'])
    single('selection', `rand_${i}`, f.file, {
      action,
      ...(action === 'set' ? { ids: [rng.pick(f.allNodeIds)] } : { depth: rng.int(0, 2) })
    })
  }

  // 24. page
  single('page', 'action_list', figDs.file, { action: 'list' })
  single('page', 'action_create', figDs.file, { action: 'create', name: 'NewPage' })
  single('page', 'action_switch', figDs.file, {
    action: 'switch',
    page: figDs.pageIds[1] ?? figDs.pageIds[0]
  })
  single('page', 'action_bounds', figDs.file, { action: 'bounds' })
  single('page', 'err_create_missing_name', figDs.file, { action: 'create' })
  single('page', 'err_bad_action', figDs.file, { action: 'delete' })
  single('page', 'err_extra_key', figDs.file, { action: 'list', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const action = rng.pick(['list', 'create', 'switch', 'bounds'] as const)
    single('page', `rand_${i}`, figDs.file, {
      action,
      ...(action === 'create' ? { name: `Page_${i}` } : {}),
      ...(action === 'switch' ? { page: rng.pick(figDs.pageIds) } : {})
    })
  }

  // 25. viewport
  single('viewport', 'action_zoom_to_fit', pen.file, {
    action: 'zoom_to_fit',
    ids: [pen.frameIds[0]]
  })
  single('viewport', 'err_bad_action', pen.file, { action: 'pan' })
  single('viewport', 'err_extra_key', pen.file, { action: 'zoom_to_fit', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figCircle])
    single('viewport', `rand_${i}`, f.file, {
      action: 'zoom_to_fit',
      ids: [rng.pick(f.frameIds)]
    })
  }

  // 26. combine
  for (const op of ['union', 'subtract', 'intersect', 'exclude', 'flatten'] as const) {
    single('combine', `op_${op}`, figCircle.file, {
      op,
      ids:
        figCircle.vectorIds.slice(0, 2).length >= 2
          ? figCircle.vectorIds.slice(0, 2)
          : figCircle.allNodeIds.slice(0, 2)
    })
  }
  single('combine', 'err_missing_ids', figCircle.file, { op: 'union' })
  single('combine', 'err_bad_op', figCircle.file, { op: 'group', ids: [figCircle.frameIds[0]] })
  single('combine', 'err_extra_key', figCircle.file, {
    op: 'flatten',
    ids: [figCircle.frameIds[0]],
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    const op = rng.pick(['union', 'subtract', 'intersect', 'exclude', 'flatten'] as const)
    single('combine', `rand_${i}`, figCircle.file, {
      op,
      ids: op === 'flatten' ? [rng.pick(figCircle.vectorIds)] : figCircle.vectorIds.slice(0, 2)
    })
  }

  // 27. import
  single('import', 'format_svg', figCircle.file, {
    format: 'svg',
    source: '<svg width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>',
    name: 'RedSquare'
  })
  add('import', {
    case: 'pen_set_text_then_import_code',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      {
        tool: 'import',
        args: {
          format: 'code',
          source: '<div style="width:10px;height:10px">x</div>',
          language: 'html'
        }
      }
    ]
  })
  single('import', 'circle_import_code_web_font', figCircle.file, {
    format: 'code',
    language: 'html',
    source:
      '<div style="display:flex;flex-direction:row;padding:8px"><span style="font-family: Geist;font-weight: 400;font-size: 16px">345 Slo</span></div>'
  })
  add('import', {
    case: 'render_throw_then_import_code',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      {
        tool: 'import',
        args: {
          format: 'code',
          source: '<div style="width:10px;height:10px">x</div>',
          language: 'html'
        }
      }
    ]
  })
  add('import', {
    case: 'render_throw_then_import_svg',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      {
        tool: 'import',
        args: {
          format: 'svg',
          source: '<svg width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>',
          name: 'RedSquare'
        }
      }
    ]
  })
  add('import', {
    case: 'render_throw_then_import_svg_missing_parent',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      {
        tool: 'import',
        args: {
          format: 'svg',
          parent_id: 'missing_node',
          source: '<svg width="40" height="40"><rect width="40" height="40"/></svg>'
        }
      }
    ]
  })
  add('import', {
    case: 'set_text_then_import_svg_bad_markup_parent',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'hello\nworld' } },
      {
        tool: 'import',
        args: { format: 'svg', parent_id: 'vyafU', source: 'not svg' }
      }
    ]
  })
  add('import', {
    case: 'render_throw_then_import_svg_empty_source',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame><Text fontFamily="Galada">Aa</Text><Icon /></Frame>' }
      },
      { tool: 'import', args: { format: 'svg', source: '' } }
    ]
  })
  add('import', {
    case: 'render_galada_then_import_code_galada_layout',
    file: figCircle.file,
    calls: [
      { tool: 'render', args: { jsx: '<Text font="Galada" size={16}>Aa</Text>' } },
      {
        tool: 'import',
        args: {
          format: 'code',
          language: 'html',
          source:
            '<div style="display:flex;padding:8px"><span style="font-family:Galada;font-size:16px">Aa</span></div>'
        }
      }
    ]
  })
  add('import', {
    case: 'component_import_svg_parent',
    file: figDs.file,
    calls: [
      {
        tool: 'import',
        args: {
          format: 'svg',
          source: '<svg width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>',
          parent_id: '1715122401:24'
        }
      }
    ]
  })
  add('import', {
    case: 'component_import_code_parent',
    file: figDs.file,
    calls: [
      {
        tool: 'import',
        args: {
          format: 'code',
          source: '<div style="width:10px;height:10px">x</div>',
          language: 'html',
          parent_id: '1715122401:24'
        }
      }
    ]
  })
  single('import', 'format_code', figCircle.file, {
    format: 'code',
    source: '<div style="width:100px;height:50px;background:#00ff00">Hi</div>',
    language: 'html'
  })
  // 27b. import: the SVG markup branches (io/formats/svg document, import, metadata and
  // text/import): sizes with units or percent and without a frame, groups, transforms, paint
  // servers, use/defs, clips, strokes, text runs with their fonts, and markup that does not parse.
  single('import', 'svg_viewbox_only', figCircle.file, {
    format: 'svg',
    source: '<svg viewBox="0 0 32 16"><rect width="32" height="16" fill="#00ff00"/></svg>'
  })
  single('import', 'svg_size_units', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="30px" height="12pt" viewBox="0 0 30 12"><path d="M0 0h30v12H0z" fill="#0000ff"/></svg>'
  })
  single('import', 'svg_size_percent', figCircle.file, {
    format: 'svg',
    source: '<svg width="100%" height="50%" viewBox="0 0 10 8"><circle cx="5" cy="4" r="3"/></svg>'
  })
  single('import', 'svg_size_missing', figCircle.file, {
    format: 'svg',
    source:
      '<svg xmlns="http://www.w3.org/2000/svg"><rect width="10" height="10" fill="#123456"/></svg>'
  })
  single('import', 'svg_nested_groups', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="60" height="60"><g transform="translate(10 10)"><g opacity="0.5" transform="scale(2)"><rect width="10" height="10" fill="#aabbcc"/></g><circle cx="5" cy="5" r="4" fill="#ccaabb"/></g></svg>'
  })
  single('import', 'svg_transform_matrix', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="100" height="100"><g transform="matrix(1 0 0.5 1 20 -5)"><rect width="20" height="20" fill="#ff0000"/></g><ellipse cx="50" cy="50" rx="20" ry="10" transform="rotate(30 50 50)" fill="#00ff00"/></svg>'
  })
  single('import', 'svg_gradients', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="80" height="80"><defs><linearGradient id="lg" x1="0" y1="0" x2="1" y2="1" gradientTransform="rotate(45)"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff" stop-opacity="0.5"/></linearGradient><radialGradient id="rg" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#000000"/></radialGradient></defs><rect width="80" height="80" fill="url(#lg)"/><circle cx="40" cy="40" r="20" fill="url(#rg)"/></svg>'
  })
  single('import', 'svg_use_defs', figCircle.file, {
    format: 'svg',
    source:
      '<svg xmlns:xlink="http://www.w3.org/1999/xlink" width="40" height="40"><defs><path id="p" d="M0 0h10v10z" fill="#ff00ff"/><symbol id="s" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#00ffff"/></symbol></defs><use href="#p" x="2" y="2"/><use xlink:href="#p" x="20" y="20"/><use href="#s" width="10" height="10" x="10" y="26"/></svg>'
  })
  single('import', 'svg_clip_path', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="50" height="50"><defs><clipPath id="c"><circle cx="25" cy="25" r="15"/></clipPath></defs><g clip-path="url(#c)"><rect width="50" height="50" fill="#ff8800"/></g></svg>'
  })
  single('import', 'svg_stroke_path', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="50" height="50"><path d="M5 5 L45 45" fill="none" stroke="#000000" stroke-width="3" stroke-linecap="round" stroke-linejoin="bevel" stroke-dasharray="4 2"/><rect x="2" y="2" width="20" height="10" rx="4" stroke="#111111" fill="none"/></svg>'
  })
  single('import', 'svg_text_monotone', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="80" height="40" viewBox="0 0 80 40"><text x="4" y="20" font-family="Inter" font-size="12" fill="#123456">Hello</text></svg>',
    name: 'SvgText'
  })
  single('import', 'svg_text_tspan_runs', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="120" height="40"><text x="2" y="24" font-family="Inter" font-size="14"><tspan fill="#ff0000">Bold</tspan><tspan fill="#00ff00" font-size="10" dx="2">small</tspan></text></svg>'
  })
  single('import', 'svg_text_tspan_bold', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="100" height="40"><text x="2" y="24" font-family="Inter" font-size="14"><tspan>plain </tspan><tspan font-weight="bold">Bold</tspan></text></svg>'
  })
  single('import', 'svg_text_styles', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="160" height="60"><text x="3" y="30" font-family="Inter, sans-serif" font-size="1.5em" letter-spacing="2" text-anchor="middle" fill="#5500aa">Styled</text></svg>'
  })
  single('import', 'svg_text_missing_face', figCircle.file, {
    format: 'svg',
    source:
      '<svg width="80" height="40"><text x="4" y="20" font-family="Geist" font-weight="700">Bold</text></svg>'
  })
  single('import', 'svg_invalid_markup', figCircle.file, {
    format: 'svg',
    source: '<svg width="10" height="10"><path d="M0 0h5v5z"></svg>'
  })
  single('import', 'svg_unsupported_only', figCircle.file, {
    format: 'svg',
    source: '<svg width="10" height="10"><defs><path id="p" d="M0 0h1v1z"/></defs></svg>'
  })
  single('import', 'svg_empty_root', figCircle.file, {
    format: 'svg',
    source: '<svg width="10" height="10"/>'
  })
  single('import', 'err_missing_source', figCircle.file, { format: 'svg' })
  single('import', 'err_bad_format', figCircle.file, {
    format: 'mermaid',
    source: 'graph TD; A-->B;'
  })
  single('import', 'err_extra_key', figCircle.file, {
    format: 'svg',
    source: '<svg/>',
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    const isSvg = rng.bool()
    single('import', `rand_${i}`, figCircle.file, {
      format: isSvg ? 'svg' : 'code',
      source: isSvg
        ? `<svg width="${rng.int(20, 80)}" height="${rng.int(20, 80)}"><circle cx="10" cy="10" r="8"/></svg>`
        : `<div style="width:${rng.int(40, 120)}px;height:40px">Box ${i}</div>`,
      x: rng.int(0, 100),
      y: rng.int(0, 100)
    })
  }

  // 28. export
  single('export', 'format_svg_inline', figCircle.file, {
    format: 'svg',
    ids: [figCircle.frameIds[0]]
  })
  single('export', 'format_svg_path', figCircle.file, {
    format: 'svg',
    ids: [figCircle.frameIds[0]],
    path: 'out/export.svg'
  })
  single('export', 'format_pdf_inline', figCircle.file, {
    format: 'pdf',
    ids: [figCircle.frameIds[0]]
  })
  single('export', 'format_pdf_path', figCircle.file, {
    format: 'pdf',
    ids: [figCircle.frameIds[0]],
    path: 'out/export.pdf'
  })
  single('export', 'adjusted_svg_inline', FIXTURE_ADJUSTED_IMAGE, {
    format: 'svg'
  })
  single('export', 'adjusted_pdf_inline', FIXTURE_ADJUSTED_IMAGE, {
    format: 'pdf'
  })
  // The `.pen` read's per-node `demandFace` requests settle at the edit's font resolve (REVV 4):
  // the edit's new face replaces the node subset, which stays as a shard beside the union face.
  single('export', 'pen_pdf_inline', pen.file, {
    format: 'pdf',
    ids: [pen.frameIds[0]]
  })
  single('export', 'pen_svg_inline', pen.file, {
    format: 'svg',
    ids: [pen.frameIds[0]]
  })
  add('export', {
    case: 'pen_set_text_then_export_pdf',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'export', args: { format: 'pdf', ids: ['tMcTy'] } }
    ]
  })
  add('export', {
    case: 'pen_set_text_then_pdf_fonts_status',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'export', args: { format: 'pdf', ids: ['tMcTy'] } },
      { tool: 'fonts', args: { action: 'status' } }
    ]
  })
  add('export', {
    case: 'pen_emoji_set_text_then_export_pdf',
    file: 'rust/parity/fixtures/figp2-emoji.pen',
    calls: [
      { tool: 'set_text', args: { id: 'txt1', content: 'Hello World' } },
      { tool: 'export', args: { format: 'pdf', ids: ['frame1'] } }
    ]
  })
  add('export', {
    case: 'pen_render_then_export_pdf',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: {
          jsx: '<Frame name="Added" width={120} height={40} fill="#ffffff"><Text font="Geist" size={16}>Hello World</Text></Frame>'
        }
      },
      { tool: 'export', args: { format: 'pdf', ids: [pen.frameIds[0]] } }
    ]
  })
  add('export', {
    case: 'pen_import_then_export_pdf',
    file: pen.file,
    calls: [
      {
        tool: 'import',
        args: {
          format: 'code',
          source: '<div style="width:100px;height:20px;background:#00ff00">Hello</div>',
          language: 'html'
        }
      },
      { tool: 'export', args: { format: 'pdf', ids: [pen.frameIds[0]] } }
    ]
  })
  single(
    'export',
    'err_no_root_with_path',
    figCircle.file,
    {
      format: 'svg',
      path: 'out/export.svg'
    },
    { useMcpRoot: false }
  )
  add('export', {
    case: 'render_then_export_pdf',
    file: pen.file,
    calls: [
      {
        tool: 'render',
        args: { jsx: '<Frame layout="HORIZONTAL"><Text font="Geist">Hello</Text></Frame>' }
      },
      { tool: 'export', args: { format: 'pdf', ids: [pen.frameIds[0]] } }
    ]
  })
  add('export', {
    case: 'memory_refused_then_export_pdf',
    file: figMemory.file,
    calls: [
      { tool: 'update_node', args: { id: '1:7', font_size: 13 } },
      { tool: 'export', args: { format: 'pdf' } }
    ]
  })
  single('export', 'err_bad_format', figCircle.file, { format: 'html' })
  single('export', 'err_extra_key', figCircle.file, { format: 'svg', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const format = rng.pick(['svg', 'pdf'])
    single('export', `rand_${i}`, figCircle.file, {
      format,
      ids: [rng.pick(figCircle.frameIds)],
      ...(rng.bool(0.3) ? { path: `out/exp-${i}.${format}` } : {})
    })
  }

  // 29. component
  single('component', 'action_create', pen.file, {
    action: 'create',
    ids: [pen.frameIds[0]]
  })
  single('component', 'action_instance', figDs.file, {
    action: 'instance',
    component_id: figDs.componentIds[0],
    x: 50,
    y: 50
  })
  single('component', 'err_create_missing_ids', pen.file, { action: 'create' })
  single('component', 'err_instance_missing_comp', figDs.file, { action: 'instance' })
  single('component', 'err_bad_action', pen.file, { action: 'detach' })
  for (let i = 0; i < 20; i++) {
    const isCreate = rng.bool()
    single(
      'component',
      `rand_${i}`,
      isCreate ? pen.file : figDs.file,
      isCreate
        ? { action: 'create', ids: [rng.pick(pen.frameIds)] }
        : {
            action: 'instance',
            component_id: rng.pick(figDs.componentIds),
            x: rng.int(0, 200),
            y: rng.int(0, 200)
          }
    )
  }

  // 30. variables
  single('variables', 'action_list', penVars.file, { action: 'list' })
  single('variables', 'action_list_collections', penVars.file, { action: 'list_collections' })
  single('variables', 'action_create_collection', penVars.file, {
    action: 'create_collection',
    name: 'Spacing'
  })
  single('variables', 'action_create', penVars.file, {
    action: 'create',
    name: 'brand-accent',
    type: 'COLOR',
    collection_id: penVars.collectionIds[0],
    value: '#3b82f6'
  })
  const penVarsSetVar = penVars.variableDetails[0]!
  const penFloatVar = pen.variableDetails.find((v) => v.type === 'FLOAT')!
  single('variables', 'action_set', penVars.file, {
    action: 'set',
    id: penVarsSetVar.id,
    mode: penVarsSetVar.modeId,
    value: penVarsSetVar.type === 'COLOR' ? '#ef4444' : 'Inter'
  })
  single('variables', 'action_bind', pen.file, {
    action: 'bind',
    node_id: pen.frameIds[0],
    field: 'opacity',
    variable_id: penFloatVar.id
  })
  single('variables', 'err_create_missing_args', penVars.file, { action: 'create', name: 'x' })
  single('variables', 'err_bad_action', penVars.file, { action: 'delete' })
  single('variables', 'err_extra_key', penVars.file, { action: 'list', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const action = rng.pick([
      'list',
      'list_collections',
      'create_collection',
      'create',
      'set'
    ] as const)
    const args: Record<string, unknown> = { action }
    if (action === 'create_collection') args.name = `Col_${i}`
    if (action === 'create') {
      args.name = `var_${i}`
      args.type = 'FLOAT'
      args.collection_id = rng.pick(penVars.collectionIds)
      args.value = String(rng.int(1, 32))
    }
    if (action === 'set') {
      const vd = rng.pick(penVars.variableDetails)
      args.id = vd.id
      args.mode = vd.modeId
      args.value =
        vd.type === 'COLOR'
          ? rng.pick(['#ef4444', '#2563eb', '#10b981'])
          : vd.type === 'FLOAT'
            ? String(rng.int(0, 100))
            : `val_${i}`
    }
    single('variables', `rand_${i}`, penVars.file, args)
  }

  // 31. fonts
  single('fonts', 'action_status', pen.file, { action: 'status' })
  add('fonts', {
    case: 'status_before_after_set_text',
    file: figDs.file,
    calls: [
      { tool: 'fonts', args: { action: 'status' } },
      { tool: 'set_text', args: { id: '1715122401:25', content: 'Status text' } },
      { tool: 'fonts', args: { action: 'status' } }
    ]
  })
  add('fonts', {
    case: 'status_after_render_web_font',
    file: figCircle.file,
    calls: [
      { tool: 'render', args: { jsx: '<Text font="Geist" size={16}>Hello</Text>' } },
      { tool: 'fonts', args: { action: 'status' } }
    ]
  })
  single('fonts', 'action_list', pen.file, { action: 'list' })
  single('fonts', 'action_available', pen.file, { action: 'available', family: 'Inter' })
  add('fonts', {
    case: 'pen_set_text_then_fonts_available',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'fonts', args: { action: 'available' } }
    ]
  })
  single('fonts', 'err_bad_action', pen.file, { action: 'install' })
  single('fonts', 'err_extra_key', pen.file, { action: 'status', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const action = rng.pick(['status', 'list', 'available'] as const)
    single('fonts', `rand_${i}`, rng.pick([pen.file, figCircle.file]), {
      action,
      ...(action === 'available' ? { family: rng.pick(['Inter', 'Roboto', 'Arial']) } : {})
    })
  }

  // 32. analyze
  single('analyze', 'kind_colors', pen.file, { kind: 'colors' })
  single('analyze', 'kind_typography', pen.file, { kind: 'typography' })
  single('analyze', 'err_bad_kind', pen.file, { kind: 'spacing' })
  single('analyze', 'err_missing_kind', pen.file, {})
  single('analyze', 'err_extra_key', pen.file, { kind: 'colors', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figDs, figCircle])
    const kind = rng.pick(['colors', 'typography'])
    single('analyze', `rand_${i}`, f.file, {
      kind,
      limit: rng.int(5, 25),
      ...(kind === 'colors' ? { show_similar: rng.bool() } : {})
    })
  }

  // 33. lint
  single('lint', 'valid_default', pen.file, {})
  single('lint', 'valid_fix_true', pen.file, { fix: true, suggestions: true })
  add('lint', {
    case: 'render_then_lint_fix_empty_text_font_metrics',
    file: figCircle.file,
    calls: [
      {
        tool: 'render',
        args: {
          jsx: '<Frame flex="row" p={8}><Text fontFamily="Inter" fontWeight={400} size={32}></Text><Rect width={10.4} height={10} /></Frame>'
        }
      },
      { tool: 'lint', args: { fix: true } }
    ]
  })
  single('lint', 'err_bad_preset', pen.file, { preset: 'pedantic' })
  single('lint', 'err_wrong_fix_type', pen.file, { fix: 'yes' })
  single('lint', 'err_extra_key', pen.file, { extra: 1 })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([pen, figDs, figCircle])
    const fix = rng.bool()
    single(
      'lint',
      `rand_${i}`,
      f.file,
      fix
        ? { fix: true, suggestions: rng.bool() }
        : {
            fix: false,
            preset: rng.pick(['recommended', 'strict', 'accessibility']),
            limit: rng.int(5, 30)
          }
    )
  }

  // 34. design_memory
  single('design_memory', 'action_get', pen.file, { action: 'get' })
  single('design_memory', 'action_check', pen.file, {
    action: 'check',
    colors: ['#000000', '#2563eb'],
    fonts: ['Inter']
  })
  single('design_memory', 'action_record', pen.file, {
    action: 'record',
    text: 'Primary brand color is #2563eb.'
  })
  add('design_memory', {
    case: 'pen_set_text_then_design_memory_get',
    file: pen.file,
    calls: [
      { tool: 'set_text', args: { id: 'vyafU', content: 'Hello World' } },
      { tool: 'design_memory', args: { action: 'get' } }
    ]
  })
  single('design_memory', 'err_record_missing_text', pen.file, { action: 'record' })
  single('design_memory', 'err_bad_action', pen.file, { action: 'clear' })
  single('design_memory', 'err_extra_key', pen.file, { action: 'get', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const action = rng.pick(['get', 'check', 'record'] as const)
    single('design_memory', `rand_${i}`, pen.file, {
      action,
      ...(action === 'check' ? { colors: [rng.pick(['#000000', '#ffffff', '#2563eb'])] } : {}),
      ...(action === 'record' ? { text: `Design rule ${i}` } : {})
    })
  }

  // 35. diff
  single('diff', 'mode_visual', figDs.file, {
    mode: 'visual',
    from: figDs.frameIds[0],
    to: figDs.frameIds[1] ?? figDs.frameIds[0]
  })
  single('diff', 'err_missing_to', figDs.file, { mode: 'visual', from: figDs.frameIds[0] })
  single('diff', 'err_bad_mode', figDs.file, {
    mode: 'tree',
    from: figDs.frameIds[0],
    to: figDs.frameIds[0]
  })
  single('diff', 'err_extra_key', figDs.file, {
    mode: 'visual',
    from: figDs.frameIds[0],
    to: figDs.frameIds[0],
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    const f = rng.pick([figDs, pen])
    single('diff', `rand_${i}`, f.file, {
      mode: 'visual',
      from: rng.pick(f.visibleFrameIds),
      to: rng.pick(f.visibleFrameIds),
      scale: rng.pick([0.5, 1])
    })
  }

  // 36. tokens
  single('tokens', 'action_sync', penVars.file, {
    action: 'sync',
    files: [{ path: FIXTURE_CSS_TOKENS, text: cssTokenText }],
    conflicts: 'skip'
  })
  single('tokens', 'err_missing_files', penVars.file, { action: 'sync' })
  single('tokens', 'err_bad_action', penVars.file, {
    action: 'export',
    files: [{ path: FIXTURE_CSS_TOKENS, text: cssTokenText }]
  })
  single('tokens', 'err_extra_key', penVars.file, {
    action: 'sync',
    files: [{ path: FIXTURE_CSS_TOKENS, text: cssTokenText }],
    extra: 1
  })
  for (let i = 0; i < 20; i++) {
    single('tokens', `rand_${i}`, penVars.file, {
      action: 'sync',
      files: [{ path: FIXTURE_CSS_TOKENS, text: cssTokenText }],
      conflicts: rng.pick(['skip', 'code', 'canvas']),
      limit: rng.int(5, 30)
    })
  }

  // 37. browser (app RPC)
  single(
    'browser',
    'action_load',
    null,
    { action: 'load', url: 'https://example.com' },
    { useRPC: true }
  )
  single(
    'browser',
    'action_screenshot',
    null,
    { action: 'screenshot', kind: 'visible' },
    { useRPC: true }
  )
  single('browser', 'action_element', null, { action: 'element' }, { useRPC: true })
  single(
    'browser',
    'action_read_element',
    null,
    { action: 'read_element', selector: 'button.cta' },
    { useRPC: true }
  )
  single('browser', 'action_read_outline', null, { action: 'read_outline' }, { useRPC: true })
  single(
    'browser',
    'action_screenshot_to_canvas',
    null,
    { action: 'screenshot_to_canvas', kind: 'full' },
    { useRPC: true }
  )
  single('browser', 'action_snapshot', null, { action: 'snapshot' }, { useRPC: true })
  single('browser', 'err_load_missing_url', null, { action: 'load' }, { useRPC: true })
  single(
    'browser',
    'err_screenshot_bad_kind',
    null,
    { action: 'screenshot', kind: 'tab' },
    { useRPC: true }
  )
  single(
    'browser',
    'err_read_element_empty',
    null,
    { action: 'read_element', selector: '' },
    { useRPC: true }
  )
  single('browser', 'err_bad_action', null, { action: 'click' }, { useRPC: true })
  for (let i = 0; i < 20; i++) {
    const act = rng.pick([
      'load',
      'screenshot',
      'element',
      'read_element',
      'read_outline',
      'screenshot_to_canvas',
      'snapshot'
    ] as const)
    const args: Record<string, unknown> = { action: act }
    if (act === 'load') args.url = `https://example.com/page-${i}`
    if (act === 'screenshot' || act === 'screenshot_to_canvas') {
      args.kind = rng.pick(['visible', 'full', 'element'])
    }
    if (act === 'read_element') args.selector = `#el-${i}`
    if (act === 'snapshot' && rng.bool()) args.id = `snap:${i}`
    single('browser', `rand_${i}`, null, args, { useRPC: true })
  }

  // 38. image_ai (offline error responses + argument error branches)
  single('image_ai', 'action_generate', figCircle.file, { action: 'generate', prompt: 'a sunset' })
  single('image_ai', 'action_generate_svg', figCircle.file, {
    action: 'generate_svg',
    prompt: 'a star icon'
  })
  single('image_ai', 'action_remove_background', figCircle.file, {
    action: 'remove_background',
    id: figCircle.frameIds[0]
  })
  single('image_ai', 'action_replace_background', figCircle.file, {
    action: 'replace_background',
    id: figCircle.frameIds[0],
    prompt: 'studio backdrop'
  })
  single('image_ai', 'action_vectorize', figCircle.file, {
    action: 'vectorize',
    id: figCircle.frameIds[0]
  })
  single('image_ai', 'action_stock_photo', figCircle.file, {
    action: 'stock_photo',
    requests: JSON.stringify([{ query: 'mountains', orientation: 'landscape' }])
  })
  single('image_ai', 'err_generate_missing_prompt', figCircle.file, { action: 'generate' })
  single('image_ai', 'err_bad_action', figCircle.file, { action: 'upscale' })
  single('image_ai', 'err_extra_key', figCircle.file, { action: 'generate', prompt: 'x', extra: 1 })
  for (let i = 0; i < 20; i++) {
    const action = rng.pick([
      'generate',
      'generate_svg',
      'remove_background',
      'replace_background',
      'vectorize',
      'stock_photo'
    ] as const)
    const args: Record<string, unknown> = { action }
    if (action === 'generate' || action === 'generate_svg') args.prompt = `prompt ${i}`
    if (action === 'remove_background' || action === 'vectorize')
      args.id = rng.pick(figCircle.frameIds)
    if (action === 'replace_background') {
      args.id = rng.pick(figCircle.frameIds)
      args.prompt = `bg ${i}`
    }
    if (action === 'stock_photo') args.requests = JSON.stringify([{ query: `photo ${i}` }])
    single('image_ai', `rand_${i}`, figCircle.file, args)
  }

  return byTool
}

async function readStdin(): Promise<string> {
  const chunks: Buffer[] = []
  for await (const chunk of process.stdin) chunks.push(Buffer.from(chunk))
  return Buffer.concat(chunks).toString('utf8')
}

async function runWorker(): Promise<void> {
  const payload = JSON.parse(await readStdin()) as { spec: CaseSpec; mcpRoot: string }
  const rpcCtx = await startFakeRPCServer(payload.mcpRoot)
  try {
    const record = await runCase(payload.spec, payload.mcpRoot, rpcCtx)
    process.stdout.write(JSON.stringify(record))
  } finally {
    await rpcCtx.close()
  }
}

/** One transcript is one fresh MCP server session: a fresh process, so no font or measurer leaks. */
function runCaseInFreshProcess(spec: CaseSpec, mcpRoot: string): Promise<TranscriptLine> {
  const { promise, resolve, reject } = Promise.withResolvers<TranscriptLine>()
  const child = spawn(
    process.execPath,
    [...process.execArgv, fileURLToPath(import.meta.url), '--worker'],
    { stdio: ['pipe', 'pipe', 'pipe'] }
  )
  let out = ''
  let err = ''
  child.stdout.on('data', (chunk: Buffer) => {
    out += chunk.toString()
  })
  child.stderr.on('data', (chunk: Buffer) => {
    err = (err + chunk.toString()).slice(-4000)
  })
  child.on('error', reject)
  child.on('close', (code) => {
    if (code !== 0) {
      reject(new Error(`case "${spec.case}" exited ${code}: ${err}`))
      return
    }
    try {
      resolve(JSON.parse(out) as TranscriptLine)
    } catch (error) {
      reject(new Error(`case "${spec.case}" produced invalid output: ${String(error)}`))
    }
  })
  child.stdin.end(JSON.stringify({ spec, mcpRoot }))
  return promise
}

async function main() {
  if (process.argv.includes('--worker')) {
    await runWorker()
    return
  }
  const outDir = resolve(
    process.argv[2] ?? fileURLToPath(new URL('../../mcp-cases/transcripts', import.meta.url))
  )
  const mcpRoot = resolve(REPO_ROOT, 'rust/target/lanes/lane-MCPA-scratch/mcp-root')
  await rm(mcpRoot, { recursive: true, force: true })
  await mkdir(mcpRoot, { recursive: true })
  await writeFile(join(mcpRoot, 'design.fig'), '', 'utf8')

  await mkdir(outDir, { recursive: true })

  const fixtures: Record<string, FixtureInfo> = {}
  for (const f of [
    FIXTURE_PEN,
    FIXTURE_PEN_VARS,
    FIXTURE_FIG_CIRCLE,
    FIXTURE_FIG_DS,
    FIXTURE_FIG_MEMORY
  ]) {
    fixtures[f] = await inspectFixture(f)
  }
  const cssTokenText = await readFile(resolve(REPO_ROOT, FIXTURE_CSS_TOKENS), 'utf8')

  const rng = createRng(FIXED_SEED)
  const byTool = buildCases(fixtures, cssTokenText, rng)

  let totalCases = 0
  const toolSpecs = [...CONSOLIDATED_TOOLS]
  let nextTool = 0
  const recordTool = async (toolName: string): Promise<void> => {
    const cases = byTool.get(toolName) ?? []
    if (cases.length === 0) throw new Error(`No cases defined for tool "${toolName}"`)
    const lines: string[] = []
    for (const c of cases) lines.push(JSON.stringify(await runCaseInFreshProcess(c, mcpRoot)))
    await writeFile(join(outDir, `${toolName}.jsonl`), `${lines.join('\n')}\n`, 'utf8')
    totalCases += lines.length
  }
  const worker = async (): Promise<void> => {
    while (nextTool < toolSpecs.length) {
      const spec = toolSpecs[nextTool++]!
      await recordTool(spec.name)
    }
  }
  await Promise.all(Array.from({ length: 6 }, () => worker()))

  console.log(
    `Recorded ${totalCases} cases across ${CONSOLIDATED_TOOLS.length} tools into ${outDir}`
  )
}

if (import.meta.main) await main()
