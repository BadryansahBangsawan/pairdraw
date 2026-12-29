/**
 * Parity driver root for slice E9a of the Rust Core engine (`MAP.md` row 2.1): the document IO the
 * headless TS editor runs for `.fig`, `.pen` and design tokens (`io/registry.ts`, `io/formats.ts`,
 * `io/formats/fig/`, `io/formats/pen/`, `io/subgraph.ts`, `io/formats/design-tokens/`,
 * `kiwi/fig/session/archive/changes.ts`), chained after every E1 operation (`editor/ops.ts`). The
 * Rust counterpart is `rust/core-editor-e9-rs` on `rust/shared/core-editor` (`src/e9/`).
 *
 * Operations:
 * - Registry (`IORegistry` over `BUILTIN_IO_FORMATS`; `ids`, optional on each, picks and orders the
 *   adapters the registry holds, by id): `ioFormats` (every adapter's data), `ioGetFormat` (`id`),
 *   `ioFind` (`kind`: reader, writer, readable, writable, export; `name`, `mime`, `scope`),
 *   `ioReadDocument` (`name`, `mime`, `data`: the file's text, `files`: name to base64 for
 *   `readAsset` and `openImport`), `ioWriteDocument` (`format`), `ioExportContent` (`format`).
 * - `.fig` helpers: `figThumbnailPageId` (`pages`), `figCompression`, `figCompressionLevel`,
 *   `figApplyDocumentPluginData`.
 * - `.fig` files (`e9/fig-io.ts`): `figFile`, `figReadVerifiedArchive`, `figReadArchiveParts`,
 *   `figParseBuffer`, `figRecordPages`.
 *
 * Reading and writing run on the script's own graph, as the `.pen` driver's `readPen` does
 * (ADR-027): `buildPenGraph` makes its own graph with the process-wide id counter, so the steps of
 * the adapter's body are repeated here on the script's graph.
 */
import { dirname, isAbsolute, join } from 'pathe'

import { toUint8Array } from 'js-base64'

import {
  extractExportGraph,
  extractPageContext,
  findPageChildId,
  findPageId,
  type ExtractOptions
} from '../../../../packages/core/src/io/subgraph.ts'
import { decodeVariableToken } from '../../../../packages/core/src/io/formats/design-tokens/decode.ts'
import {
  defaultTokenImportOptions,
  planTokenImport,
  type TokenImportOptions
} from '../../../../packages/core/src/io/formats/design-tokens/plan/index.ts'
import { countTokenImportChanges } from '../../../../packages/core/src/io/formats/design-tokens/plan/changes.ts'
import {
  applyTokenImport,
  importTokensIntoGraph,
  type TokenImportTarget
} from '../../../../packages/core/src/io/formats/design-tokens/apply.ts'
import {
  designSystemStylesheets,
  importDesignSystemFiles,
  readDesignSystemStylesheet,
  type DesignSystemFolder,
  type DesignSystemIssue,
  type DesignSystemSourceFile
} from '../../../../packages/core/src/io/formats/design-tokens/project.ts'
import type {
  DesignTokenBundle,
  ReadToken
} from '../../../../packages/core/src/io/formats/design-tokens/read.ts'
import type { ExportTarget } from '../../../../packages/core/src/io/types.ts'
import { encodeNode } from '../../scene-graph/core.ts'
import { variableOps } from '../../scene-graph/variables.ts'
import { writeDesignMemory } from '../../../../packages/scene-graph/src/design-memory/index.ts'
import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { randomHex } from '../../../../packages/scene-graph/src/random.ts'
import { writeStatusWorkflow } from '../../../../packages/scene-graph/src/statuses/index.ts'
import {
  rekeyTokenSources,
  tokenSourcesPluginData
} from '../../../../packages/scene-graph/src/token-sources/index.ts'
import { isDataURL, parseImportedImageURL, penAssets } from '../../../../packages/pen/src/assets.ts'
import { writeLibraryLinks } from '../../../../packages/pen/src/document-libraries.ts'
import { lineNetwork, pathNetwork } from '../../../../packages/pen/src/geometry.ts'
import { removeUnusedIconComponents } from '../../../../packages/pen/src/icons.ts'
import { createImageStore } from '../../../../packages/pen/src/images.ts'
import {
  importedDocument,
  type PenImport,
  type PenImports,
  withImports
} from '../../../../packages/pen/src/imports.ts'
import { inAncestorThemes, populateInstances } from '../../../../packages/pen/src/instances.ts'
import {
  createLibraryRoots,
  markLibraryRoots,
  withUsedImports
} from '../../../../packages/pen/src/library.ts'
import { createSceneNode, type Build, redrawIconAtLaidOutSize } from '../../../../packages/pen/src/nodes.ts'
import { placeLayers } from '../../../../packages/pen/src/placement.ts'
import { parsePenDocument } from '../../../../packages/pen/src/read.ts'
import type { PenDocument, PenNode } from '../../../../packages/pen/src/schema.ts'
import { buildVarContext } from '../../../../packages/pen/src/variables.ts'
import { type PenWriteWarning, writePenDocument } from '../../../../packages/pen/src/write.ts'
import { encode, isRecord } from '../../scene-graph/core/codec.ts'
import {
  InvalidOpError,
  type Op,
  optionalText,
  text
} from '../../scene-graph/core.ts'
import { layoutAuthoredNodes } from '../../../../packages/core/src/layout.ts'
import { figThumbnailPageId } from '../../../../packages/core/src/io/formats/fig/thumbnail-page.ts'
import {
  figCompressionLevel,
  figCompressionOf
} from '../../../../packages/core/src/io/formats/fig/compression.ts'
import { applyDocumentPluginData } from '../../../../packages/core/src/io/formats/fig/document-metadata.ts'
import { BUILTIN_IO_FORMATS } from '../../../../packages/core/src/io/formats.ts'
import { IORegistry } from '../../../../packages/core/src/io/registry.ts'
import type {
  ExportResult,
  IOFormatAdapter,
  ReadDocumentWarning
} from '../../../../packages/core/src/io/types.ts'
import { createSVGNodes } from '../../../../packages/core/src/io/formats/svg/import.ts'
import { svgToVectorPaths } from '../../../../packages/core/src/vector/vectorize/svg/to-vectors.ts'
import { drawioToSceneGraph, sceneGraphToDrawIO } from '../../../../packages/core/src/io/formats/drawio/index.ts'
import type { DrawIOExportTarget } from '../../../../packages/core/src/io/formats/drawio/export.ts'
import { writeDrawIOFile } from '../../../../packages/drawio/src/write.ts'
import type { DrawIOFile } from '../../../../packages/drawio/src/model.ts'
import {
  drawioWriteWarningText,
  drawioWriteWarnings
} from '../../../../packages/core/src/io/formats/drawio/warnings.ts'
import { parseDrawIOFile } from '../../../../packages/drawio/src/read.ts'
import { readDrawIOBytes } from '../../../../packages/drawio/src/index.ts'
import { runEditorScriptWith, type SliceOps } from '../editor/ops.ts'
import { figOps, resetFigFiles } from './fig/io.ts'
import { deferHtml, htmlOps, pendingHtml, settleHtml } from './html.ts'
import {
  htmlToDesignDocument,
  tailwindHTMLToDesignDocument
} from '../../../../packages/dom-css/src/import/html.ts'
import { resolveFontFamilyStack } from '../../../../packages/dom-css/src/import/fonts.ts'
import { createHeadlessCSSRuntime } from '../../../../packages/dom-css/src/runtime/headless/runtime.ts'
import { sceneGraphFromStyledHTML } from '../../../../packages/core/src/io/formats/html/layers.ts'
import { readCodeDocument } from '../../../../packages/core/src/io/formats/code/read.ts'
import { openFigDocument, populateFigPage, resetOpened } from './fig/open.ts'
import {
  editPatchable,
  openPatchable,
  recordPatchOp,
  resetPatchable,
  savePatchable
} from './fig/patch.ts'
import { deferFigWrite, pendingWrites, settleFigWrites } from './fig/write.ts'

