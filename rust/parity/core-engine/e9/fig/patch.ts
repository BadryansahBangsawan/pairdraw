/**
 * Patched `.fig` export ops for the E9 driver (`../body.ts`):
 * - `figOpenPatchable`: opens a `.fig` with `parseFigFileMainThread`'s archive registration and
 *   change tracking (`localFigArchive`, `registerFigArchive`, `registerOriginalArchiveRequest`,
 *   `registerReaderSession`, `normalizeSlotContentOwners`, `releaseReaderRecords`).
 * - `figPatchEdit`: applies a list of graph edits to an opened patchable document.
 * - `figPatchSave`: writes the opened document through `exportFigFile` (taking the archive reuse
 *   or patched-write path), returning the decoded archive (ADR-031) and optionally the reopened
 *   graph dump.
 * - `figRecordPatch`: direct parity harness for `packages/fig/src/record-patch/**`,
 *   `renameFigArchive`, and `encodeFigFilePayload`.
 */
import { renameFigArchive } from '../../../../../packages/fig/src/archive.ts'
import {
  appendFigRecordBytes,
  figArchiveComponentUsePages,
  figComponentUsePages,
  figRecordBytes,
  patchFigMessage,
  patchFigRecords,
  type FigRecordPatch
} from '../../../../../packages/fig/src/record-patch/index.ts'
import type { NodeChange } from '../../../../../packages/kiwi/src/fig/codec.ts'
import type { SceneGraph } from '../../../../../packages/scene-graph/src/graph.ts'
import { exportFigFile } from '../../../../../packages/core/src/io/formats/fig/export/index.ts'
import { encodeFigFilePayload } from '../../../../../packages/core/src/io/formats/fig/export/payload.ts'
import { registerOriginalArchiveRequest } from '../../../../../packages/core/src/kiwi/fig/population/client.ts'
import {
  localFigArchive,
  registerFigArchive
} from '../../../../../packages/core/src/kiwi/fig/session/archive/access.ts'
import {
  normalizeSlotContentOwners,
  populateFigPage as populateStatePage,
  registerReaderSession,
  releaseReaderRecords
} from '../../../../../packages/core/src/kiwi/fig/session/document-state.ts'
import { openReaderSession } from '../../../../../packages/core/src/kiwi/fig/session/reader.ts'
import { decode, encode, isRecord } from '../../../scene-graph/core/codec.ts'
import { InvalidOpError, type Op, optionalText, text } from '../../../scene-graph/core.ts'
import { instanceOps } from '../../../scene-graph/instances.ts'
import { variableOps } from '../../../scene-graph/variables.ts'
import type { SliceOps } from '../../editor/ops.ts'
import { fileOf, parseBufferResult } from './io.ts'
import { figGraphDump, populateOf } from './open.ts'
import { pendingWrites } from './write.ts'

interface PatchableEntry {
  graph: SceneGraph
  reader: ReturnType<typeof openReaderSession>
}

const patchable = new Map<string, PatchableEntry>()

export function resetPatchable(): void {
  patchable.clear()
}

function patchableNamed(name: string): PatchableEntry {
  const found = patchable.get(name)
  if (!found) throw new InvalidOpError(`no patchable document "${name}"`)
  return found
}

export function openPatchable(op: Op): string {
  const populate = populateOf(op, 'all')
  const bytes = fileOf(op)
  const name = optionalText(op, 'name') ?? 'doc'
  let reader: ReturnType<typeof openReaderSession>
  try {
    const buffer = bytes.slice().buffer
    reader = openReaderSession(buffer, populate)
    const archiveInfo = reader.session.archiveRecordInfo()
    const archive = localFigArchive(buffer, () => archiveInfo)
    registerFigArchive(reader.graph, archive)
    registerOriginalArchiveRequest(reader.graph, () => archive.original())
    registerReaderSession(buffer, reader.session, reader.diagnostics)
    normalizeSlotContentOwners(reader.graph)
    if (populate === 'all') releaseReaderRecords(reader.graph)
  } catch (error) {
    return `{"error":${encode(String(error))}}`
  }
  patchable.set(name, { graph: reader.graph, reader })
  return `{"pages":${encode(reader.pages)},"nodeCount":${reader.graph.nodes.size}}`
}

