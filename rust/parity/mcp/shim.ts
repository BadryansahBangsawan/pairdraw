import { Buffer } from 'node:buffer'
import { readFileSync } from 'node:fs'
import { lstat, mkdir, readlink, realpath } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { basename, dirname, isAbsolute, join, parse, resolve, sep as osSep } from 'node:path'
import { fileURLToPath } from 'node:url'

import { toStandardJsonSchema as toStandardJSONSchema } from '@valibot/to-json-schema'
import { compact } from 'es-toolkit/array'
import { toUint8Array } from 'js-base64'
import * as v from 'valibot'

import { applyDocumentChange, recordDocumentChange, syncEditedComponents } from '@pairdraw/core'
import {
  createDesignGuard,
  DesignMemoryRefusalError,
  type DesignMemoryMode
} from '@pairdraw/core/design-memory'
import type { FigmaAPI } from '@pairdraw/core/figma-api'
import { sizeAutoResizingText } from '@pairdraw/core/layout'
import { writeFileAtomic } from '@pairdraw/core/node/fs'
import { resolveFontReadiness } from '@pairdraw/core/text'
import {
  ALL_TOOLS,
  CODEGEN_PROMPT,
  parseToolArgs,
  toolChangesDocument,
  type ToolCapability,
  type ToolDef
} from '@pairdraw/core/tools'
import { MCP_VERSION, fail, ok } from '@pairdraw/mcp'
import type { SceneGraph } from '@pairdraw/scene-graph'
import {
  collectSceneMutation,
  createSceneMutationImpact,
  recordSceneMutations
} from '@pairdraw/scene-graph/mutation-impact'

import {
  SKILL_FILE_PATHS,
  SKILL_NAME,
  createConsolidatedInstructions,
  skillResourceURI,
  type SkillFilePath
} from './instructions.ts'

const mcpRequire = createRequire(new URL('../../../packages/mcp/package.json', import.meta.url))
// Loaded via packages/mcp's node_modules so the shim runs under plain Node without modifying packages/.
const mcpServerSdk = mcpRequire('@modelcontextprotocol/server') as {
  McpServer: new (
    serverInfo: { name: string; version: string },
    options?: { instructions?: string }
  ) => McpServerLike
  InMemoryTransport: {
    createLinkedPair(): [unknown, unknown]
  }
}

export const { McpServer, InMemoryTransport } = mcpServerSdk

export interface McpServerLike {
  server: { getClientVersion(): { name?: string } | undefined }
  registerTool(
    name: string,
    config: {
      description?: string
      inputSchema: unknown
      annotations?: { readOnlyHint: boolean; destructiveHint: boolean }
      _meta?: Record<string, unknown>
    },
    cb: (args: unknown, context: { mcpReq?: { signal?: AbortSignal; _meta?: Record<string, unknown> } }) => Promise<MCPResult>
  ): void
  registerResource(
    name: string,
    uri: string,
    metadata: { title: string; description: string; mimeType: string },
    cb: (uri: URL) => { contents: { uri: string; mimeType: string; text: string }[] }
  ): void
  registerPrompt(
    name: string,
    config: { title: string; description: string; argsSchema: unknown },
    cb: (args: { task?: string }) => {
      description: string
      messages: { role: 'user'; content: { type: 'text'; text: string } }[]
    }
  ): void
  connect(transport: unknown): Promise<void>
  close(): Promise<void>
}

export type MCPContent =
  | { type: 'text'; text: string }
  | { type: 'image'; data: string; mimeType: string }

export type MCPResult = { content: MCPContent[]; isError?: boolean }

export const MAX_RESULT_BYTES = 900_000

export function resultTooLargeMessage(kind: string, bytes: number, hint: string): string {
  return `${kind} is too large (${Math.round(bytes / 1024)}KB, limit ${Math.round(
    MAX_RESULT_BYTES / 1024
  )}KB). ${hint}`
}

export function imageResult(data: string, mimeType: string, summary: string): MCPResult {
  return {
    content: [
      { type: 'text', text: summary },
      { type: 'image', data, mimeType }
    ]
  }
}

export function decodedBase64Bytes(base64: string): number {
  let padding = 0
  if (base64.endsWith('==')) padding = 2
  else if (base64.endsWith('=')) padding = 1
  return Math.max(0, Math.floor((base64.length * 3) / 4) - padding)
}

const SKILLS_DIR = fileURLToPath(new URL('../../../skills/pairdraw', import.meta.url))

export const SKILL_FILES: Readonly<
  Record<SkillFilePath, { path: SkillFilePath; title: string; description: string; text: string }>
> = {
  'SKILL.md': {
    path: 'SKILL.md',
    title: 'Pairdraw agent skill',
    description:
      'How to inspect, edit, and export designs in the running Pairdraw editor with these tools, the CLI, JSX, and eval. Read it first.',
    text: readFileSync(join(SKILLS_DIR, 'SKILL.md'), 'utf8')
  },
  'references/design-authoring.md': {
    path: 'references/design-authoring.md',
    title: 'Pairdraw design authoring reference',
    description:
      'The JSX the render tool accepts: layout, paint, text, variables, components, and controls, with tested examples. Read it before creating or changing designs.',
    text: readFileSync(join(SKILLS_DIR, 'references/design-authoring.md'), 'utf8')
  }
}

const CORE_BY_NAME = new Map<string, ToolDef>(ALL_TOOLS.map((def) => [def.name, def]))

function coreTool(name: string): ToolDef {
  const def = CORE_BY_NAME.get(name)
  if (!def) throw new Error(`Missing core tool "${name}" in ALL_TOOLS`)
  return def
}

function optionalEntry(schema: v.GenericSchema): v.GenericSchema {
  const s = schema as { type?: string; wrapped?: v.GenericSchema; default?: unknown }
  if (s.type === 'optional') {
    return s.default !== undefined && s.wrapped ? v.optional(s.wrapped) : schema
  }
  return v.optional(schema)
}

function coreEntries(name: string, exclude: readonly string[] = []): Record<string, v.GenericSchema> {
  const skip = new Set(exclude)
  const out: Record<string, v.GenericSchema> = {}
  for (const [key, schema] of Object.entries(coreTool(name).input.entries)) {
    if (!skip.has(key)) out[key] = schema as v.GenericSchema
  }
  return out
}

function optionalEntries(
  names: readonly string[],
  exclude: readonly string[] = []
): Record<string, v.GenericSchema> {
  const skip = new Set(exclude)
  const out: Record<string, v.GenericSchema> = {}
  for (const name of names) {
    for (const [key, schema] of Object.entries(coreTool(name).input.entries)) {
      if (skip.has(key) || key in out) continue
      out[key] = optionalEntry(schema as v.GenericSchema)
    }
  }
  return out
}

function unionCapabilities(names: readonly string[]): ToolCapability[] {
  const caps = new Set<ToolCapability>()
  for (const name of names) {
    for (const cap of coreTool(name).capabilities) caps.add(cap)
  }
  return [...caps]
}

function familyEffect(names: readonly string[]): 'read' | 'write' {
  return names.some((name) => toolChangesDocument(coreTool(name))) ? 'write' : 'read'
}

export const automationTargetSchema = {
  document_id: v.optional(
    v.pipe(v.string(), v.description('Optional Pairdraw document/tab ID to target'))
  ),
  page_id: v.optional(
    v.pipe(v.string(), v.description('Optional page ID to target within the document'))
  )
}

export function splitAutomationTarget(args: Record<string, unknown>): {
  target: { document_id?: string; page_id?: string }
  args: Record<string, unknown>
} {
  const { document_id, page_id, ...rest } = args
  const target: { document_id?: string; page_id?: string } = {}
  if (typeof document_id === 'string') target.document_id = document_id
  if (typeof page_id === 'string') target.page_id = page_id
  return { target, args: rest }
}

function omitUndefined(obj: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const [key, val] of Object.entries(obj)) {
    if (val !== undefined) out[key] = val
  }
  return out
}

// --- Safe path resolution (exact copy of packages/mcp/src/tool/output.ts) ---

function isMissingPathError(e: unknown): boolean {
  const code =
    typeof e === 'object' && e !== null && 'code' in e ? (e as { code?: unknown }).code : undefined
  return code === 'ENOENT' || code === 'ENOTDIR' || code === 'ELOOP'
}