/** The adapters `ids` names, in its order, or every built-in one. */
function registryOf(op: Op): IORegistry {
  const ids = op.ids
  if (ids === undefined) return new IORegistry(BUILTIN_IO_FORMATS)
  if (!Array.isArray(ids) || !ids.every((id) => typeof id === 'string'))
    throw new InvalidOpError('"ids" must be a list of strings')
  const adapters: IOFormatAdapter[] = ids.map((id: string) => {
    const found = BUILTIN_IO_FORMATS.find((adapter) => adapter.id === id)
    if (!found) throw new InvalidOpError(`unknown format "${id}"`)
    return found
  })
  return new IORegistry(adapters)
}

/** What an adapter holds as data: every field but its functions, in a fixed key order. */
function adapterData(adapter: IOFormatAdapter): Record<string, unknown> {
  const data: Record<string, unknown> = {
    id: adapter.id,
    label: adapter.label,
    role: adapter.role,
    category: adapter.category,
    extensions: adapter.extensions,
    mimeTypes: adapter.mimeTypes,
    support: adapter.support
  }
  if (adapter.exportOptions !== undefined) data.exportOptions = adapter.exportOptions
  if (adapter.laysOutOnRead !== undefined) data.laysOutOnRead = adapter.laysOutOnRead
  data.hasMatcher = adapter.matchesFile !== undefined
  return data
}

const ids = (adapters: readonly IOFormatAdapter[]) => adapters.map((adapter) => adapter.id)

function ioFind(op: Op): string {
  const registry = registryOf(op)
  const kind = text(op, 'kind')
  switch (kind) {
    case 'reader':
      return encode(
        registry.findReader(text(op, 'name'), optionalText(op, 'mime'))?.id ?? null
      )
    case 'writer':
      return encode(registry.findWriter(text(op, 'name'))?.id ?? null)
    case 'readable':
      return encode(ids(registry.listReadableFormats()))
    case 'writable':
      return encode(ids(registry.listWritableFormats()))
    case 'export': {
      const scope = text(op, 'scope')
      if (scope !== 'document' && scope !== 'page' && scope !== 'selection' && scope !== 'node')
        return invalidScope()
      return encode(ids(registry.listExportFormats(scope)))
    }
    default:
      return invalidKind()
  }
}

function invalidScope(): never {
  throw new InvalidOpError('"scope" must be document, page, selection or node')
}

function invalidKind(): never {
  throw new InvalidOpError('"kind" must be reader, writer, readable, writable or export')
}

// --- `.pen` readDocument on the script's graph ---------------------------------------------------
// The adapter (`io/formats/pen/index.ts`) awaits only what the host gives it; here the host is the
// op's own tables, so its steps run in order without awaiting, on the script's graph.

/** What a host gives a document it reads: `ReadDocumentInput` as data. */
interface HostInput {
  name?: string
  data: Uint8Array
  /** `readAsset`: a file's base64, or null for one that fails; absent when the host has none. */
  files?: Record<string, string | null>
  /** `openImport`: the document a path names, or null/absent for one it cannot open. */
  imports?: Record<string, HostInput | null>
}

function hostInput(raw: unknown, where: string): HostInput {
  const bad = (what: string) => new InvalidOpError(`${where} ${what}`)
  if (!isRecord(raw)) throw bad('must be an object')
  const input: HostInput = { data: new Uint8Array() }
  if (raw.name !== undefined) {
    if (typeof raw.name !== 'string') throw bad('.name must be a string')
    input.name = raw.name
  }
  if (typeof raw.data !== 'string') throw bad('.data must be a string')
  input.data = new TextEncoder().encode(raw.data)
  if (raw.files !== undefined) {
    if (!isRecord(raw.files)) throw bad('.files must be an object')
    input.files = {}
    for (const [path, data] of Object.entries(raw.files)) {
      if (data !== null && typeof data !== 'string') throw bad('.files values must be base64 text or null')
      input.files[path] = data
    }
  }
  if (raw.imports !== undefined) {
    if (!isRecord(raw.imports)) throw bad('.imports must be an object')
    input.imports = {}
    for (const [path, entry] of Object.entries(raw.imports))
      input.imports[path] = entry === null ? null : hostInput(entry, `${where}.imports["${path}"]`)
  }
  return input
}

/** `input.readAsset?.(path) ?? null`, with a failing read as null (`loadPenFile`'s catch). */
function readAsset(input: HostInput, path: string): Uint8Array | null {
  if (input.files === undefined) return null
  const data = Object.hasOwn(input.files, path) ? input.files[path] : undefined
  if (typeof data !== 'string') return null
  try {
    return toUint8Array(data)
  } catch {
    return null
  }
}

/** `input.openImport?.(path).catch(() => null)`: undefined without `openImport`. */
function openImport(input: HostInput, path: string): HostInput | null {
  const found = input.imports && Object.hasOwn(input.imports, path) ? input.imports[path] : null
  return found ?? null
}

interface OpenedImport {
  input: HostInput
  imports: ReadonlyMap<string, OpenedImport>
}

type UnresolvedReason = 'no-file-access' | 'unreadable'

class UnresolvedImports {
  readonly paths: Record<UnresolvedReason, Set<string>> = {
    'no-file-access': new Set(),
    unreadable: new Set()
  }
  add(reason: UnresolvedReason, path: string): void {
    this.paths[reason].add(path)
  }
  warnings(): ReadDocumentWarning[] {
    return (['no-file-access', 'unreadable'] as const).flatMap((reason) =>
      this.paths[reason].size > 0
        ? [{ kind: 'unresolved-imports' as const, reason, paths: [...this.paths[reason]] }]
        : []
    )
  }
}