export function editPatchable(op: Op, run: Parameters<SliceOps>[2]): string {
  const name = optionalText(op, 'name') ?? 'doc'
  const ops = op.ops
  if (!Array.isArray(ops)) throw new InvalidOpError('"ops" must be a list')
  const entry = patchableNamed(name)
  const view = Object.create(run) as typeof run
  Object.defineProperty(view, 'graph', { value: entry.graph })
  Object.defineProperty(view, 'extraOps', {
    value: (n: string, o: Op, r: Parameters<SliceOps>[2]) =>
      instanceOps(n, o, r) ?? variableOps(n, o, r)
  })
  const results: string[] = []
  for (const item of ops) {
    if (!isRecord(item)) throw new InvalidOpError('each edit op must be an object')
    const subName = text(item, 'op')
    if (subName === 'populatePage') {
      const sourceId = text(item, 'sourceId')
      const pageId = entry.reader.session.graphPageId(sourceId) ?? sourceId
      results.push(encode(populateStatePage(entry.graph, pageId)))
    } else if (subName === 'setDocumentSettings') {
      const cs = optionalText(item, 'documentColorSpace')
      if (cs !== undefined) entry.graph.documentColorSpace = cs as typeof entry.graph.documentColorSpace
      const dk = optionalText(item, 'documentKind')
      if (dk !== undefined) entry.graph.documentKind = dk as typeof entry.graph.documentKind
      results.push(encode(undefined))
    } else if (subName === 'ioSetImage') {
      const bytes = item.bytes
      if (!Array.isArray(bytes) && !(bytes instanceof Uint8Array))
        throw new InvalidOpError('"bytes" must be an array')
      entry.graph.images.set(
        text(item, 'hash'),
        bytes instanceof Uint8Array ? bytes : Uint8Array.from(bytes)
      )
      results.push(encode(undefined))
    } else if (subName === 'setAnnotationCategories') {
      const list = item.categories
      if (!Array.isArray(list)) throw new InvalidOpError('"categories" must be a list')
      for (const category of list) {
        if (!isRecord(category)) throw new InvalidOpError('each category must be an object')
        entry.graph.annotationCategories.set(String(category.id), category as never)
      }
      results.push(encode(undefined))
    } else {
      results.push((view as unknown as { apply(o: unknown): string }).apply(item))
    }
  }
  return `[${results.join(',')}]`
}

const marker = (index: number) => `"@@fig-write-${index}@@"`

export function savePatchable(
  op: Op,
  tablesOf: (graph: SceneGraph) => string
): string {
  const name = optionalText(op, 'name') ?? 'doc'
  const reopen = op.reopen === true
  const documentName = optionalText(op, 'documentName')
  const thumbnailPageId = optionalText(op, 'thumbnailPageId')
  const entry = patchableNamed(name)
  const index = pendingWrites.length
  pendingWrites.push(
    (async () => {
      try {
        const bytes = await exportFigFile(entry.graph, {
          ...(documentName === undefined ? {} : { documentName }),
          ...(thumbnailPageId === undefined ? {} : { pageId: thumbnailPageId })
        })
        const extension = entry.graph.documentKind === 'board' ? 'jam' : 'fig'
        const archive = parseBufferResult(bytes, false, true)
        if (reopen) {
          const reopened = openReaderSession(bytes.slice().buffer, 'all')
          normalizeSlotContentOwners(reopened.graph)
          return `{"mimeType":"application/octet-stream","extension":${encode(extension)},"archive":${archive},"reopened":${figGraphDump(reopened.graph, tablesOf(reopened.graph))}}`
        }
        return `{"mimeType":"application/octet-stream","extension":${encode(extension)},"archive":${archive}}`
      } catch (error) {
        return `{"error":${encode(String(error))}}`
      }
    })()
  )
  return marker(index)
}

function bytesOf(raw: unknown, key: string): Uint8Array {
  const val = decode(raw)
  if (val instanceof Uint8Array) return val
  if (Array.isArray(val) && val.every((n) => typeof n === 'number')) return Uint8Array.from(val)
  throw new InvalidOpError(`"${key}" must be bytes`)
}

function assertGuid(raw: unknown): void {
  if (!isRecord(raw) || typeof raw.sessionID !== 'number' || typeof raw.localID !== 'number') {
    throw new InvalidOpError('expected GUID object')
  }
}

function assertRecordGuids(rec: unknown): void {
  if (!isRecord(rec)) return
  if ('guid' in rec && rec.guid !== undefined) assertGuid(rec.guid)
  if (isRecord(rec.parentIndex) && 'guid' in rec.parentIndex && rec.parentIndex.guid !== undefined) {
    assertGuid(rec.parentIndex.guid)
  }
}

function assertEntryListPatch(raw: unknown): void {
  if (raw === undefined || raw === null) return
  if (!isRecord(raw)) throw new InvalidOpError('expected entry list patch object')
  if (Array.isArray(raw.entries)) {
    for (const entry of raw.entries) {
      if (isRecord(entry) && Array.isArray(entry.path)) {
        for (const g of entry.path) assertGuid(g)
      }
    }
  }
  if (Array.isArray(raw.removed)) {
    for (const path of raw.removed) {
      if (Array.isArray(path)) {
        for (const g of path) assertGuid(g)
      }
    }
  }
}