async function resolveRealAncestor(
  p: string
): Promise<{ realAncestor: string; remainder: string }> {
  let current = resolve(p)
  let remainder = ''
  let iterations = 0
  do {
    try {
      const real = await realpath(current)
      return { realAncestor: real, remainder }
    } catch (e) {
      if (!isMissingPathError(e)) throw e
      const parent = dirname(current)
      if (parent === current) return { realAncestor: current, remainder }
      remainder = osSep + basename(current) + remainder
      current = parent
    }
    iterations++
  } while (iterations < 64)
  throw new Error(`Path resolution depth limit exceeded (possible circular symlinks): ${p}`)
}

async function assertNoSymlinksInRemainder(realAncestor: string, remainder: string): Promise<void> {
  if (!remainder) return
  const segments = compact(remainder.split(osSep))
  let current = realAncestor
  for (const seg of segments) {
    current = join(current, seg)
    try {
      const stat = await lstat(current)
      if (stat.isSymbolicLink()) {
        throw new Error(`Path is outside the allowed root: symlink at ${current}`)
      }
    } catch (e) {
      if (e instanceof Error && e.message.includes('outside the allowed root')) throw e
      if (!isMissingPathError(e)) throw e
    }
  }
}

function assertNarrowRoot(rootPath: string, original: string): void {
  const normalized = resolve(rootPath)
  const parsedRoot = parse(normalized).root
  if (normalized === '/' || normalized === osSep || normalized === parsedRoot) {
    throw new Error(
      `Root path is too broad: "${original}" (resolved to "${normalized}"). ` +
        'Specify a narrower PAIRDRAW_MCP_ROOT directory.'
    )
  }
}

async function resolveRealPath(p: string): Promise<string> {
  try {
    return await realpath(p)
  } catch (e) {
    if (!isMissingPathError(e)) throw e
    const parentDir = dirname(p)
    const baseName = basename(p)
    try {
      const realParent = await realpath(parentDir)
      return join(realParent, baseName)
    } catch (e) {
      if (!isMissingPathError(e)) throw e
      const { realAncestor, remainder } = await resolveRealAncestor(parentDir)
      await assertNoSymlinksInRemainder(realAncestor, remainder)
      return join(realAncestor, remainder.slice(osSep.length), baseName)
    }
  }
}

export interface SafePathResult {
  resolved: string
  realPath: string
}

const MAX_SYMLINK_DEPTH = 16

async function resolveDanglingSymlink(
  resolved: string,
  root: string,
  realRoot: string,
  symlinkDepth: number
): Promise<string | undefined> {
  try {
    const stat = await lstat(resolved)
    if (!stat.isSymbolicLink()) return undefined
    const linkTarget = await readlink(resolved)
    const linkDir = dirname(resolved)
    const resolvedTarget = isAbsolute(linkTarget) ? linkTarget : resolve(linkDir, linkTarget)
    const targetResult = await resolveSafePathInternal(
      resolvedTarget,
      root,
      symlinkDepth + 1,
      realRoot
    )
    return targetResult.realPath
  } catch (e) {
    if (e instanceof Error) {
      if (
        e.message.includes('outside the allowed root') ||
        e.message.includes('Root path is too broad') ||
        e.message.includes('depth limit exceeded')
      )
        throw e
    }
    if (!isMissingPathError(e)) throw e
    return undefined
  }
}

async function resolveSafePathInternal(
  filePath: string,
  root: string,
  symlinkDepth: number,
  realRoot?: string
): Promise<SafePathResult> {
  if (symlinkDepth >= MAX_SYMLINK_DEPTH) {
    throw new Error(
      `Symlink resolution depth limit exceeded (possible circular symlinks): ${filePath}`
    )
  }

  const normalizedRoot = resolve(root)
  const resolved = isAbsolute(filePath) ? resolve(filePath) : resolve(normalizedRoot, filePath)

  if (!realRoot) {
    assertNarrowRoot(root, root)

    try {
      realRoot = await realpath(root)
    } catch (e) {
      if (!isMissingPathError(e)) throw e
      const { realAncestor, remainder } = await resolveRealAncestor(root)
      realRoot = remainder ? join(realAncestor, remainder.slice(osSep.length)) : realAncestor
    }

    assertNarrowRoot(realRoot, root)
  }

  const realSep = realRoot.endsWith('/') || realRoot.endsWith('\\') ? '' : osSep

  let realPath: string
  try {
    realPath = await realpath(resolved)
  } catch (e) {
    if (!isMissingPathError(e)) throw e
    const symlinkRealPath = await resolveDanglingSymlink(resolved, root, realRoot, symlinkDepth)
    realPath = symlinkRealPath ?? (await resolveRealPath(resolved))
  }

  if (!realPath.startsWith(realRoot + realSep) && realPath !== realRoot) {
    throw new Error(`Path is outside the allowed root: ${root}`)
  }
  return { resolved, realPath }
}

export async function resolveSafePath(filePath: string, root: string): Promise<SafePathResult> {
  return resolveSafePathInternal(filePath, root, 0)
}

// --- Headless document editing (mirrors packages/cli/src/headless.ts & tool-data.ts) ---

async function editDocument<T>(graph: SceneGraph, edit: () => T | Promise<T>): Promise<T> {
  const authored = createSceneMutationImpact()
  const stopRecording = recordSceneMutations(
    graph,
    authored,
    () => !graph.isApplyingLayout && !graph.isApplyingImportedState
  )
  try {
    const { result, impact } = await collectSceneMutation(graph, edit)
    const textIds = [...impact.changedNodeIds].filter((id) => graph.getNode(id)?.type === 'TEXT')
    if (textIds.length > 0) {
      await resolveFontReadiness(graph, textIds)
      for (const id of textIds) sizeAutoResizingText(graph, id)
    }
    syncEditedComponents(graph, [...authored.changedNodeIds, ...authored.previousParentIds])
    return result
  } finally {
    stopRecording()
  }
}

export interface HeadlessToolDocument {
  graph: SceneGraph
  figma: FigmaAPI
}

export async function runSingleCoreTool(
  headless: HeadlessToolDocument,
  toolName: string,
  args: Record<string, unknown>,
  designMemory: DesignMemoryMode = 'refuse'
): Promise<unknown> {
  const tool = coreTool(toolName)
  await tool.loadFonts(headless.figma, args)
  const { graph, figma } = headless
  const recorder = tool.mutates ? recordDocumentChange(graph, figma.currentPageId) : null
  const guard = createDesignGuard(graph, {
    content: tool.content,
    args,
    mode: designMemory
  })
  let result: unknown
  try {
    result = await editDocument(graph, () => tool.execute(figma, args))
  } catch (error) {
    recorder?.finish()
    throw error
  }
  const change = recorder?.finish()
  const refusal = change ? guard.verifyChange(change) : null
  if (change && refusal instanceof DesignMemoryRefusalError) {
    applyDocumentChange(graph, change, 'before')
    return refusal.toResult()
  }
  return guard.annotate(result)
}

function hasErrorString(result: unknown): result is { error: string } {
  return (
    typeof result === 'object' &&
    result !== null &&
    'error' in result &&
    typeof (result as { error?: unknown }).error === 'string'
  )
}

const FILE_OUTPUTS: Record<
  string,
  (result: Record<string, unknown>) => string | Uint8Array | null
> = {
  export_svg: (result) => (typeof result.svg === 'string' ? result.svg : null),
  get_jsx: (result) => (typeof result.jsx === 'string' ? result.jsx : null),
  export_image: (result) =>
    typeof result.base64 === 'string' ? toUint8Array(result.base64) : null,
  export_pdf: (result) => (typeof result.base64 === 'string' ? toUint8Array(result.base64) : null),
  export_video: (result) => (typeof result.base64 === 'string' ? toUint8Array(result.base64) : null)
}

const NO_ROOT_FILE_OUTPUT_ERROR =
  'Writing files needs PAIRDRAW_MCP_ROOT, which this server was started without; omit path to get the data in the result'