function parseImported(input: HostInput): PenDocument | null {
  try {
    return parsePenDocument(new TextDecoder().decode(input.data))
  } catch {
    return null
  }
}

interface ImportRead {
  unresolved: UnresolvedImports
  opened: Map<string, { input: HostInput; doc: PenDocument } | null>
  loaded: Map<string, { imports: Map<string, PenImport>; opened: Map<string, OpenedImport> }>
}

const MAX_IMPORT_DEPTH = 16

function importPath(at: string, path: string): string {
  return at === '' || isAbsolute(path) ? path : join(dirname(at), path)
}

function loadImports(
  doc: PenDocument,
  input: HostInput,
  read: ImportRead,
  at: string,
  reading: ReadonlySet<string>
) {
  const loaded = { imports: new Map<string, PenImport>(), opened: new Map<string, OpenedImport>() }
  for (const [alias, path] of Object.entries(doc.imports ?? {})) {
    const shown = importPath(at, path)
    if (!input.imports) {
      read.unresolved.add('no-file-access', shown)
      continue
    }
    if (reading.size > MAX_IMPORT_DEPTH) continue
    let opened = read.opened.get(shown)
    if (opened === undefined) {
      const given = openImport(input, path)
      const parsed = given ? parseImported(given) : null
      opened = given && parsed ? { input: given, doc: parsed } : null
      read.opened.set(shown, opened)
    }
    if (!opened) {
      read.unresolved.add('unreadable', shown)
      continue
    }
    const name = opened.input.name ?? shown
    if (reading.has(name)) continue
    let nested = read.loaded.get(name)
    if (!nested) {
      nested = loadImports(opened.doc, opened.input, read, shown, new Set([...reading, name]))
      read.loaded.set(name, nested)
    }
    loaded.imports.set(alias, importedDocument(alias, path, opened.doc, nested.imports))
    loaded.opened.set(alias, { input: opened.input, imports: nested.opened })
  }
  return loaded
}

function readImportedImage(
  opened: ReadonlyMap<string, OpenedImport>,
  url: string
): Uint8Array | null {
  const parsed = parseImportedImageURL(url)
  const source = parsed ? opened.get(parsed.alias) : undefined
  if (!parsed || !source) return null
  if (parseImportedImageURL(parsed.url)) return readImportedImage(source.imports, parsed.url)
  return readAsset(source.input, parsed.url)
}

function decodeAssetPath(url: string): string {
  return url
    .split('/')
    .map((segment) => {
      let decoded: string
      try {
        decoded = decodeURIComponent(segment)
      } catch {
        return segment
      }
      if (decoded === '.' || decoded === '..') return segment
      return decoded.replaceAll('/', '%2F').replaceAll('\\', '%5C')
    })
    .join('/')
}

/** The bytes of `input` with each `%XX` read as one, as the URL standard's percent-decode does. */
function percentDecode(input: string): number[] {
  const out: number[] = []
  for (let i = 0; i < input.length; i++) {
    const hex = input.slice(i + 1, i + 3)
    if (input[i] === '%' && /^[0-9a-fA-F]{2}$/.test(hex)) {
      out.push(Number.parseInt(hex, 16))
      i += 2
    } else out.push(input.charCodeAt(i) & 0xff)
  }
  return out
}

/**
 * The bytes a `data:` URL carries, as `fetch(new URL(url))` gives them (the fetch standard's data
 * URL processor): percent-decoded, and decoded again as forgiving base64 where the media type ends
 * in `;base64`; null where `fetch` fails.
 */
function dataURLBytes(url: string): Uint8Array | null {
  let parsed: URL
  try {
    parsed = new URL(url)
  } catch {
    return null
  }
  const body = parsed.href.slice('data:'.length).split('#')[0]
  const comma = body.indexOf(',')
  if (comma < 0) return null
  const mediaType = body.slice(0, comma).replace(/^[\t\n\f\r ]+|[\t\n\f\r ]+$/g, '')
  const decoded = percentDecode(body.slice(comma + 1))
  if (!/;[ ]*base64$/i.test(mediaType)) return Uint8Array.from(decoded)
  let text = String.fromCharCode(...decoded).replaceAll(/[\t\n\f\r ]/g, '')
  if (text.length % 4 === 0) text = text.replace(/={1,2}$/, '')
  if (text.length % 4 === 1 || !/^[A-Za-z0-9+/]*$/.test(text)) return null
  return new Uint8Array(Buffer.from(text, 'base64'))
}

function loadPenFile(
  url: string,
  input: HostInput,
  opened: ReadonlyMap<string, OpenedImport>
): Uint8Array | null {
  if (parseImportedImageURL(url)) return readImportedImage(opened, url)
  if (!isDataURL(url)) return readAsset(input, decodeAssetPath(url))
  return dataURLBytes(url)
}

function collectComponents(nodes: PenNode[], components: Map<string, PenNode>): void {
  for (const node of nodes) {
    if (node.reusable) components.set(node.id, node)
    if (node.children) collectComponents(node.children, components)
  }
}

function groupsInFlow(graph: SceneGraph, groupIds: Iterable<string>): boolean {
  for (const id of groupIds) {
    const group = graph.getNode(id)
    const parent = group?.parentId ? graph.getNode(group.parentId) : undefined
    if (parent && parent.layoutMode !== 'NONE') return true
  }
  return false
}

function drawAtFinalSize(build: Build, laidOut: boolean): void {
  for (const [id, pen] of build.effective) {
    const node = build.graph.getNode(id)
    if (!node) continue
    if (pen.type === 'path') {
      const network = pathNetwork(pen, node.width, node.height)
      if (network) node.vectorNetwork = network
    } else if (pen.type === 'line' && node.type === 'VECTOR') {
      node.vectorNetwork = lineNetwork(node.width, node.height)
    } else if (pen.type === 'icon' && laidOut) {
      inAncestorThemes(build, node, () => {
        const leave = pen.theme ? build.ctx.enterTheme(pen.theme) : undefined
        try {
          redrawIconAtLaidOutSize(node, pen, build)
        } finally {
          leave?.()
        }
      })
    }
  }
}

const WARNING_NAMES = 10

function warningList(
  kind: 'unknown-variable' | 'missing-image' | 'unknown-node',
  field: 'names' | 'urls' | 'types',
  names: ReadonlySet<string>
): ReadDocumentWarning[] {
  return names.size > 0
    ? [{ kind, [field]: [...names].slice(0, WARNING_NAMES) } as ReadDocumentWarning]
    : []
}