function assertPatch(raw: unknown): FigRecordPatch {
  if (!isRecord(raw)) throw new InvalidOpError('"patch" must be an object')
  if (Array.isArray(raw.records)) {
    for (const rec of raw.records) assertRecordGuids(rec)
  }
  if (Array.isArray(raw.fields)) {
    for (const f of raw.fields) {
      if (!isRecord(f)) continue
      if (!('guid' in f) || f.guid === undefined) throw new InvalidOpError('field patch missing guid')
      assertGuid(f.guid)
      assertEntryListPatch(f.symbolOverrides)
      assertEntryListPatch(f.derivedSymbolData)
    }
  }
  if (Array.isArray(raw.removed)) {
    for (const g of raw.removed) assertGuid(g)
  }
  return raw as FigRecordPatch
}

export function recordPatchOp(op: Op): string {
  const kind = text(op, 'kind')
  try {
    switch (kind) {
      case 'patchFigRecords': {
        const archive = decode(op.archive)
        if (!Array.isArray(archive)) throw new InvalidOpError('"archive" must be a list')
        for (const rec of archive) assertRecordGuids(rec)
        const patch = assertPatch(decode(op.patch))
        return encode(patchFigRecords(archive as NodeChange[], patch))
      }
      case 'figComponentUsePages': {
        const records = decode(op.records)
        const componentIds = decode(op.componentIds)
        if (!Array.isArray(records)) throw new InvalidOpError('"records" must be a list')
        if (!Array.isArray(componentIds)) throw new InvalidOpError('"componentIds" must be a list')
        for (const rec of records) assertRecordGuids(rec)
        return encode(figComponentUsePages(records as NodeChange[], componentIds as string[]))
      }
      case 'figArchiveComponentUsePages': {
        const bytes = fileOf(op)
        const componentIds = decode(op.componentIds)
        if (!Array.isArray(componentIds)) throw new InvalidOpError('"componentIds" must be a list')
        return encode(figArchiveComponentUsePages(bytes.slice().buffer, componentIds as string[]))
      }
      case 'figRecordBytes': {
        const schemaDeflated = bytesOf(op.schemaDeflated, 'schemaDeflated')
        const dataRaw = bytesOf(op.dataRaw, 'dataRaw')
        const ids = decode(op.ids)
        if (!Array.isArray(ids)) throw new InvalidOpError('"ids" must be a list')
        return encode(figRecordBytes(schemaDeflated, dataRaw, ids as string[]))
      }
      case 'appendFigRecordBytes': {
        const schemaDeflated = bytesOf(op.schemaDeflated, 'schemaDeflated')
        const message = bytesOf(op.message, 'message')
        const rawChunks = decode(op.chunks)
        if (!Array.isArray(rawChunks)) throw new InvalidOpError('"chunks" must be a list')
        const chunks = rawChunks.map((c, i) =>
          c instanceof Uint8Array ? c : bytesOf(c, `chunks[${i}]`)
        )
        return encode(appendFigRecordBytes(schemaDeflated, message, chunks))
      }
      case 'patchFigMessage': {
        const schemaDeflated = bytesOf(op.schemaDeflated, 'schemaDeflated')
        const dataRaw = bytesOf(op.dataRaw, 'dataRaw')
        const patch = assertPatch(decode(op.patch))
        if (Array.isArray(patch.blobs)) {
          patch.blobs = patch.blobs.map((b, i) =>
            b instanceof Uint8Array ? b : bytesOf(b, `patch.blobs[${i}]`)
          )
        }
        return encode(patchFigMessage(schemaDeflated, dataRaw, patch))
      }
      case 'renameFigArchive': {
        const bytes = fileOf(op)
        const fileName = text(op, 'fileName')
        const renamed = renameFigArchive(bytes, fileName)
        if (renamed === null) return encode(null)
        return parseBufferResult(renamed, false, true)
      }
      case 'encodeFigFilePayload': {
        const schemaDeflated = bytesOf(op.schemaDeflated, 'schemaDeflated')
        const kiwiData = bytesOf(op.kiwiData, 'kiwiData')
        const thumbnailPNG = bytesOf(op.thumbnailPNG, 'thumbnailPNG')
        const metaJSON = text(op, 'metaJSON')
        const fontsJSON = optionalText(op, 'fontsJSON') ?? ''
        const readEntries = (raw: unknown) => {
          const arr = decode(raw)
          if (!Array.isArray(arr)) return []
          return arr.map((e: { name: string; data: unknown }, i: number) => ({
            name: String(e.name ?? ''),
            data:
              e.data instanceof Uint8Array
                ? e.data
                : bytesOf(e.data, `entry[${i}].data`)
          }))
        }
        return encode(
          encodeFigFilePayload({
            schemaDeflated,
            kiwiData,
            thumbnailPNG,
            metaJSON,
            images: readEntries(op.images),
            fonts: readEntries(op.fonts),
            fontsJSON
          })
        )
      }
      default:
        throw new InvalidOpError(`unknown figRecordPatch kind "${kind}"`)
    }
  } catch (error) {
    return `{"error":${encode(String(error))}}`
  }
}