async function maybeWriteToolOutput(
  oldToolName: string,
  res: unknown,
  filePath: string,
  mcpRoot: string
): Promise<MCPResult> {
  if (hasErrorString(res)) return fail(new Error(res.error))
  const extractor = FILE_OUTPUTS[oldToolName]
  if (!extractor || typeof res !== 'object' || res === null) {
    return fail(new Error(`"${oldToolName}" returned no data to write to "${filePath}".`))
  }
  const content = extractor(res as Record<string, unknown>)
  if (content == null) {
    return fail(new Error(`"${oldToolName}" returned no data to write to "${filePath}".`))
  }
  const { resolved, realPath } = await resolveSafePath(filePath, mcpRoot)
  const parentDir = dirname(realPath)
  await mkdir(parentDir, { recursive: true })
  await resolveSafePath(parentDir, mcpRoot)
  await writeFileAtomic(realPath, content)
  await resolveSafePath(realPath, mcpRoot)
  const byteLength =
    typeof content === 'string' ? Buffer.byteLength(content, 'utf8') : content.byteLength
  return ok({ written: resolved, byteLength })
}

function wrapCoreResult(toolName: string, r: unknown): MCPResult {
  if (hasErrorString(r)) {
    return fail(new Error(r.error))
  }
  if (
    r &&
    typeof r === 'object' &&
    'base64' in r &&
    'mimeType' in r &&
    typeof (r as { mimeType?: unknown }).mimeType === 'string' &&
    (r as { mimeType: string }).mimeType.startsWith('image/')
  ) {
    const rec = r as Record<string, unknown>
    const base64 = String(rec.base64)
    const bytes = Buffer.byteLength(base64, 'utf8')
    if (bytes > MAX_RESULT_BYTES) {
      return fail(
        new Error(
          resultTooLargeMessage(
            `Image from "${toolName}"`,
            bytes,
            'Export a smaller region or lower the scale/resolution.'
          )
        )
      )
    }
    const facts = Object.fromEntries(Object.entries(rec).filter(([key]) => key !== 'base64'))
    return imageResult(
      base64,
      rec.mimeType as string,
      `Image from "${toolName}": ${JSON.stringify(facts)}`
    )
  }
  return ok(r, toolName)
}

/**
 * Runs a multi-call composition (update_node extended, set_text, set_appearance) in one undo
 * group and rolls the entire call back on the first failure (thrown error or `{ error }` result,
 * including design-memory refusal).
 */
async function runComposition(
  headless: HeadlessToolDocument,
  toolName: string,
  steps: readonly { oldTool: string; args: Record<string, unknown> }[],
  designMemory: DesignMemoryMode = 'refuse'
): Promise<MCPResult> {
  if (steps.length === 1) {
    try {
      const res = await runSingleCoreTool(headless, steps[0].oldTool, steps[0].args, designMemory)
      return wrapCoreResult(toolName, res)
    } catch (e) {
      return fail(e)
    }
  }
  const { graph, figma } = headless
  const wholeRecorder = recordDocumentChange(graph, figma.currentPageId)
  let lastResult: unknown
  try {
    for (const step of steps) {
      const res = await runSingleCoreTool(headless, step.oldTool, step.args, designMemory)
      if (hasErrorString(res)) {
        const wholeChange = wholeRecorder.finish()
        if (wholeChange) applyDocumentChange(graph, wholeChange, 'before')
        return fail(new Error(res.error))
      }
      lastResult = res
    }
    wholeRecorder.finish()
    return wrapCoreResult(toolName, lastResult)
  } catch (e) {
    const wholeChange = wholeRecorder.finish()
    if (wholeChange) applyDocumentChange(graph, wholeChange, 'before')
    return fail(e)
  }
}

// --- RPC helpers for app-only tools ---

export type RPCSender = (body: Record<string, unknown>, signal?: AbortSignal) => Promise<unknown>
type RPCResponse = { ok?: boolean; result?: unknown; target?: unknown; error?: string }

/**
 * Sends the core steps of a consolidated write to the running app (`ShimRuntime.app`), the way
 * `pairdraw-mcp` sends a core tool (`packages/mcp/src/tool/registration.ts`), so the app's own
 * undo history judges the call. Only a one-step call has an app oracle: the app records each core
 * tool as its own undo entry, while the spec makes a composition one entry (ADR-038).
 */
async function forwardCoreSteps(
  toolName: string,
  steps: readonly { oldTool: string; args: Record<string, unknown> }[],
  runtime: ShimRuntime
): Promise<MCPResult> {
  const [step, ...rest] = steps
  if (!step || rest.length > 0) {
    return fail(new Error(`"${toolName}" runs ${steps.length} core tools; the app runs one`))
  }
  if (!runtime.sendRPC) return fail(new Error(`No RPC transport available for "${toolName}"`))
  try {
    const res = (await runtime.sendRPC({
      command: 'tool',
      args: { name: step.oldTool, args: step.args }
    })) as RPCResponse
    if (res.ok === false) return fail(new Error(res.error))
    return wrapCoreResult(toolName, res.result)
  } catch (e) {
    return fail(e)
  }
}

async function sendCommand(
  sendRPC: RPCSender,
  command: string,
  args: Record<string, unknown>
): Promise<RPCResponse> {
  const res = (await sendRPC({ command, args })) as RPCResponse
  if (res.ok === false) throw new Error(res.error)
  return res
}

function withTarget<T extends object>(body: T, res: RPCResponse): T & { target?: unknown } {
  return res.target ? { ...body, target: res.target } : body
}

const recentFilesResultSchema = v.object({
  files: v.array(v.object({ path: v.string(), name: v.string(), updated_at: v.string() }))
})

const browserShotKind = v.pipe(
  v.picklist(['visible', 'full', 'element']),
  v.description('visible is the view, full is the page, element waits for one click')
)

function snapshotLayer(result: unknown): { id?: string } {
  if (!result || typeof result !== 'object' || !('id' in result)) return {}
  return typeof result.id === 'string' && result.id !== '' ? { id: result.id } : {}
}

function browserPngResult(result: unknown, kind: string): MCPResult {
  if (!isPNGResult(result)) return fail(new Error('The page returned no picture'))
  const bytes = Buffer.byteLength(result.base64, 'utf8')
  if (bytes > MAX_RESULT_BYTES) {
    return fail(
      new Error(
        resultTooLargeMessage(
          'Image from "browser_screenshot"',
          bytes,
          'Screenshot the view, or one element, instead of the whole page.'
        )
      )
    )
  }
  return imageResult(
    result.base64,
    'image/png',
    `Screenshot of the ${kind} page from "browser_screenshot" (${Math.ceil(decodedBase64Bytes(result.base64) / 1024)} KB, image/png).`
  )
}

function isPNGResult(result: unknown): result is { base64: string; mimeType: 'image/png' } {
  if (!result || typeof result !== 'object') return false
  if (!('base64' in result) || !('mimeType' in result)) return false
  return typeof result.base64 === 'string' && result.mimeType === 'image/png'
}

// --- Consolidated tool definitions (all 38 v1 tools from docs/specs/rust-mcp-surface.md) ---

export interface ShimRuntime {
  headless?: HeadlessToolDocument
  sendRPC?: RPCSender
  mcpRoot?: string | null
  designMemory?: DesignMemoryMode
  /** A running app owns the document: consolidated writes send their core steps over `sendRPC`. */
  app?: boolean
}

export interface ConsolidatedToolSpec {
  name: string
  description: string
  effect: 'read' | 'write'
  capabilities: ToolCapability[]
  inputSchema: (filesystemEnabled: boolean) => v.GenericSchema
  execute: (args: Record<string, unknown>, runtime: ShimRuntime) => Promise<MCPResult>
}

function unchangedCoreTool(name: string): ConsolidatedToolSpec {
  const def = coreTool(name)
  return {
    name: def.name,
    description: def.description,
    effect: toolChangesDocument(def) ? 'write' : 'read',
    capabilities: [...def.capabilities],
    inputSchema: () => v.strictObject({ ...def.input.entries, ...automationTargetSchema }),
    execute: async (args, runtime) => {
      if (!runtime.headless) return fail(new Error(`No headless document loaded for "${name}"`))
      const { args: toolArgs } = splitAutomationTarget(args)
      const filePath =
        def.name in FILE_OUTPUTS && typeof toolArgs.path === 'string' ? toolArgs.path : null
      if (filePath !== null && !runtime.mcpRoot) {
        return fail(new Error(NO_ROOT_FILE_OUTPUT_ERROR))
      }
      try {
        const res = await runSingleCoreTool(
          runtime.headless,
          def.name,
          toolArgs,
          runtime.designMemory ?? 'refuse'
        )
        if (filePath !== null && runtime.mcpRoot) {
          return await maybeWriteToolOutput(def.name, res, filePath, runtime.mcpRoot)
        }
        return wrapCoreResult(def.name, res)
      } catch (e) {
        return fail(e)
      }
    }
  }
}