/** `penFormat.readDocument(input)` (`io/formats/pen/index.ts`) on `graph`, which it builds on. */
function readPenDocumentOn(graph: SceneGraph, input: HostInput): ReadDocumentWarning[] {
  const doc = parsePenDocument(new TextDecoder().decode(input.data))
  const unresolved = new UnresolvedImports()
  const unknownVariables = new Set<string>()
  const unknownNodes = new Set<string>()
  const read: ImportRead = { unresolved, opened: new Map(), loaded: new Map() }
  const { imports, opened } = loadImports(doc, input, read, '', new Set([input.name ?? '']))
  const importsIncomplete = unresolved.warnings().length > 0
  const assets = penAssets(withUsedImports(doc, imports))
  const images = new Map<string, Uint8Array>()
  const missing = new Set<string>()
  for (const url of assets.images) {
    const bytes = loadPenFile(url, input, opened)
    if (bytes) images.set(url, bytes)
    else missing.add(url)
  }
  // `buildPenGraph`'s body, on `graph`: `layout` is the adapter's `layoutAuthoredNodes`; icons
  // come from a provider with none, so every icon draws nothing; no bundled font is readable.
  for (const page of graph.getPages(true)) graph.deleteNode(page.id)
  const build: Build = {
    graph,
    ctx: buildVarContext(graph, withImports(doc, imports), (name) => {
      if (name.includes(':') && importsIncomplete) return
      unknownVariables.add(name)
    }),
    images: createImageStore(graph, images),
    shaders: new Map(),
    icons: { draw: () => false },
    fonts: new Map(),
    components: new Map(),
    effective: new Map(),
    instances: new Map(),
    placements: new Map(),
    groupIds: new Set(),
    iconComponents: new Map(),
    iconPageId: null,
    replaced: new Set(),
    onUnknownNodeType: (type) => unknownNodes.add(type)
  }
  const layout = (target: SceneGraph) =>
    layoutAuthoredNodes(
      target,
      target.getPages(true).map((page) => page.id)
    )
  collectComponents(doc.children, build.components)
  for (const imported of imports.values())
    collectComponents(imported.doc.children, build.components)
  const page = graph.addPage(doc.name ?? doc.children[0]?.name ?? 'Page 1')
  for (const child of doc.children) createSceneNode(child, page.id, build)
  const libraryRoots = createLibraryRoots(doc, imports, build, createSceneNode)
  populateInstances(build)
  layout(graph)
  drawAtFinalSize(build, true)
  placeLayers(graph, build.placements, [...build.groupIds])
  if (groupsInFlow(graph, build.groupIds)) {
    layout(graph)
    drawAtFinalSize(build, true)
  }
  removeUnusedIconComponents(build)
  markLibraryRoots(graph, libraryRoots)
  if (graph.getPages(true).length === 0) graph.addPage('Page 1')
  if (doc.tokenSources && doc.tokenSources.length > 0) {
    graph.updateNode(graph.rootId, {
      pluginData: tokenSourcesPluginData(graph, rekeyTokenSources(graph, doc.tokenSources))
    })
  }
  if (doc.designMemory) writeDesignMemory(graph, doc.designMemory)
  if (doc.statuses) writeStatusWorkflow(graph, doc.statuses)
  writeLibraryLinks(graph, doc)
  return [
    ...unresolved.warnings(),
    ...warningList('unknown-variable', 'names', unknownVariables),
    ...warningList('missing-image', 'urls', missing),
    ...warningList('unknown-node', 'types', unknownNodes)
  ]
}

/** `penFormat.writeDocument(graph)` (`io/formats/pen/index.ts`). */
function writePenDocumentOf(graph: SceneGraph): ExportResult {
  const warnings: string[] = []
  const warningDetails: PenWriteWarning[] = []
  const data = writePenDocument(graph, { warnings, warningDetails })
  const written: ExportResult = {
    format: 'pen',
    mimeType: 'application/json',
    extension: 'pen',
    data,
    encoding: 'utf8'
  }
  if (warningDetails.length === 0) return written
  return { ...written, warnings, warningDetails }
}

/** The edits a `drawioWrite` on `data` takes before writing, as the editor's own commands. */
function applyDrawioEdits(graph: SceneGraph, edits: unknown): void {
  if (edits === undefined) return
  if (!Array.isArray(edits)) throw new InvalidOpError('"edits" must be a list of {op}')
  for (const edit of edits) {
    const kind = (edit as { op?: unknown }).op
    switch (kind) {
      case 'update': {
        const changes = (edit as { changes?: unknown }).changes
        if (changes === undefined) throw new InvalidOpError('edit "update" needs "changes"')
        graph.updateNode(
          text(edit as Op, 'id'),
          changes as Parameters<SceneGraph['updateNode']>[1]
        )
        break
      }
      case 'delete':
        graph.deleteNode(text(edit as Op, 'id'))
        break
      case 'create':
        graph.createNode(
          text(edit as Op, 'type') as Parameters<SceneGraph['createNode']>[0],
          text(edit as Op, 'parentId'),
          ((edit as { fields?: unknown }).fields ?? {}) as Parameters<SceneGraph['createNode']>[2]
        )
        break
      case 'addPage':
        graph.addPage(text(edit as Op, 'name'))
        break
      default:
        throw new InvalidOpError('edit "op" must be update, delete, create or addPage')
    }
  }
}

function stringList(value: unknown, where: string): string[] {
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'string'))
    throw new InvalidOpError(`${where} must be a list of strings`)
  return value as string[]
}

/** The `DrawIOFile` shape `drawioWrite`'s `file` takes, with the paths both sides report. */
function expectShape(condition: unknown, path: string, what: string): asserts condition {
  if (!condition) throw new InvalidOpError(`${path}: expected ${what}`)
}

function validateStringMap(value: unknown, path: string): void {
  expectShape(isRecord(value), path, 'object of strings')
  for (const [key, entry] of Object.entries(value))
    expectShape(typeof entry === 'string', `${path}.${key}`, 'string')
}

function validateDrawioPoint(value: unknown, path: string): void {
  expectShape(isRecord(value), path, 'a point')
  expectShape(typeof value.x === 'number', `${path}.x`, 'number')
  expectShape(typeof value.y === 'number', `${path}.y`, 'number')
}

function validateDrawioOptionalPoint(value: unknown, path: string): void {
  if (value !== null) validateDrawioPoint(value, path)
}

function validateDrawioGeometry(value: unknown, path: string): void {
  expectShape(isRecord(value), path, 'object')
  for (const key of ['x', 'y', 'width', 'height'] as const)
    expectShape(typeof value[key] === 'number', `${path}.${key}`, 'number')
  expectShape(typeof value.relative === 'boolean', `${path}.relative`, 'boolean')
  expectShape(Array.isArray(value.points), `${path}.points`, 'array')
  value.points.forEach((point, index) => validateDrawioPoint(point, `${path}.points[${index}]`))
  validateDrawioOptionalPoint(value.sourcePoint, `${path}.sourcePoint`)
  validateDrawioOptionalPoint(value.targetPoint, `${path}.targetPoint`)
  validateDrawioOptionalPoint(value.offset, `${path}.offset`)
}

