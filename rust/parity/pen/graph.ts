/**
 * Parity driver for the `.pen` adapter on the Rust SceneGraph (`packages/pen`): every S1, S3, S4
 * and S6 operation (`runGraphScriptWith` chained with `instanceOps`, then `variableOps`, as
 * `runInstancesScript` chains them) plus three of its own. The Rust counterpart is
 * `rust/pen-graph-rs`.
 *
 * - `parsePen {text}`: `parsePenDocument(text)`, the validated document as the codec writes it,
 *   or its `Error: Not a .pen document: ...`.
 * - `readPen {text, images?, fonts?, imports?}`: `buildPenGraph` on the script's own graph, so the
 *   document's layers and variables stay readable by the other operations and later edits and
 *   `writePen` see them. `buildPenGraph` makes its graph with `new SceneGraph()`, whose ids come
 *   from a process-wide counter that differs between runs; the steps below are its body,
 *   unchanged, on the script's graph, whose ids are the driver's counter (ADR-028: ids come from
 *   an injected source). `layout` and `icons` take functions and are left out, so layers keep
 *   their read sizes and icons are empty frames. `images` maps a URL to base64 bytes, `fonts` a
 *   bundled font's name to `{family, style}`, `imports` an alias to `{path, text}`. The result
 *   lists the warnings in order: `["unknownVariable", name]` and `["unknownNodeType", type]`.
 * - `writePen {}`: `writePenDocument(graph, options)` of the script's graph: `{text, warnings,
 *   details}`.
 *
 * Recorded under Node with `--node-arg=--conditions=bun` (workspace imports reach `src`), the
 * TypeScript loader and the id hook `rust/parity/ids/load.mjs`; `rust/pen-graph-rs/README.md`
 * has the full `record` and `gate` commands.
 */
import { toUint8Array } from 'js-base64'
import { readFileSync } from 'node:fs'

import { writeDesignMemory } from '../../../packages/scene-graph/src/design-memory/index.ts'
import type { FontFamilyStyle } from '../../../packages/scene-graph/src/font-style.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { writeStatusWorkflow } from '../../../packages/scene-graph/src/statuses/index.ts'
import {
  rekeyTokenSources,
  tokenSourcesPluginData
} from '../../../packages/scene-graph/src/token-sources/index.ts'
import { writeLibraryLinks } from '../../../packages/pen/src/document-libraries.ts'
import { lineNetwork, pathNetwork } from '../../../packages/pen/src/geometry.ts'
import { removeUnusedIconComponents } from '../../../packages/pen/src/icons.ts'
import { createImageStore } from '../../../packages/pen/src/images.ts'
import {
  importedDocument,
  type PenImport,
  type PenImports,
  withImports
} from '../../../packages/pen/src/imports.ts'
import { populateInstances } from '../../../packages/pen/src/instances.ts'
import { createLibraryRoots, markLibraryRoots } from '../../../packages/pen/src/library.ts'
import { createSceneNode, type Build } from '../../../packages/pen/src/nodes.ts'
import { placeLayers } from '../../../packages/pen/src/placement.ts'
import { parsePenDocument } from '../../../packages/pen/src/read.ts'
import type { PenDocument, PenNode } from '../../../packages/pen/src/schema.ts'
import { buildVarContext } from '../../../packages/pen/src/variables.ts'
import { type PenWriteWarning, writePenDocument } from '../../../packages/pen/src/write.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  runGraphScriptWith,
  text
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { variableOps } from '../scene-graph/variables.ts'

function record(op: Op, key: string): Record<string, unknown> {
  const value = op[key]
  if (value === undefined) return {}
  if (!isRecord(value)) throw new InvalidOpError(`"${key}" must be an object`)
  return value
}

function images(op: Op): Map<string, Uint8Array> {
  const files = new Map<string, Uint8Array>()
  for (const [url, data] of Object.entries(record(op, 'images'))) {
    if (typeof data !== 'string') throw new InvalidOpError('"images" values must be base64 text')
    files.set(url, toUint8Array(data))
  }
  return files
}

function fonts(op: Op): Map<string, FontFamilyStyle> {
  const map = new Map<string, FontFamilyStyle>()
  for (const [name, font] of Object.entries(record(op, 'fonts'))) {
    if (!isRecord(font) || typeof font.family !== 'string' || typeof font.style !== 'string')
      throw new InvalidOpError('"fonts" values must be {family, style} text')
    map.set(name, { family: font.family, style: font.style })
  }
  return map
}

function imports(op: Op): PenImports {
  const map = new Map<string, PenImport>()
  for (const [alias, entry] of Object.entries(record(op, 'imports'))) {
    if (!isRecord(entry) || typeof entry.path !== 'string' || typeof entry.text !== 'string')
      throw new InvalidOpError('"imports" values must be {path, text} text')
    map.set(alias, importedDocument(alias, entry.path, parsePenDocument(entry.text), new Map()))
  }
  return map
}