function actionCoreDispatch(
  toolName: string,
  oldToolName: string,
  rawArgs: Record<string, unknown>,
  runtime: ShimRuntime
): Promise<MCPResult> {
  const oldDef = coreTool(oldToolName)
  const validated = parseToolArgs(toolName, oldDef.input, rawArgs)
  return (async () => {
    if (!runtime.headless && runtime.app) {
      return forwardCoreSteps(
        toolName,
        [{ oldTool: oldDef.name, args: validated as Record<string, unknown> }],
        runtime
      )
    }
    if (!runtime.headless) return fail(new Error(`No headless document loaded for "${toolName}"`))
    const validatedArgs = validated as Record<string, unknown>
    const filePath =
      oldDef.name in FILE_OUTPUTS && typeof validatedArgs.path === 'string'
        ? validatedArgs.path
        : null
    if (filePath !== null && !runtime.mcpRoot) {
      return fail(new Error(NO_ROOT_FILE_OUTPUT_ERROR))
    }
    try {
      const res = await runSingleCoreTool(
        runtime.headless,
        oldDef.name,
        validatedArgs,
        runtime.designMemory ?? 'refuse'
      )
      if (filePath !== null && runtime.mcpRoot) {
        return await maybeWriteToolOutput(oldDef.name, res, filePath, runtime.mcpRoot)
      }
      return wrapCoreResult(toolName, res)
    } catch (e) {
      return fail(e)
    }
  })()
}

// Core update_node + set_layout_child + set_radius composition schema pieces
const UPDATE_NODE_CORE_KEYS = Object.keys(coreTool('update_node').input.entries).filter(
  (k) => k !== 'id'
)
const LAYOUT_CHILD_KEYS = Object.keys(coreTool('set_layout_child').input.entries).filter(
  (k) => k !== 'id'
)
const SET_TEXT_PROP_KEYS = Object.keys(coreTool('set_text_properties').input.entries).filter(
  (k) => k !== 'id'
)

const radiusSubSchema = v.strictObject(coreEntries('set_radius', ['id']))
const fillSubSchema = v.strictObject(coreEntries('set_fill', ['id']))
const strokeSubSchema = v.strictObject(coreEntries('set_stroke', ['id']))
const effectSubSchema = v.strictObject(coreEntries('set_effects', ['id']))

// Document per-action schemas
const docPathRequired = v.pipe(
  v.string(),
  v.minLength(1),
  v.description('Path to the design file, absolute or relative to the MCP root')
)
const docPathOptional = v.optional(
  v.pipe(
    v.string(),
    v.minLength(1),
    v.description('Path for the file, absolute or relative to the MCP root')
  )
)
const docUnsavedOptional = v.optional(
  v.pipe(
    v.picklist(['error', 'save', 'discard']),
    v.description(
      'What to do with unsaved changes: "error" (default) fails, "save" saves first, "discard" drops them'
    )
  )
)