function validateDrawioStyle(value: unknown, path: string): void {
  expectShape(isRecord(value), path, 'object')
  expectShape(Array.isArray(value.names), `${path}.names`, 'array of strings')
  value.names.forEach((name, index) =>
    expectShape(typeof name === 'string', `${path}.names[${index}]`, 'string')
  )
  validateStringMap(value.values, `${path}.values`)
}

function validateDrawioCell(value: unknown, path: string): void {
  expectShape(isRecord(value), path, 'object')
  expectShape(typeof value.id === 'string', `${path}.id`, 'string')
  expectShape(typeof value.parent === 'string', `${path}.parent`, 'string')
  expectShape(value.kind === 'vertex' || value.kind === 'edge', `${path}.kind`, '"vertex" or "edge"')
  expectShape(typeof value.value === 'string', `${path}.value`, 'string')
  validateDrawioStyle(value.style, `${path}.style`)
  validateDrawioGeometry(value.geometry, `${path}.geometry`)
  expectShape(typeof value.visible === 'boolean', `${path}.visible`, 'boolean')
  expectShape(value.source === null || typeof value.source === 'string', `${path}.source`, 'string or null')
  expectShape(value.target === null || typeof value.target === 'string', `${path}.target`, 'string or null')
  validateStringMap(value.attributes, `${path}.attributes`)
}

function validateDrawioLayer(value: unknown, path: string): void {
  expectShape(isRecord(value), path, 'object')
  expectShape(typeof value.id === 'string', `${path}.id`, 'string')
  expectShape(typeof value.name === 'string', `${path}.name`, 'string')
  expectShape(typeof value.visible === 'boolean', `${path}.visible`, 'boolean')
  expectShape(typeof value.locked === 'boolean', `${path}.locked`, 'boolean')
}

function validateDrawioFile(value: unknown): void {
  expectShape(isRecord(value), 'file', 'object')
  expectShape(Array.isArray(value.pages), 'file.pages', 'array')
  expectShape(Array.isArray(value.unreadable), 'file.unreadable', 'array of strings')
  value.unreadable.forEach((name, index) =>
    expectShape(typeof name === 'string', `file.unreadable[${index}]`, 'string')
  )
  value.pages.forEach((page, index) => {
    const path = `file.pages[${index}]`
    expectShape(isRecord(page), path, 'object')
    expectShape(typeof page.id === 'string', `${path}.id`, 'string')
    expectShape(typeof page.name === 'string', `${path}.name`, 'string')
    validateStringMap(page.attributes, `${path}.attributes`)
    expectShape(typeof page.rootId === 'string', `${path}.rootId`, 'string')
    expectShape(Array.isArray(page.layers), `${path}.layers`, 'array')
    page.layers.forEach((layer, i) => validateDrawioLayer(layer, `${path}.layers[${i}]`))
    expectShape(Array.isArray(page.cells), `${path}.cells`, 'array')
    page.cells.forEach((cell, i) => validateDrawioCell(cell, `${path}.cells[${i}]`))
  })
}

/** `op.target` as an `ExportTarget`: the scope and what it names; any other scope reads as the document. */
function exportTarget(op: Op): ExportTarget {
  const target = op.target
  if (!isRecord(target)) throw new InvalidOpError('"target" must be an object')
  if (typeof target.scope !== 'string') throw new InvalidOpError('"target.scope" must be a string')
  switch (target.scope) {
    case 'page':
      if (typeof target.pageId !== 'string') throw new InvalidOpError('"target.pageId" must be a string')
      return { scope: 'page', pageId: target.pageId }
    case 'selection':
      return { scope: 'selection', nodeIds: stringList(target.nodeIds, '"target.nodeIds"') }
    case 'node':
      if (typeof target.nodeId !== 'string') throw new InvalidOpError('"target.nodeId" must be a string')
      return { scope: 'node', nodeId: target.nodeId }
    default:
      return { scope: 'document' } as ExportTarget
  }
}

function extractOptions(op: Op): ExtractOptions {
  const options: ExtractOptions = {}
  if (op.componentSets === true) options.componentSets = true
  if (op.shareTables === true) options.shareTables = true
  return options
}

/** An extracted graph as data: its layers, tables and document fields, as the driver shows a graph. */
function graphDump(graph: SceneGraph, run: Parameters<SliceOps>[2]): string {
  const view = Object.create(run) as typeof run
  Object.defineProperty(view, 'graph', { value: graph })
  const tables = variableOps('variablesState', {}, view)
  const nodes = [...graph.nodes.values()].map(encodeNode)
  const state = encode({
    instanceIndex: graph.instanceIndex,
    connectorIds: graph.connectorIds,
    images: graph.images,
    figKiwiVersion: graph.figKiwiVersion,
    figSchemaDeflated: graph.figSchemaDeflated,
    documentColorSpace: graph.documentColorSpace,
    documentKind: graph.documentKind
  })
  return `{"rootId":${encode(graph.rootId)},"nodes":[${nodes.join(',')}],"tables":${tables},"state":${state}}`
}

/** The variable tables of `graph`, as the driver shows them. */
function tablesOf(graph: SceneGraph, run: Parameters<SliceOps>[2]): string {
  const view = Object.create(run) as typeof run
  Object.defineProperty(view, 'graph', { value: graph })
  return variableOps('variablesState', {}, view)
}

const isText = (value: unknown): value is string => typeof value === 'string'
const isOptionalText = (value: unknown): boolean => value === undefined || isText(value)
const isList = (value: unknown, check: (item: unknown) => boolean): boolean =>
  Array.isArray(value) && value.every(check)

function isReadToken(token: unknown): boolean {
  return (
    isRecord(token) &&
    isList(token.path, isText) &&
    isText(token.name) &&
    isOptionalText(token.type) &&
    isOptionalText(token.description) &&
    isRecord(token.extensions)
  )
}

/** A bundle as `readDesignTokens` returns one: the planner trusts its shape, so the driver checks it. */
function isBundle(bundle: unknown): boolean {
  return (
    isRecord(bundle) &&
    isList(
      bundle.collections,
      (collection) =>
        isRecord(collection) &&
        isText(collection.name) &&
        isOptionalText(collection.modeAttribute) &&
        isList(
          collection.modes,
          (mode) =>
            isRecord(mode) &&
            isText(mode.name) &&
            typeof mode.isDefault === 'boolean' &&
            isOptionalText(mode.condition) &&
            isList(mode.tokens, isReadToken)
        )
    ) &&
    isList(bundle.composites, isReadToken)
  )
}