function collectComponents(nodes: PenNode[], components: Map<string, PenNode>): void {
  for (const node of nodes) {
    if (node.reusable) components.set(node.id, node)
    if (node.children) collectComponents(node.children, components)
  }
}

/** `drawAtFinalSize(build, false)` (read.ts): no layout, so icons are not redrawn. */
function drawAtFinalSize(build: Build): void {
  for (const [id, pen] of build.effective) {
    const node = build.graph.getNode(id)
    if (!node) continue
    if (pen.type === 'path') {
      const network = pathNetwork(pen, node.width, node.height)
      if (network) node.vectorNetwork = network
    } else if (pen.type === 'line' && node.type === 'VECTOR') {
      node.vectorNetwork = lineNetwork(node.width, node.height)
    }
  }
}

/** `buildPenGraph(doc, options)` (read.ts) without `layout` and `icons`, on `graph`. */
function buildOn(
  graph: SceneGraph,
  doc: PenDocument,
  options: {
    images: Map<string, Uint8Array>
    fonts: Map<string, FontFamilyStyle>
    imports: PenImports
    warn: (warning: [string, string]) => void
  }
): void {
  for (const page of graph.getPages(true)) {
    graph.deleteNode(page.id)
  }
  const build: Build = {
    graph,
    ctx: buildVarContext(graph, withImports(doc, options.imports), (name) =>
      options.warn(['unknownVariable', name])
    ),
    images: createImageStore(graph, options.images),
    shaders: undefined,
    icons: undefined,
    fonts: options.fonts,
    components: new Map(),
    effective: new Map(),
    instances: new Map(),
    placements: new Map(),
    groupIds: new Set(),
    iconComponents: new Map(),
    iconPageId: null,
    replaced: new Set(),
    onUnknownNodeType: (type) => options.warn(['unknownNodeType', type])
  }
  collectComponents(doc.children, build.components)
  for (const imported of options.imports.values())
    collectComponents(imported.doc.children, build.components)

  const page = graph.addPage(doc.name ?? doc.children[0]?.name ?? 'Page 1')
  for (const child of doc.children) createSceneNode(child, page.id, build)
  const libraryRoots = createLibraryRoots(doc, options.imports, build, createSceneNode)
  populateInstances(build)

  drawAtFinalSize(build)
  placeLayers(graph, build.placements, [...build.groupIds])
  removeUnusedIconComponents(build)
  markLibraryRoots(graph, libraryRoots)

  if (graph.getPages(true).length === 0) {
    graph.addPage('Page 1')
  }
  if (doc.tokenSources && doc.tokenSources.length > 0) {
    graph.updateNode(graph.rootId, {
      pluginData: tokenSourcesPluginData(graph, rekeyTokenSources(graph, doc.tokenSources))
    })
  }
  if (doc.designMemory) writeDesignMemory(graph, doc.designMemory)
  if (doc.statuses) writeStatusWorkflow(graph, doc.statuses)
  writeLibraryLinks(graph, doc)
}

const penOps: ExtraOps = (name, op, run) => {
  switch (name) {
    case 'parsePen':
      return encode(parsePenDocument(text(op, 'text')))
    case 'readPenPath': {
      // A native app opens a path, not a `File`: the bytes are read the way `File.text()` reads
      // them (UTF-8, BOM dropped, invalid sequences replaced), then parsed as `readPenFile` does.
      const path = text(op, 'path')
      const document = parsePenDocument(new TextDecoder().decode(readFileSync(path)))
      return encode(document)
    }
    case 'readPen': {
      const warnings: [string, string][] = []
      const options = { images: images(op), fonts: fonts(op), imports: imports(op) }
      const doc = parsePenDocument(text(op, 'text'))
      buildOn(run.graph, doc, { ...options, warn: (warning) => warnings.push(warning) })
      return encode(warnings)
    }
    case 'writePen': {
      const warnings: string[] = []
      const details: PenWriteWarning[] = []
      const written = writePenDocument(run.graph, { warnings, warningDetails: details })
      return encode({ text: written, warnings, details })
    }
    default:
      return instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** The id session the reader's own `generateId()` calls mint in, from the first id of a script. */
const PEN_ID_SESSION = 2

/**
 * Runs `script` with the S1, S3 and `.pen` operations on a fresh graph; see the file comment.
 * Under node with `rust/parity/ids/load.mjs`, the process-wide id minter starts again at
 * `2:1` first, so the variable, mode and replacement ids the reader mints are the same on every run.
 */
export function runPenScript(script: string): string {
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') reset(PEN_ID_SESSION)
  return runGraphScriptWith(script, penOps)
}
