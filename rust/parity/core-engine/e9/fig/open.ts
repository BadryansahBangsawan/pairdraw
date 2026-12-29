/**
 * `figOpenDocument` of the E9 driver (`../../e9.ts`): `readDocument` of a `.fig` file, the steps of
 * `parseFigFileMainThread` (`io/formats/fig/read.ts`) that touch the graph: `openReaderSession`
 * with its populate mode, the reader session registered for the graph, `normalizeSlotContentOwners`.
 * Font registration, the archive registries and the worker are not part of the graph. The result
 * is the graph as data (layers, variable tables, document fields, images and the schema as
 * digests), the reader diagnostics, the page manifest and the session checkpoint; a read that
 * throws is its error text. The opened graph is kept under `name` for later operations.
 */
import { createHash } from 'node:crypto'

import type { SceneGraph } from '../../../../../packages/scene-graph/src/graph.ts'
import { encodeNode } from '../../../scene-graph/core.ts'
import { encode } from '../../../scene-graph/core/codec.ts'
import { InvalidOpError, type Op, optionalText, text } from '../../../scene-graph/core.ts'
import {
  normalizeSlotContentOwners,
  readerDiagnostics,
  registerReaderSession
} from '../../../../../packages/core/src/kiwi/fig/session/document-state.ts'
import { openReaderSession } from '../../../../../packages/core/src/kiwi/fig/session/reader.ts'
import { fileOf } from './io.ts'

export type OpenedFig = { graph: SceneGraph; reader: ReturnType<typeof openReaderSession> }

const opened = new Map<string, OpenedFig>()

export function resetOpened(): void {
  opened.clear()
}

export function openedNamed(name: string): OpenedFig {
  const found = opened.get(name)
  if (!found) throw new InvalidOpError(`no opened document "${name}"`)
  return found
}

const digest = (bytes: Uint8Array) => ({
  size: bytes.length,
  sha256: createHash('sha256').update(bytes).digest('hex')
})

/** An opened graph as data: `tables` is the variable state the driver's own dump gives. */
export function figGraphDump(graph: SceneGraph, tables: string): string {
  const nodes = [...graph.nodes.values()].map(encodeNode)
  const images = Object.fromEntries([...graph.images].map(([hash, bytes]) => [hash, digest(bytes)]))
  const state = encode({
    instanceIndex: graph.instanceIndex,
    connectorIds: graph.connectorIds,
    images,
    figKiwiVersion: graph.figKiwiVersion,
    figSchemaDeflated: graph.figSchemaDeflated ? digest(graph.figSchemaDeflated) : null,
    documentColorSpace: graph.documentColorSpace,
    documentKind: graph.documentKind,
    annotationCategories: graph.annotationCategories,
    enabledLibraries: graph.enabledLibraries
  })
  return `{"rootId":${encode(graph.rootId)},"nodes":[${nodes.join(',')}],"tables":${tables},"state":${state}}`
}

export type Populate = 'all' | 'first-page' | 'none'

export function populateOf(op: Op, fallback: Populate): Populate {
  const value = optionalText(op, 'populate') ?? fallback
  if (value !== 'all' && value !== 'first-page' && value !== 'none')
    throw new InvalidOpError('"populate" must be all, first-page or none')
  return value
}

/** Opens the file as `parseFigFileMainThread` does and returns its result as data. */
export function openFigDocument(
  op: Op,
  fallback: Populate,
  tablesOf: (graph: SceneGraph) => string
): string {
  const populate = populateOf(op, fallback)
  const bytes = fileOf(op)
  const name = optionalText(op, 'name') ?? 'doc'
  let reader: ReturnType<typeof openReaderSession>
  try {
    const buffer = bytes.slice().buffer
    reader = openReaderSession(buffer, populate)
    registerReaderSession(buffer, reader.session, reader.diagnostics)
    normalizeSlotContentOwners(reader.graph)
  } catch (error) {
    return `{"error":${encode(String(error))}}`
  }
  opened.set(name, { graph: reader.graph, reader })
  return `{"graph":${figGraphDump(reader.graph, tablesOf(reader.graph))},"diagnostics":${encode(readerDiagnostics(reader.graph))},"pages":${encode(reader.pages)},"checkpoint":${encode(reader.checkpoint())}}`
}

/**
 * `figPopulatePage`: loads one more page of an opened document (`reader.populate(pageId)`, the
 * `sourceId` a page's id in the file), and returns the graph, diagnostics and checkpoint as they stand. A
 * load that throws is its error text; the load rolled the graph back, and this op reads nothing
 * more of it.
 */
export function populateFigPage(op: Op, tablesOf: (graph: SceneGraph) => string): string {
  const name = optionalText(op, 'name') ?? 'doc'
  const sourceId = text(op, 'sourceId')
  const { graph, reader } = openedNamed(name)
  let populated: boolean
  try {
    const pageId = reader.session.graphPageId(sourceId) ?? sourceId
    populated = reader.populate(pageId).populated
  } catch (error) {
    return `{"error":${encode(String(error))}}`
  }
  return `{"populated":${populated},"graph":${figGraphDump(graph, tablesOf(graph))},"diagnostics":${encode(readerDiagnostics(graph))},"checkpoint":${encode(reader.checkpoint())}}`
}