function isChoice(choice: unknown, id: 'collectionId' | 'modeId'): boolean {
  if (!isRecord(choice)) return false
  if (choice.kind === 'skip') return true
  if (choice.kind === 'new') return isText(choice.name)
  return choice.kind === 'existing' && isText(choice[id])
}

function isImportOptions(options: unknown): boolean {
  return (
    isRecord(options) &&
    typeof options.addMissing === 'boolean' &&
    isList(
      options.collections,
      (choice) =>
        isRecord(choice) && isChoice(choice.target, 'collectionId') && isList(choice.modes, (mode) => isChoice(mode, 'modeId'))
    )
  )
}

function invalidTokenArg(key: 'bundle' | 'options'): never {
  throw new InvalidOpError(`"${key}" is not a design token ${key === 'bundle' ? 'bundle' : 'import options object'}`)
}

function bundleArg(op: Op): DesignTokenBundle {
  return isBundle(op.bundle) ? (op.bundle as unknown as DesignTokenBundle) : invalidTokenArg('bundle')
}

/** The options of a token import; styles are planned only when the step asks (`styles: true`) and the options do not disable them. */
function importOptions(op: Op): TokenImportOptions {
  if (!isImportOptions(op.options)) return invalidTokenArg('options')
  const options = op.options as TokenImportOptions
  return { ...options, styles: op.styles === true && options.styles !== false }
}

/** `graphTokenImportTarget` (apply.ts), the target a graph without history uses. */
function tokenImportTarget(graph: SceneGraph): TokenImportTarget {
  return {
    graph,
    addCollection: (name) => graph.createCollection(name),
    addMode: (collectionId, name) => graph.createMode(collectionId, name),
    renameMode: (collectionId, modeId, name) => graph.renameMode(collectionId, modeId, name),
    setDefaultMode: (collectionId, modeId) => graph.setDefaultMode(collectionId, modeId),
    setModeCondition: (collectionId, modeId, condition) => {
      graph.updateVariableCollection(collectionId, (collection) => {
        const mode = collection.modes.find((entry) => entry.modeId === modeId)
        if (mode) mode.condition = condition
      })
    },
    setModeAttribute: (collectionId, name) => {
      graph.updateVariableCollection(collectionId, (collection) => {
        collection.modeAttribute = name
      })
    },
    addVariable: (planned, collectionId) =>
      graph.createVariable(planned.name, planned.type, collectionId),
    setValue: (variableId, modeId, value) => {
      graph.updateVariable(variableId, (variable) => {
        variable.valuesByMode[modeId] = structuredClone(value)
      })
    },
    setTokenFields: (variableId, fields) => {
      graph.updateVariable(variableId, (variable) => {
        for (const [key, value] of Object.entries(fields))
          if (value === undefined) Reflect.deleteProperty(variable, key)
          else Object.assign(variable, { [key]: structuredClone(value) })
      })
    },
    addStyle: (style, fields) => {
      const node = graph.createNode(
        style.kind === 'TEXT' ? 'TEXT' : 'RECTANGLE',
        graph.getPages()[0]?.id ?? graph.rootId,
        { ...fields, sharedStyleType: style.kind, internalOnly: true }
      )
      node.source.id = `style:${randomHex(12)}`
      return node
    },
    updateNode: (nodeId, changes) => graph.updateNode(nodeId, changes),
    bindVariable: (nodeId, field, variableId) => graph.bindVariable(nodeId, field, variableId)
  }
}