export const CONSOLIDATED_TOOLS: readonly ConsolidatedToolSpec[] = [
  // === Unchanged names (15) ===
  {
    name: 'list_documents',
    description:
      'List open Pairdraw documents/tabs with their IDs, file paths, current pages, and pages.',
    effect: 'read',
    capabilities: ['document:read'],
    inputSchema: () => v.strictObject({}),
    execute: async (_args, runtime) => {
      if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "list_documents"'))
      try {
        const res = (await runtime.sendRPC({ command: 'list_documents', args: {} })) as RPCResponse
        if (res.ok === false) return fail(new Error(res.error))
        return ok(res.result ?? {})
      } catch (e) {
        return fail(e)
      }
    }
  },
  {
    name: 'read_skill',
    description:
      'Read the Pairdraw agent skill: how to inspect, edit, and export designs with these tools. Returns SKILL.md, or with path "references/design-authoring.md" the JSX reference for render. Read both before designing.',
    effect: 'read',
    capabilities: [],
    inputSchema: () =>
      v.strictObject({
        path: v.optional(
          v.pipe(
            v.picklist(SKILL_FILE_PATHS),
            v.description('File inside the skill, as SKILL.md links it. Defaults to SKILL.md.')
          )
        )
      }),
    execute: async (args) => ({
      content: [
        { type: 'text', text: SKILL_FILES[(args.path as SkillFilePath | undefined) ?? 'SKILL.md'].text }
      ]
    })
  },
  {
    name: 'get_codegen_prompt',
    description:
      'Get design-to-code generation guidelines. Call before generating frontend code.',
    effect: 'read',
    capabilities: [],
    inputSchema: () => v.strictObject({}),
    execute: async () => ok({ prompt: CODEGEN_PROMPT })
  },
  unchangedCoreTool('get_style'),
  unchangedCoreTool('get_page_tree'),
  unchangedCoreTool('find_nodes'),
  unchangedCoreTool('describe'),
  unchangedCoreTool('render'),
  unchangedCoreTool('batch_update'),
  unchangedCoreTool('set_image_fill'),
  unchangedCoreTool('set_reactions'),
  unchangedCoreTool('delete_node'),
  unchangedCoreTool('export_image'),
  unchangedCoreTool('reparent_node'),
  unchangedCoreTool('set_layout'),

  // === Multi-call compositions (3) ===
  {
    name: 'update_node',
    description:
      'Update properties of a node, optionally including child auto-layout sizing/positioning and per-corner border radius in one atomic edit.',
    effect: 'write',
    capabilities: unionCapabilities(['update_node', 'set_layout_child', 'set_radius']),
    inputSchema: () =>
      v.strictObject({
        ...coreEntries('update_node'),
        ...coreEntries('set_layout_child', ['id']),
        radius: v.optional(
          v.pipe(radiusSubSchema, v.description('Corner radius settings (uniform or per-corner)'))
        ),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      if (!runtime.headless) return fail(new Error('No headless document loaded for "update_node"'))
      const { args: rest } = splitAutomationTarget(args)
      const id = rest.id as string
      const coreArgs: Record<string, unknown> = { id }
      let hasCore = false
      for (const k of UPDATE_NODE_CORE_KEYS) {
        if (rest[k] !== undefined) {
          coreArgs[k] = rest[k]
          hasCore = true
        }
      }
      const childArgs: Record<string, unknown> = { id }
      let hasChild = false
      for (const k of LAYOUT_CHILD_KEYS) {
        if (rest[k] !== undefined) {
          childArgs[k] = rest[k]
          hasChild = true
        }
      }
      const radiusObj = rest.radius as Record<string, unknown> | undefined
      const steps: { oldTool: string; args: Record<string, unknown> }[] = []
      if (hasCore || (!hasChild && radiusObj === undefined)) {
        steps.push({ oldTool: 'update_node', args: coreArgs })
      }
      if (hasChild) {
        steps.push({ oldTool: 'set_layout_child', args: childArgs })
      }
      if (radiusObj !== undefined) {
        steps.push({ oldTool: 'set_radius', args: { id, ...radiusObj } })
      }
      return runComposition(runtime.headless, 'update_node', steps, runtime.designMemory ?? 'refuse')
    }
  },
  {
    name: 'set_text',
    description:
      'Update text content and/or text properties (alignment, auto-resize, direction, decoration, hyperlink, OpenType features) of a text node in one atomic edit.',
    effect: 'write',
    capabilities: unionCapabilities(['update_node', 'set_text_properties']),
    inputSchema: () =>
      v.strictObject({
        id: coreTool('set_text_properties').input.entries.id as v.GenericSchema,
        content: v.optional(v.pipe(v.string(), v.description('New text content'))),
        ...coreEntries('set_text_properties', ['id']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      if (!runtime.headless) return fail(new Error('No headless document loaded for "set_text"'))
      const { args: rest } = splitAutomationTarget(args)
      const id = rest.id as string
      const propArgs: Record<string, unknown> = { id }
      let hasProps = false
      for (const k of SET_TEXT_PROP_KEYS) {
        if (rest[k] !== undefined) {
          propArgs[k] = rest[k]
          hasProps = true
        }
      }
      const steps: { oldTool: string; args: Record<string, unknown> }[] = []
      if (rest.content !== undefined) {
        steps.push({ oldTool: 'update_node', args: { id, text: rest.content } })
      }
      if (hasProps || rest.content === undefined) {
        steps.push({ oldTool: 'set_text_properties', args: propArgs })
      }
      return runComposition(runtime.headless, 'set_text', steps, runtime.designMemory ?? 'refuse')
    }
  },
  {
    name: 'set_appearance',
    description:
      'Set fill, stroke, and/or effect on a node in one atomic edit (rolls back all steps if any step fails).',
    effect: 'write',
    capabilities: unionCapabilities(['set_fill', 'set_stroke', 'set_effects']),
    inputSchema: () =>
      v.strictObject({
        id: coreTool('set_fill').input.entries.id as v.GenericSchema,
        fill: v.optional(v.pipe(fillSubSchema, v.description('Solid or gradient fill settings'))),
        stroke: v.optional(v.pipe(strokeSubSchema, v.description('Stroke settings'))),
        effect: v.optional(v.pipe(effectSubSchema, v.description('Shadow or blur effect settings'))),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      if (!runtime.headless && !runtime.app) {
        return fail(new Error('No headless document loaded for "set_appearance"'))
      }
      const { args: rest } = splitAutomationTarget(args)
      const id = rest.id as string
      const steps: { oldTool: string; args: Record<string, unknown> }[] = []
      if (rest.fill !== undefined) {
        steps.push({ oldTool: 'set_fill', args: { id, ...(rest.fill as Record<string, unknown>) } })
      }
      if (rest.stroke !== undefined) {
        steps.push({
          oldTool: 'set_stroke',
          args: { id, ...(rest.stroke as Record<string, unknown>) }
        })
      }
      if (rest.effect !== undefined) {
        steps.push({
          oldTool: 'set_effects',
          args: { id, ...(rest.effect as Record<string, unknown>) }
        })
      }
      if (steps.length === 0) {
        return fail(new Error('At least one of fill, stroke, or effect must be provided'))
      }
      if (!runtime.headless) return forwardCoreSteps('set_appearance', steps, runtime)
      return runComposition(
        runtime.headless,
        'set_appearance',
        steps,
        runtime.designMemory ?? 'refuse'
      )
    }
  },

  // === Action families (20) ===
  {
    name: 'document',
    description:
      'Manage Pairdraw documents: open, new, close, save, activate a document tab, or list recent files.',
    effect: 'write',
    capabilities: ['document:read', 'document:write', 'filesystem:read', 'filesystem:write'],
    inputSchema: (fsEnabled) =>
      fsEnabled
        ? v.strictObject({
            action: v.pipe(
              v.picklist(['open', 'new', 'close', 'save', 'activate', 'recent']),
              v.description('Document action to perform')
            ),
            path: docPathOptional,
            unsaved: docUnsavedOptional,
            ...automationTargetSchema
          })
        : v.strictObject({
            action: v.pipe(
              v.picklist(['close', 'save', 'activate']),
              v.description('Document action to perform')
            ),
            unsaved: docUnsavedOptional,
            ...automationTargetSchema
          }),
    execute: async (args, runtime) => {
      const action = args.action as string
      const resolvedRoot = runtime.mcpRoot ? resolve(runtime.mcpRoot) : null
      const rest = omitUndefined({
        path: args.path,
        unsaved: args.unsaved,
        document_id: args.document_id,
        page_id: args.page_id
      })
      if (action === 'open') {
        const parsed = parseToolArgs(
          'document',
          v.strictObject({ path: docPathRequired, ...automationTargetSchema }),
          rest
        )
        if (!runtime.sendRPC || !resolvedRoot) {
          return fail(new Error('document(action: "open") requires an MCP root and app RPC'))
        }
        try {
          const safe = await resolveSafePath(parsed.path, resolvedRoot)
          const { target } = splitAutomationTarget(parsed)
          const res = (await runtime.sendRPC({
            command: 'open_file',
            args: { ...target, path: safe.realPath }
          })) as RPCResponse
          if (res.ok === false) return fail(new Error(res.error))
          const response: { opened: true; target?: unknown; diagnostics?: unknown } = {
            opened: true
          }
          if (res.target) response.target = res.target
          const diag = (res.result as { diagnostics?: unknown } | undefined)?.diagnostics
          if (diag !== undefined) response.diagnostics = diag
          return ok(response)
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'new') {
        const parsed = parseToolArgs(
          'document',
          v.strictObject({ path: docPathOptional, ...automationTargetSchema }),
          rest
        )
        if (!runtime.sendRPC || !resolvedRoot) {
          return fail(new Error('document(action: "new") requires an MCP root and app RPC'))
        }
        try {
          const safePath =
            parsed.path !== undefined ? await resolveSafePath(parsed.path, resolvedRoot) : undefined
          const { target } = splitAutomationTarget(parsed)
          const res = (await runtime.sendRPC({
            command: 'new_document',
            args: { ...target, path: safePath?.realPath }
          })) as RPCResponse
          if (res.ok === false) return fail(new Error(res.error))
          const response: { created: true; target?: unknown } = { created: true }
          if (res.target) response.target = res.target
          return ok(response)
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'save') {
        const parsed = parseToolArgs(
          'document',
          resolvedRoot
            ? v.strictObject({ path: docPathOptional, ...automationTargetSchema })
            : v.strictObject({ ...automationTargetSchema }),
          rest
        ) as { path?: string; document_id?: string; page_id?: string }
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "document"'))
        try {
          const safePath =
            parsed.path !== undefined && resolvedRoot
              ? await resolveSafePath(parsed.path, resolvedRoot)
              : undefined
          const { target } = splitAutomationTarget(parsed)
          const res = (await runtime.sendRPC({
            command: 'save_file',
            args: { ...target, path: safePath?.realPath }
          })) as RPCResponse
          if (res.ok === false) return fail(new Error(res.error))
          const response: { saved: true; path?: string; target?: unknown } = { saved: true }
          if (safePath) response.path = safePath.resolved
          if (res.target) response.target = res.target
          return ok(response)
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'close') {
        const parsed = parseToolArgs(
          'document',
          resolvedRoot
            ? v.strictObject({
                unsaved: docUnsavedOptional,
                path: docPathOptional,
                ...automationTargetSchema
              })
            : v.strictObject({ unsaved: docUnsavedOptional, ...automationTargetSchema }),
          rest
        ) as { unsaved?: string; path?: string; document_id?: string; page_id?: string }
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "document"'))
        try {
          const safePath =
            parsed.path !== undefined && resolvedRoot
              ? await resolveSafePath(parsed.path, resolvedRoot)
              : undefined
          const { target } = splitAutomationTarget(parsed)
          const rpcArgs: Record<string, unknown> = { ...target }
          if (parsed.unsaved) rpcArgs.unsaved = parsed.unsaved
          if (safePath) rpcArgs.path = safePath.realPath
          const res = await sendCommand(runtime.sendRPC, 'close_file', rpcArgs)
          const closed = (res.result as { closed?: boolean } | undefined)?.closed === true
          return ok(withTarget({ closed }, res))
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'activate') {
        const parsed = parseToolArgs(
          'document',
          v.strictObject({
            document_id: v.pipe(v.string(), v.description('Document/tab ID from list_documents')),
            page_id: automationTargetSchema.page_id
          }),
          rest
        )
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "document"'))
        try {
          const { target } = splitAutomationTarget(parsed)
          const res = await sendCommand(runtime.sendRPC, 'activate_document', target)
          return ok(withTarget({ activated: true }, res))
        } catch (e) {
          return fail(e)
        }
      }
      // recent
      parseToolArgs('document', v.strictObject({}), rest)
      if (!runtime.sendRPC || !resolvedRoot) {
        return fail(new Error('document(action: "recent") requires an MCP root and app RPC'))
      }
      try {
        const res = await sendCommand(runtime.sendRPC, 'list_recent_files', {})
        const { files } = v.parse(recentFilesResultSchema, res.result)
        const insideRoot = await Promise.all(
          files.map((file) =>
            resolveSafePath(file.path, resolvedRoot).then(
              () => true,
              () => false
            )
          )
        )
        return ok({ files: files.filter((_, index) => insideRoot[index]) })
      } catch (e) {
        return fail(e)
      }
    }
  },
  {
    name: 'history',
    description:
      'Undo or redo the newest change made through MCP or the CLI in a document.',
    effect: 'write',
    capabilities: ['document:write'],
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(v.picklist(['undo', 'redo']), v.description('History action')),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "history"'))
      const action = args.action as 'undo' | 'redo'
      const { target } = splitAutomationTarget(args)
      try {
        const res = await sendCommand(runtime.sendRPC, action, target)
        return ok(withTarget({ ...(res.result as Record<string, unknown> | undefined) }, res))
      } catch (e) {
        return fail(e)
      }
    }
  },
  {
    name: 'get_node',
    description:
      'Inspect a node by view: node (default full properties), bounds, ancestors, children, reactions, or behaviour.',
    effect: familyEffect([
      'get_node',
      'node_bounds',
      'node_ancestors',
      'node_children',
      'get_reactions',
      'get_behaviour'
    ]),
    capabilities: unionCapabilities([
      'get_node',
      'node_bounds',
      'node_ancestors',
      'node_children',
      'get_reactions',
      'get_behaviour'
    ]),
    inputSchema: () =>
      v.strictObject({
        id: v.optional(v.pipe(v.string(), v.description('Node ID'))),
        view: v.optional(
          v.pipe(
            v.picklist(['node', 'bounds', 'ancestors', 'children', 'reactions', 'behaviour']),
            v.description('View to return (default: "node")')
          )
        ),
        depth: optionalEntry(coreTool('get_node').input.entries.depth as v.GenericSchema),
        include_text_runs: optionalEntry(
          coreTool('get_node').input.entries.include_text_runs as v.GenericSchema
        ),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const view = (rest.view as string | undefined) ?? 'node'
      const { view: _view, ...payload } = rest
      const map: Record<string, string> = {
        node: 'get_node',
        bounds: 'node_bounds',
        ancestors: 'node_ancestors',
        children: 'node_children',
        reactions: 'get_reactions',
        behaviour: 'get_behaviour'
      }
      return actionCoreDispatch('get_node', map[view], omitUndefined(payload), runtime)
    }
  },
  {
    name: 'get_code',
    description: 'Export a node or selection as JSX or CSS code.',
    effect: familyEffect(['get_jsx', 'get_css']),
    capabilities: unionCapabilities(['get_jsx', 'get_css']),
    inputSchema: () =>
      v.strictObject({
        format: v.pipe(v.picklist(['jsx', 'css']), v.description('Code format to generate')),
        ...optionalEntries(['get_jsx', 'get_css']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const format = rest.format as 'jsx' | 'css'
      const { format: _f, ...payload } = rest
      return actionCoreDispatch(
        'get_code',
        format === 'jsx' ? 'get_jsx' : 'get_css',
        omitUndefined(payload),
        runtime
      )
    }
  },
  {
    name: 'selection',
    description: 'Get the current selection or select nodes by ID.',
    effect: familyEffect(['get_selection', 'select_nodes']),
    capabilities: unionCapabilities(['get_selection', 'select_nodes']),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(v.picklist(['get', 'set']), v.description('Selection action')),
        ...optionalEntries(['get_selection', 'select_nodes']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as 'get' | 'set'
      const { action: _a, ...payload } = rest
      return actionCoreDispatch(
        'selection',
        action === 'get' ? 'get_selection' : 'select_nodes',
        omitUndefined(payload),
        runtime
      )
    }
  },
  {
    name: 'page',
    description: 'List pages, create a page, switch active page, or get current page bounds.',
    effect: familyEffect(['list_pages', 'create_page', 'switch_page', 'page_bounds']),
    capabilities: unionCapabilities(['list_pages', 'create_page', 'switch_page', 'page_bounds']),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(
          v.picklist(['list', 'create', 'switch', 'bounds']),
          v.description('Page action')
        ),
        ...optionalEntries(['list_pages', 'create_page', 'switch_page', 'page_bounds']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as string
      const { action: _a, ...payload } = rest
      const map: Record<string, string> = {
        list: 'list_pages',
        create: 'create_page',
        switch: 'switch_page',
        bounds: 'page_bounds'
      }
      return actionCoreDispatch('page', map[action], omitUndefined(payload), runtime)
    }
  },
  {
    name: 'viewport',
    description: 'Adjust the canvas viewport (zoom to fit nodes).',
    effect: familyEffect(['viewport_zoom_to_fit']),
    capabilities: unionCapabilities(['viewport_zoom_to_fit']),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(v.picklist(['zoom_to_fit']), v.description('Viewport action')),
        ...optionalEntries(['viewport_zoom_to_fit']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const { action: _a, ...payload } = rest
      return actionCoreDispatch('viewport', 'viewport_zoom_to_fit', omitUndefined(payload), runtime)
    }
  },
  {
    name: 'combine',
    description: 'Combine nodes with a boolean operation (union, subtract, intersect, exclude) or flatten.',
    effect: familyEffect([
      'boolean_union',
      'boolean_subtract',
      'boolean_intersect',
      'boolean_exclude',
      'flatten_nodes'
    ]),
    capabilities: unionCapabilities([
      'boolean_union',
      'boolean_subtract',
      'boolean_intersect',
      'boolean_exclude',
      'flatten_nodes'
    ]),
    inputSchema: () =>
      v.strictObject({
        op: v.pipe(
          v.picklist(['union', 'subtract', 'intersect', 'exclude', 'flatten']),
          v.description('Combine operation')
        ),
        ids: coreTool('flatten_nodes').input.entries.ids as v.GenericSchema,
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const op = rest.op as string
      const { op: _op, ...payload } = rest
      const map: Record<string, string> = {
        union: 'boolean_union',
        subtract: 'boolean_subtract',
        intersect: 'boolean_intersect',
        exclude: 'boolean_exclude',
        flatten: 'flatten_nodes'
      }
      return actionCoreDispatch('combine', map[op], omitUndefined(payload), runtime)
    }
  },
  {
    name: 'import',
    description: 'Import SVG markup or HTML/JSX/CSS code onto the canvas.',
    effect: familyEffect(['import_svg', 'import_code']),
    capabilities: unionCapabilities(['import_svg', 'import_code']),
    inputSchema: () =>
      v.strictObject({
        format: v.pipe(v.picklist(['svg', 'code']), v.description('Source format to import')),
        source: v.pipe(
          v.string(),
          v.description('SVG markup (for format "svg") or code string (for format "code")')
        ),
        ...optionalEntries(['import_svg', 'import_code'], ['svg', 'code']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const format = rest.format as 'svg' | 'code'
      const { format: _f, source, ...payload } = rest
      if (format === 'svg') {
        return actionCoreDispatch(
          'import',
          'import_svg',
          omitUndefined({ svg: source, ...payload }),
          runtime
        )
      }
      return actionCoreDispatch(
        'import',
        'import_code',
        omitUndefined({ code: source, ...payload }),
        runtime
      )
    }
  },
  {
    name: 'export',
    description: 'Export nodes or pages as SVG or PDF.',
    effect: familyEffect(['export_svg', 'export_pdf']),
    capabilities: unionCapabilities(['export_svg', 'export_pdf']),
    inputSchema: () =>
      v.strictObject({
        format: v.pipe(v.picklist(['svg', 'pdf']), v.description('Export format')),
        ...optionalEntries(['export_svg', 'export_pdf']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const format = rest.format as 'svg' | 'pdf'
      const { format: _f, ...payload } = rest
      return actionCoreDispatch(
        'export',
        format === 'svg' ? 'export_svg' : 'export_pdf',
        omitUndefined(payload),
        runtime
      )
    }
  },
  {
    name: 'component',
    description: 'Convert nodes into a component or create an instance of a component.',
    effect: familyEffect(['node_to_component', 'create_instance']),
    capabilities: unionCapabilities(['node_to_component', 'create_instance']),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(v.picklist(['create', 'instance']), v.description('Component action')),
        ...optionalEntries(['node_to_component', 'create_instance']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as 'create' | 'instance'
      const { action: _a, ...payload } = rest
      return actionCoreDispatch(
        'component',
        action === 'create' ? 'node_to_component' : 'create_instance',
        omitUndefined(payload),
        runtime
      )
    }
  },
  {
    name: 'variables',
    description:
      'Manage design variables and collections: list, create, set, bind, list_collections, or create_collection.',
    effect: familyEffect([
      'list_variables',
      'create_variable',
      'set_variable',
      'bind_variable',
      'list_collections',
      'create_collection'
    ]),
    capabilities: unionCapabilities([
      'list_variables',
      'create_variable',
      'set_variable',
      'bind_variable',
      'list_collections',
      'create_collection'
    ]),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(
          v.picklist([
            'list',
            'create',
            'set',
            'bind',
            'list_collections',
            'create_collection'
          ]),
          v.description('Variable action')
        ),
        ...optionalEntries([
          'list_variables',
          'create_variable',
          'set_variable',
          'bind_variable',
          'list_collections',
          'create_collection'
        ]),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as string
      const { action: _a, ...payload } = rest
      const map: Record<string, string> = {
        list: 'list_variables',
        create: 'create_variable',
        set: 'set_variable',
        bind: 'bind_variable',
        list_collections: 'list_collections',
        create_collection: 'create_collection'
      }
      return actionCoreDispatch('variables', map[action], omitUndefined(payload), runtime)
    }
  },
  {
    name: 'fonts',
    description: 'Inspect document font status, loaded fonts, or available fonts.',
    effect: familyEffect(['get_font_status', 'list_fonts', 'list_available_fonts']),
    capabilities: unionCapabilities(['get_font_status', 'list_fonts', 'list_available_fonts']),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(
          v.picklist(['status', 'list', 'available']),
          v.description('Font query action')
        ),
        ...optionalEntries(['get_font_status', 'list_fonts', 'list_available_fonts']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as string
      const { action: _a, ...payload } = rest
      const map: Record<string, string> = {
        status: 'get_font_status',
        list: 'list_fonts',
        available: 'list_available_fonts'
      }
      return actionCoreDispatch('fonts', map[action], omitUndefined(payload), runtime)
    }
  },
  {
    name: 'analyze',
    description: 'Analyze document colors or typography usage.',
    effect: familyEffect(['analyze_colors', 'analyze_typography']),
    capabilities: unionCapabilities(['analyze_colors', 'analyze_typography']),
    inputSchema: () =>
      v.strictObject({
        kind: v.pipe(v.picklist(['colors', 'typography']), v.description('Analysis kind')),
        ...optionalEntries(['analyze_colors', 'analyze_typography']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const kind = rest.kind as 'colors' | 'typography'
      const { kind: _k, ...payload } = rest
      return actionCoreDispatch(
        'analyze',
        kind === 'colors' ? 'analyze_colors' : 'analyze_typography',
        omitUndefined(payload),
        runtime
      )
    }
  },
  {
    name: 'lint',
    description: 'Lint the design for issues, or apply automatic fixes when fix is true.',
    effect: familyEffect(['lint', 'lint_fix']),
    capabilities: unionCapabilities(['lint', 'lint_fix']),
    inputSchema: () =>
      v.strictObject({
        fix: v.optional(
          v.pipe(
            v.boolean(),
            v.description('When true, apply automatic lint fixes (lint_fix) instead of reporting')
          )
        ),
        ...optionalEntries(['lint', 'lint_fix']),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const fix = Boolean(rest.fix)
      const { fix: _f, ...payload } = rest
      return actionCoreDispatch('lint', fix ? 'lint_fix' : 'lint', omitUndefined(payload), runtime)
    }
  },
  {
    name: 'design_memory',
    description: 'Read design memory, check candidate values against it, or record a design decision.',
    effect: familyEffect([
      'get_design_memory',
      'check_design_values',
      'record_design_decision'
    ]),
    capabilities: unionCapabilities([
      'get_design_memory',
      'check_design_values',
      'record_design_decision'
    ]),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(
          v.picklist(['get', 'check', 'record']),
          v.description('Design memory action')
        ),
        ...optionalEntries([
          'get_design_memory',
          'check_design_values',
          'record_design_decision'
        ]),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as string
      const { action: _a, ...payload } = rest
      const map: Record<string, string> = {
        get: 'get_design_memory',
        check: 'check_design_values',
        record: 'record_design_decision'
      }
      return actionCoreDispatch('design_memory', map[action], omitUndefined(payload), runtime)
    }
  },
  {
    name: 'diff',
    description: 'Compare two nodes or frames visually.',
    effect: familyEffect(['diff_visual']),
    capabilities: unionCapabilities(['diff_visual']),
    inputSchema: () =>
      v.strictObject({
        mode: v.pipe(v.picklist(['visual']), v.description('Diff mode')),
        ...coreEntries('diff_visual'),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const { mode: _m, ...payload } = rest
      return actionCoreDispatch('diff', 'diff_visual', omitUndefined(payload), runtime)
    }
  },
  {
    name: 'tokens',
    description: 'Synchronize design tokens with external token files.',
    effect: familyEffect(['sync_tokens']),
    capabilities: unionCapabilities(['sync_tokens']),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(v.picklist(['sync']), v.description('Token action')),
        ...coreEntries('sync_tokens'),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const { action: _a, ...payload } = rest
      return actionCoreDispatch('tokens', 'sync_tokens', omitUndefined(payload), runtime)
    }
  },
  {
    name: 'browser',
    description:
      'Interact with the open built-in browser window: load a URL, screenshot, import a clicked element, read an element or outline, place a screenshot on canvas, or store a snapshot layer.',
    effect: 'write',
    capabilities: ['document:write', 'network:access'],
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(
          v.picklist([
            'load',
            'screenshot',
            'element',
            'read_element',
            'read_outline',
            'screenshot_to_canvas',
            'snapshot'
          ]),
          v.description('Built-in browser action')
        ),
        url: v.optional(
          v.pipe(
            v.string(),
            v.description('Address to load in the open browser window. A bare host becomes https.')
          )
        ),
        kind: v.optional(browserShotKind),
        selector: v.optional(
          v.pipe(
            v.string(),
            v.minLength(1),
            v.maxLength(500),
            v.description('CSS selector of one element on the open page.')
          )
        ),
        id: v.optional(
          v.pipe(
            v.string(),
            v.description('Layer to refresh for snapshot. Omit to store as a new layer.')
          )
        ),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const action = args.action as string
      const rest = omitUndefined({
        url: args.url,
        kind: args.kind,
        selector: args.selector,
        id: args.id,
        document_id: args.document_id,
        page_id: args.page_id
      })
      if (action === 'load') {
        const parsed = parseToolArgs(
          'browser',
          v.strictObject({
            url: v.pipe(
              v.string(),
              v.description('Address to load in the open browser window. A bare host becomes https.')
            )
          }),
          rest
        )
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
        try {
          const res = await sendCommand(runtime.sendRPC, 'browser_load_page', { url: parsed.url })
          return ok(res.result ?? {})
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'screenshot') {
        const parsed = parseToolArgs('browser', v.strictObject({ kind: browserShotKind }), rest)
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
        try {
          const res = await sendCommand(runtime.sendRPC, 'browser_screenshot', {
            kind: parsed.kind
          })
          return browserPngResult(res.result, parsed.kind)
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'element') {
        const parsed = parseToolArgs('browser', v.strictObject({ ...automationTargetSchema }), rest)
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
        try {
          const { target } = splitAutomationTarget(parsed)
          const res = await sendCommand(runtime.sendRPC, 'browser_element', target)
          return ok(withTarget({ imported: true }, res))
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'read_element') {
        const parsed = parseToolArgs(
          'browser',
          v.strictObject({
            selector: v.pipe(v.string(), v.minLength(1), v.maxLength(500))
          }),
          rest
        )
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
        try {
          const res = await sendCommand(runtime.sendRPC, 'browser_read_element', {
            selector: parsed.selector
          })
          return ok(res.result ?? {})
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'read_outline') {
        parseToolArgs('browser', v.strictObject({}), rest)
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
        try {
          const res = await sendCommand(runtime.sendRPC, 'browser_read_outline', {})
          return ok(res.result ?? {})
        } catch (e) {
          return fail(e)
        }
      }
      if (action === 'screenshot_to_canvas') {
        const parsed = parseToolArgs(
          'browser',
          v.strictObject({ kind: browserShotKind, ...automationTargetSchema }),
          rest
        )
        if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
        try {
          const { target } = splitAutomationTarget(parsed)
          const res = await sendCommand(runtime.sendRPC, 'browser_screenshot_to_canvas', {
            ...target,
            kind: parsed.kind
          })
          return ok(withTarget({ placed: true }, res))
        } catch (e) {
          return fail(e)
        }
      }
      // snapshot
      const parsed = parseToolArgs(
        'browser',
        v.strictObject({ id: v.optional(v.string()), ...automationTargetSchema }),
        rest
      )
      if (!runtime.sendRPC) return fail(new Error('No RPC transport available for "browser"'))
      try {
        const { target, args: inner } = splitAutomationTarget(parsed)
        const payload: Record<string, unknown> = { ...target }
        if (typeof inner.id === 'string' && inner.id !== '') payload.id = inner.id
        const res = await sendCommand(runtime.sendRPC, 'browser_snapshot', payload)
        return ok(withTarget(snapshotLayer(res.result), res))
      } catch (e) {
        return fail(e)
      }
    }
  },
  {
    name: 'image_ai',
    description:
      'AI image and stock photo tools: generate an image or SVG, remove or replace an image background, vectorize an image, or fetch stock photos.',
    effect: familyEffect([
      'generate_image',
      'generate_svg',
      'remove_background',
      'replace_background',
      'vectorize_image',
      'stock_photo'
    ]),
    capabilities: unionCapabilities([
      'generate_image',
      'generate_svg',
      'remove_background',
      'replace_background',
      'vectorize_image',
      'stock_photo'
    ]),
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(
          v.picklist([
            'generate',
            'generate_svg',
            'remove_background',
            'replace_background',
            'vectorize',
            'stock_photo'
          ]),
          v.description('Image AI action')
        ),
        ...optionalEntries([
          'generate_image',
          'generate_svg',
          'remove_background',
          'replace_background',
          'vectorize_image',
          'stock_photo'
        ]),
        ...automationTargetSchema
      }),
    execute: async (args, runtime) => {
      const { args: rest } = splitAutomationTarget(args)
      const action = rest.action as string
      const { action: _a, ...payload } = rest
      const map: Record<string, string> = {
        generate: 'generate_image',
        generate_svg: 'generate_svg',
        remove_background: 'remove_background',
        replace_background: 'replace_background',
        vectorize: 'vectorize_image',
        stock_photo: 'stock_photo'
      }
      return actionCoreDispatch('image_ai', map[action], omitUndefined(payload), runtime)
    }
  },
  {
    // Rust only (milestone R3): the TS app has no question card, so this shim declares the tool
    // for the manifest and never runs it.
    name: 'ask_person',
    description:
      'Ask the person at the canvas one question and wait for the answer. Use it only for a choice that is theirs to make, such as which of several layouts to keep; decide small things yourself. Give a question and 2 to 4 choices; the person can always answer in their own words instead. When the answer is "waiting", call again with only question_id to go on waiting. Any other answer is final and its message says what to do next.',
    effect: 'read',
    capabilities: ['document:read'],
    inputSchema: () =>
      v.strictObject({
        question: v.optional(
          v.pipe(
            v.string(),
            v.minLength(1),
            v.maxLength(500),
            v.description('The question, one or two plain sentences. Required unless question_id is given')
          )
        ),
        choices: v.optional(
          v.pipe(
            v.array(
              v.strictObject({
                label: v.pipe(
                  v.string(),
                  v.minLength(1),
                  v.maxLength(80),
                  v.description('The choice in a few words')
                ),
                layer_id: v.optional(
                  v.pipe(
                    v.string(),
                    v.maxLength(128),
                    v.description('Layer to show as a small picture of the choice')
                  )
                ),
                svg: v.optional(
                  v.pipe(
                    v.string(),
                    v.maxLength(20000),
                    v.description(
                      'Small SVG picture of the choice, plain shapes only: no text, styles, images or links'
                    )
                  )
                )
              })
            ),
            v.minLength(2),
            v.maxLength(4),
            v.description('2 to 4 choices. Required unless question_id is given')
          )
        ),
        id: v.optional(
          v.pipe(v.string(), v.maxLength(128), v.description('Layer the question is about'))
        ),
        question_id: v.optional(
          v.pipe(
            v.string(),
            v.maxLength(64),
            v.description('A question of yours that still waits, from an earlier "waiting" answer')
          )
        ),
        ...automationTargetSchema
      }),
    execute: async () => fail(new Error('Asking the person needs the Pairdraw app'))
  },
  {
    // Rust only: the TS app's comments name no agent, so this shim declares the tool for the
    // manifest and never runs it.
    name: 'notes',
    description:
      'Read the notes people left on the canvas for you, answer them and mark them done. list gives the open notes for you, oldest first, each with its text, its replies, the layer and page it is on, and its state: "open", or "answered" while an agent wrote last. Do what a note asks, then call done with its note_id; text is an optional last reply. Use reply to ask back or say how it goes. Both sign with your name, and history(action: "undo") takes one back.',
    effect: 'write',
    capabilities: ['document:read', 'document:write'],
    inputSchema: () =>
      v.strictObject({
        action: v.pipe(v.picklist(['list', 'reply', 'done']), v.description('Notes action')),
        note_id: v.optional(v.pipe(v.string(), v.description('The note, for reply and done'))),
        text: v.optional(v.pipe(v.string(), v.description('Your reply; optional for done'))),
        all: v.optional(
          v.pipe(
            v.boolean(),
            v.description('For list: also the notes for nobody and for other agents')
          )
        ),
        ...automationTargetSchema
      }),
    execute: async () => fail(new Error('Notes for agents need the Pairdraw app'))
  }
]

// --- Create real McpServer over the consolidated surface ---

export interface ConsolidatedServerOptions {
  filesystemEnabled?: boolean
  scope?: 'document' | 'selection'
  runtime: ShimRuntime
}

const skillPromptArgsSchema = v.object({
  task: v.optional(
    v.pipe(v.string(), v.description('What to design or change, such as "a pricing page"'))
  )
})

export function createConsolidatedServer(options: ConsolidatedServerOptions): McpServerLike {
  const filesystemEnabled = options.filesystemEnabled ?? Boolean(options.runtime.mcpRoot)
  const scope = options.scope ?? 'document'
  const exposedTools = new Set(CONSOLIDATED_TOOLS.map((t) => t.name))
  const instructions = createConsolidatedInstructions({
    scope,
    filesystemEnabled,
    agentKind: 'mcp',
    exposedTools
  })

  const server = new McpServer({ name: 'pairdraw', version: MCP_VERSION }, { instructions })

  for (const spec of CONSOLIDATED_TOOLS) {
    const schema = spec.inputSchema(filesystemEnabled)
    const standard = toStandardJSONSchema(schema)
    // Disable SDK pre-validation so parseToolArgs formats every argument error identically.
    const passthroughSchema = {
      '~standard': { ...standard['~standard'], validate: (value: unknown) => ({ value }) }
    }
    server.registerTool(
      spec.name,
      {
        description: spec.description,
        inputSchema: passthroughSchema,
        annotations: {
          readOnlyHint: spec.effect === 'read',
          destructiveHint: spec.effect === 'write'
        },
        _meta: { 'pairdraw/capabilities': spec.capabilities }
      },
      async (rawArgs) => {
        const parsed = parseToolArgs(spec.name, schema, rawArgs) as Record<string, unknown>
        return spec.execute(parsed, options.runtime)
      }
    )
  }

  for (const path of SKILL_FILE_PATHS) {
    const file = SKILL_FILES[path]
    server.registerResource(
      `${SKILL_NAME}/${path}`,
      skillResourceURI(path),
      { title: file.title, description: file.description, mimeType: 'text/markdown' },
      (uri) => ({ contents: [{ uri: uri.href, mimeType: 'text/markdown', text: file.text }] })
    )
  }

  server.registerPrompt(
    'design',
    {
      title: 'Design with Pairdraw',
      description:
        'Load the Pairdraw skill and design authoring reference, optionally with a design task.',
      argsSchema: toStandardJSONSchema(skillPromptArgsSchema)
    },
    ({ task }) => ({
      description: SKILL_FILES['SKILL.md'].description,
      messages: [
        ...SKILL_FILE_PATHS.map((path) => ({
          role: 'user' as const,
          content: {
            type: 'text' as const,
            text: `<!-- ${SKILL_NAME}/${SKILL_FILES[path].path} -->\n\n${SKILL_FILES[path].text}`
          }
        })),
        {
          role: 'user' as const,
          content: {
            type: 'text' as const,
            text: task?.trim()
              ? `Follow the Pairdraw skill above and use the pairdraw tools for this task: ${task.trim()}`
              : 'Follow the Pairdraw skill above whenever you use the pairdraw tools in this conversation.'
          }
        }
      ]
    })
  )

  return server
}