const e9Ops: SliceOps = (name, op, run) => {
  switch (name) {
    case 'ioFormats':
      return encode(registryOf(op).listFormats().map(adapterData))
    case 'ioGetFormat': {
      const found = registryOf(op).getFormat(text(op, 'id'))
      return encode(found ? adapterData(found) : null)
    }
    case 'ioFind':
      return ioFind(op)
    case 'ioReadDocument': {
      const name = optionalText(op, 'name')
      const mime = optionalText(op, 'mime')
      const registry = registryOf(op)
      const reader = registry.findReader(name ?? '', mime)
      if (!reader?.readDocument) throw new Error(`Unsupported document format: ${name ?? 'unknown'}`)
      if (reader.id === 'fig')
        return `{"sourceFormat":"fig","opened":${openFigDocument(op, 'first-page', (graph) => tablesOf(graph, run))}}`
      if (reader.id !== 'pen') throw new InvalidOpError(`the driver reads .pen and .fig only, not ${reader.id}`)
      const input = hostInput({ ...op, name }, '"input"')
      const warnings = readPenDocumentOn(run.graph, input)
      return encode(warnings.length > 0 ? { sourceFormat: 'pen', warnings } : { sourceFormat: 'pen' })
    }
    case 'svgImport': {
      // `createSVGNodes(graph, parentId, source, options)` (`io/formats/svg/import.ts`), the import
      // `import_svg`, paste and `figma.createNodeFromSvg` run, on the script's graph.
      const source = text(op, 'source')
      const parentId = optionalText(op, 'parentId') ?? run.graph.getPages()[0].id
      const node = createSVGNodes(run.graph, parentId, source, {
        name: optionalText(op, 'name'),
        defaultColor: optionalText(op, 'defaultColor'),
        profile: optionalText(op, 'profile') as 'srgb' | 'display-p3' | undefined,
        x: typeof op.x === 'number' ? op.x : undefined,
        y: typeof op.y === 'number' ? op.y : undefined,
        keepEmpty: op.keepEmpty === true
      })
      return encode(node ? node.id : null)
    }
    case 'svgToVectorPaths': {
      // `svgToVectorPaths(svgText, bounds, options)` (`vector/vectorize/svg/to-vectors.ts`), the
      // vectorize service's apply path.
      const result = svgToVectorPaths(
        text(op, 'source'),
        {
          width: typeof op.width === 'number' ? op.width : Number.NaN,
          height: typeof op.height === 'number' ? op.height : Number.NaN
        },
        {
          defaultColor: optionalText(op, 'defaultColor'),
          preserveAspectRatio: op.preserveAspectRatio === true,
          profile: optionalText(op, 'profile') as 'srgb' | 'display-p3' | undefined
        }
      )
      return encode(result)
    }
    case 'ioReadPenFresh': {
      // `penFormat.readDocument` as the app runs it: `buildPenGraph` makes its own graph, whose
      // root, first page and every later id come from the one process-wide counter.
      const input = hostInput({ ...op, name: optionalText(op, 'name') }, '"input"')
      const graph = new SceneGraph()
      const warnings = readPenDocumentOn(graph, input)
      return `{"warnings":${encode(warnings)},"graph":${graphDump(graph, run)}}`
    }
    case 'figOpenDocument':
      return openFigDocument(op, 'all', (graph) => tablesOf(graph, run))
    case 'figPopulatePage':
      return populateFigPage(op, (graph) => tablesOf(graph, run))
    case 'figOpenPatchable':
      return openPatchable(op)
    case 'figPatchEdit':
      return editPatchable(op, run)
    case 'figPatchSave':
      return savePatchable(op, (graph) => tablesOf(graph, run))
    case 'figRecordPatch':
      return recordPatchOp(op)
    case 'ioWriteDocument': {
      const registry = registryOf(op)
      const adapter = registry.getFormat(text(op, 'format'))
      if (!adapter?.writeDocument)
        throw new Error(`Format does not support writeDocument: ${text(op, 'format')}`)
      if (adapter.id === 'fig') return deferFigWrite(adapter, op, run.graph)
      if (adapter.id === 'drawio') {
        // `drawioFormat.writeDocument(graph)` (`formats.ts:250`): the whole document, and what
        // draw.io cannot carry named as warnings beside it.
        const data = writeDrawIOFile(
          sceneGraphToDrawIO(run.graph, { pageIds: run.graph.getPages().map((page) => page.id) })
        )
        const details = drawioWriteWarnings(run.graph)
        return encode({
          format: 'drawio',
          mimeType: 'application/vnd.jgraph.mxfile',
          extension: 'drawio',
          data,
          encoding: 'utf8',
          ...(details.length > 0
            ? { warnings: details.map(drawioWriteWarningText), warningDetails: details }
            : {})
        })
      }
      if (adapter.id !== 'pen')
        throw new InvalidOpError(`the driver writes .pen and .fig only, not ${adapter.id}`)
      return encode(writePenDocumentOf(run.graph))
    }
    case 'ioExportContent': {
      const registry = registryOf(op)
      const adapter = registry.getFormat(text(op, 'format'))
      if (!adapter?.exportContent)
        throw new Error(`Format does not support exportContent: ${text(op, 'format')}`)
      throw new InvalidOpError(`the driver exports no format, not ${adapter.id}`)
    }
    case 'ioDecodeVariableToken':
      return encode(decodeVariableToken(op.token as ReadToken, op.profile as 'srgb' | 'display-p3'))
    case 'ioDefaultTokenImportOptions':
      return encode(
        defaultTokenImportOptions(run.graph, bundleArg(op))
      )
    case 'ioPlanTokenImport':
      return encode(
        planTokenImport(run.graph, bundleArg(op), importOptions(op))
      )
    case 'ioCountTokenImportChanges': {
      const bundle = bundleArg(op)
      return encode(
        countTokenImportChanges(run.graph, planTokenImport(run.graph, bundle, importOptions(op)))
      )
    }
    case 'ioApplyTokenImport': {
      const plan = planTokenImport(run.graph, bundleArg(op), importOptions(op))
      return encode(applyTokenImport(tokenImportTarget(run.graph), plan))
    }
    case 'ioImportTokensIntoGraph': {
      const plan = planTokenImport(run.graph, bundleArg(op), importOptions(op))
      const pageId = run.graph.getPages()[0]?.id ?? run.graph.rootId
      return encode(importTokensIntoGraph(run.graph, pageId, plan))
    }
    case 'ioImportDesignSystemFiles': {
      const folder = op.folder as DesignSystemFolder
      if (!folder || typeof folder !== 'object' || !Array.isArray(folder.files))
        throw new InvalidOpError('"folder" must be an object with files')
      return encode(importDesignSystemFiles(run.graph, folder))
    }
    case 'ioDesignSystemStylesheets': {
      const folder = op.folder as DesignSystemFolder
      if (!folder || typeof folder !== 'object' || !Array.isArray(folder.files))
        throw new InvalidOpError('"folder" must be an object with files')
      return encode(designSystemStylesheets(folder))
    }
    case 'ioReadDesignSystemStylesheet': {
      const file = op.file as DesignSystemSourceFile
      if (!file || typeof file !== 'object' || typeof file.path !== 'string' || typeof file.text !== 'string')
        throw new InvalidOpError('"file" must be an object with path and text')
      const issues = Array.isArray(op.issues) ? (op.issues as DesignSystemIssue[]) : []
      const bundle = readDesignSystemStylesheet(run.graph, file, issues)
      return encode({ bundle, issues })
    }
    case 'ioSetImage': {
      const bytes = op.bytes
      if (!Array.isArray(bytes) || bytes.some((b) => typeof b !== 'number'))
        throw new InvalidOpError('"bytes" must be a list of numbers')
      run.graph.images.set(text(op, 'hash'), Uint8Array.from(bytes as number[]))
      return encode(undefined)
    }
    case 'ioSetAnnotationCategories': {
      const categories = op.categories
      if (!Array.isArray(categories)) throw new InvalidOpError('"categories" must be a list')
      run.graph.annotationCategories = new Map(
        categories.map((category) => {
          if (!category || typeof category !== 'object')
            throw new InvalidOpError('"categories" must be a list of categories')
          const id = text(category as Record<string, unknown>, 'id')
          return [id, category] as const
        })
      ) as typeof run.graph.annotationCategories
      return encode(undefined)
    }
    case 'ioSetDocumentFields': {
      if (op.figKiwiVersion !== undefined) run.graph.figKiwiVersion = op.figKiwiVersion as number
      if (Array.isArray(op.figSchemaDeflated))
        run.graph.figSchemaDeflated = Uint8Array.from(op.figSchemaDeflated as number[])
      if (op.documentColorSpace !== undefined)
        run.graph.documentColorSpace = op.documentColorSpace as typeof run.graph.documentColorSpace
      if (op.documentKind !== undefined)
        run.graph.documentKind = op.documentKind as typeof run.graph.documentKind
      return encode(undefined)
    }
    case 'ioExtractExportGraph': {
      const extracted = extractExportGraph(run.graph, exportTarget(op))
      return `{"pageId":${encode(extracted.pageId)},"nodeIds":${encode(extracted.nodeIds)},"graph":${graphDump(extracted.graph, run)}}`
    }
    case 'htmlRead': {
      // `readHTMLDocument` on a new graph, as the headless editor runs it: style, build and lay
      // out. Deferred like `htmlStyled`, so its ids draw where the Rust op draws them: last.
      const html = text(op, 'html')
      const cssText = optionalText(op, 'cssText')
      const pageName = optionalText(op, 'pageName')
      const fonts = op.fonts === undefined ? undefined : stringList(op.fonts, '"fonts"')
      const tailwind =
        op.tailwind === undefined ? undefined : stringList(op.tailwind, '"tailwind"')
      return deferHtml(async () => {
        const styled = tailwind
          ? await tailwindHTMLToDesignDocument(html, tailwind, {
              css: cssText,
              runtime: createHeadlessCSSRuntime()
            })
          : await htmlToDesignDocument(html, {
              cssText,
              runtime: createHeadlessCSSRuntime()
            })
        const graph = sceneGraphFromStyledHTML(styled, {
          pageName,
          resolveFontFamily: fonts
            ? (stack) =>
                resolveFontFamilyStack(stack, {
                  isAvailable: (family) => fonts.includes(family)
                })
            : undefined
        })
        if (graph.getPages().every((page) => page.childIds.length === 0))
          throw new Error(
            'No layers found in this HTML document; check that it is HTML with visible content.'
          )
        return graphDump(graph, run)
      })
    }
    case 'codeRead': {
      // `readCodeDocument` on a new graph: the reader's tree and HTML styled by the headless CSS
      // runtime and the Tailwind compiler, built and laid out. Deferred like `htmlRead`.
      const code = text(op, 'code')
      const css = optionalText(op, 'css')
      const tokensCSS = optionalText(op, 'tokensCSS')
      const pageName = optionalText(op, 'pageName')
      const kind = optionalText(op, 'kind')
      if (kind !== undefined && kind !== 'jsx' && kind !== 'html')
        throw new InvalidOpError('"kind" must be "jsx" or "html"')
      if (op.tailwind !== undefined && typeof op.tailwind !== 'boolean')
        throw new InvalidOpError('"tailwind" must be a boolean')
      return deferHtml(async () => {
        const result = await readCodeDocument(code, {
          css,
          tokensCSS,
          pageName,
          kind: kind as 'jsx' | 'html' | undefined,
          tailwind: op.tailwind as boolean | undefined
        })
        return `{"graph":${graphDump(result.graph, run)},"report":${encode(result.report)},"kind":${encode(result.kind)}}`
      })
    }
    case 'drawioRead': {
      // `drawioFormat.readDocument` on a new graph: parse the file, build and lay out. `bytes`
      // (base64) reads a PNG or SVG export the way a written `.drawio` file is read.
      const file =
        op.bytes === undefined
          ? parseDrawIOFile(text(op, 'data'))
          : readDrawIOBytes(toUint8Array(text(op, 'bytes')))
      if (!file) throw new InvalidOpError('"data" is not a draw.io file')
      if (file.unreadable.length > 0)
        throw new Error(`Could not read the draw.io pages ${file.unreadable.join(', ')}`)
      const graph = drawioToSceneGraph(file)
      layoutAuthoredNodes(
        graph,
        graph.getPages().map((page) => page.id)
      )
      return graphDump(graph, run)
    }
    case 'drawioWrite': {
      // `write.ts` `writeDrawIOFile(sceneGraphToDrawIO(graph, target))`, and the file it writes
      // read back through the same parse and layout `drawioRead` runs. `file` writes a raw
      // `DrawIOFile` as the plain writer takes it; `data` reads a source file into a graph first,
      // with `edits` standing for the editor commands a user would run on it.
      if (op.file !== undefined) {
        validateDrawioFile(op.file)
        const text = writeDrawIOFile(op.file as DrawIOFile)
        return encode({ text, warnings: [], graph: null })
      }
      let graph: SceneGraph = run.graph
      if (op.data !== undefined) {
        const file = parseDrawIOFile(text(op, 'data'))
        if (!file) throw new InvalidOpError('"data" is not a draw.io file')
        if (file.unreadable.length > 0)
          throw new Error(`Could not read the draw.io pages ${file.unreadable.join(', ')}`)
        graph = drawioToSceneGraph(file)
        applyDrawioEdits(graph, op.edits)
        layoutAuthoredNodes(
          graph,
          graph.getPages().map((page) => page.id)
        )
      }
      const target: DrawIOExportTarget =
        op.pageIds !== undefined
          ? { pageIds: stringList(op.pageIds, '"pageIds"') }
          : op.pageId !== undefined
            ? {
                pageId: text(op, 'pageId'),
                nodeIds:
                  op.nodeIds === undefined ? undefined : stringList(op.nodeIds, '"nodeIds"')
              }
            : { pageIds: graph.getPages().map((page) => page.id) }
      const written = writeDrawIOFile(sceneGraphToDrawIO(graph, target))
      const warnings = drawioWriteWarnings(graph).map(drawioWriteWarningText)
      let back: string | null = null
      if (op.reread !== false) {
        const file = parseDrawIOFile(written)
        if (!file) throw new InvalidOpError('the written file does not read as a draw.io file')
        const reread = drawioToSceneGraph(file)
        layoutAuthoredNodes(
          reread,
          reread.getPages().map((page) => page.id)
        )
        back = graphDump(reread, run)
      }
      return encode({ text: written, warnings, graph: back })
    }
    case 'ioExtractPageContext': {
      const page = Array.isArray(op.pageId) ? stringList(op.pageId, '"pageId"') : text(op, 'pageId')
      const graph = extractPageContext(run.graph, page, stringList(op.nodeIds, '"nodeIds"'), extractOptions(op))
      return graphDump(graph, run)
    }
    case 'ioFindPageId':
      return encode(findPageId(run.graph, text(op, 'id')))
    case 'ioFindPageChildId':
      return encode(findPageChildId(run.graph, text(op, 'id')))
    case 'figThumbnailPageId': {
      const pages = op.pages
      const bad = () => new InvalidOpError('"pages" must be a list of {id, name}')
      if (!Array.isArray(pages)) throw bad()
      for (const page of pages) {
        if (typeof page !== 'object' || page === null) throw bad()
        if (typeof Reflect.get(page, 'id') !== 'string' || typeof Reflect.get(page, 'name') !== 'string')
          throw bad()
      }
      return encode(figThumbnailPageId(pages))
    }
    case 'figCompression':
      return encode(figCompressionOf(run.graph))
    case 'figCompressionLevel':
      return encode(figCompressionLevel(run.graph))
    case 'figApplyDocumentPluginData': {
      const change = {} as Record<string, unknown>
      applyDocumentPluginData(change as never, run.graph)
      return encode(change.pluginData)
    }
    default:
      return htmlOps(name, op) ?? figOps(name, op)
  }
}

/** Runs `script` on the E1 operations with this slice's after them. */
/** The id session the reader's own `generateId()` calls mint in (`pen/graph.ts`). */
const PEN_ID_SESSION = 2

export async function runEditorE9Script(script: string): Promise<string> {
  // The reader mints variable, mode and slot ids with the process-wide minter (`ids.ts`); under
  // `rust/parity/ids/load.mjs` it can start again, as `runPenScript` does (`pen/graph.ts`).
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') reset(PEN_ID_SESSION)
  resetFigFiles()
  resetOpened()
  resetPatchable()
  pendingWrites.length = 0
  pendingHtml.length = 0
  const out = runEditorScriptWith(script, e9Ops)
  return settleHtml(await settleFigWrites(out))
}
