/**
 * The `.fig` file operations of the E9 driver (`../e9.ts`): the verified ZIP reader, the archive's
 * parts, the canvas decoded to records, and the page of a record. Bytes cross as data: `figFile`
 * stores a file under a name for the rest of the script (cleared with each script), an operation
 * names it with `file` or carries it as base64 in `data`, and `edits` change a copy before it is
 * read (`flip`, `set`, `truncate`, `append`, `cut`), so one stored fixture serves every damaged
 * variant of it. Results hold bytes as `{size, sha256}`, and a canvas's records as their count,
 * one digest of all of them and a short hash of each, so a mismatch points at a record.
 *
 * - `figFile` (`name`, `data`)
 * - `figReadVerifiedArchive` (`readVerifiedArchive`; `limits`: overrides of `DEFAULT_ARCHIVE_LIMITS`)
 * - `figReadArchiveParts` (`readFigArchiveParts`)
 * - `figParseBuffer` (`parseFigBuffer`; `headers`: true reads records as `RECORD_HEADER_FIELDS`
 *   headers and adds each one read whole through `decodeWhole`)
 * - `figRecordPages` (`figArchiveRecordPages`; `ids`)
 * - `figDocumentRead` (`createArchiveDocumentReader`, see `fig-document.ts`; `pageIds`)
 */
import { createHash } from 'node:crypto'

import { inflateSync } from 'fflate'

import { toUint8Array } from 'js-base64'

import { deduplicateNodeChangePluginData } from '../../../../packages/kiwi/src/fig/parse.ts'
import { decodeWhole } from '../../../../packages/kiwi/src/schema-runtime/index.ts'
import { parseFigBuffer, readFigArchiveParts } from '../../../../packages/fig/src/archive.ts'
import { figArchiveRecordPages } from '../../../../packages/fig/src/record-patch/record-pages.ts'
import {
  DEFAULT_ARCHIVE_LIMITS,
  type ArchiveLimits,
  readVerifiedArchive
} from '../../../../packages/fig/src/zip.ts'
import { readDocument } from './fig-document.ts'
import { encode, isRecord } from '../../scene-graph/core/codec.ts'
import { InvalidOpError, type Op, text } from '../../scene-graph/core.ts'

/** `RECORD_HEADER_FIELDS` of `packages/fig/src/document/read.ts`. */
const RECORD_HEADER_FIELDS = [
  'guid',
  'parentIndex',
  'type',
  'phase',
  'name',
  'internalOnly',
  'key',
  'version',
  'styleType',
  'overrideKey'
]

const files = new Map<string, Uint8Array>()

/** Forgets every stored file: each script starts with none. */
export function resetFigFiles(): void {
  files.clear()
}

function base64(op: Op | Record<string, unknown>, key: string): Uint8Array {
  const value = op[key]
  if (typeof value !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return toUint8Array(value)
}

function offset(edit: Record<string, unknown>, size: number, span: number): number {
  const at = edit.at
  if (typeof at !== 'number' || !Number.isInteger(at) || at < 0 || at + span > size)
    throw new InvalidOpError('an edit "at" must be an integer inside the file')
  return at
}

function applyEdit(bytes: Uint8Array, edit: unknown): Uint8Array {
  if (!isRecord(edit)) throw new InvalidOpError('an edit must be an object')
  switch (edit.edit) {
    case 'flip': {
      const at = offset(edit, bytes.length, 1)
      const out = bytes.slice()
      out[at] ^= 0xff
      return out
    }
    case 'set': {
      const data = base64(edit, 'bytes')
      const at = offset(edit, bytes.length, data.length)
      const out = bytes.slice()
      out.set(data, at)
      return out
    }
    case 'truncate':
      return bytes.slice(0, offset(edit, bytes.length, 0))
    case 'append': {
      const data = base64(edit, 'bytes')
      const out = new Uint8Array(bytes.length + data.length)
      out.set(bytes)
      out.set(data, bytes.length)
      return out
    }
    case 'cut': {
      const length = edit.length
      if (typeof length !== 'number' || !Number.isInteger(length) || length < 0)
        throw new InvalidOpError('an edit "length" must be a non-negative integer')
      const at = offset(edit, bytes.length, length)
      const out = new Uint8Array(bytes.length - length)
      out.set(bytes.subarray(0, at))
      out.set(bytes.subarray(at + length), at)
      return out
    }
    default:
      throw new InvalidOpError('an edit must be flip, set, truncate, append or cut')
  }
}

/** The file an operation reads: stored by `figFile` or given as `data`, then its `edits`. */
export function fileOf(op: Op): Uint8Array {
  let bytes: Uint8Array
  if (op.file !== undefined) {
    const name = text(op, 'file')
    const stored = files.get(name)
    if (!stored) throw new InvalidOpError(`no stored file "${name}"`)
    bytes = stored
  } else bytes = base64(op, 'data')
  if (op.edits !== undefined) {
    if (!Array.isArray(op.edits)) throw new InvalidOpError('"edits" must be a list')
    for (const edit of op.edits) bytes = applyEdit(bytes, edit)
  }
  return bytes
}

function describe(bytes: Uint8Array) {
  return { size: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }
}

const describeOrNull = (bytes: Uint8Array | null | undefined) =>
  bytes ? describe(bytes) : null

const entries = (list: Array<[string, Uint8Array]>) =>
  list.map(([name, data]) => ({ name, ...describe(data) }))

/** The limits of `figReadVerifiedArchive`: `DEFAULT_ARCHIVE_LIMITS` with the op's overrides. */
function archiveLimits(op: Op): ArchiveLimits {
  const limits: ArchiveLimits = { ...DEFAULT_ARCHIVE_LIMITS }
  if (op.limits === undefined) return limits
  if (!isRecord(op.limits)) throw new InvalidOpError('"limits" must be an object')
  for (const key of [
    'maxEntries',
    'maxEntryBytes',
    'maxTotalBytes',
    'compressionRatioFromBytes',
    'maxCompressionRatio'
  ] as const) {
    const value = op.limits[key]
    if (value === undefined) continue
    if (value === null && (key === 'compressionRatioFromBytes' || key === 'maxCompressionRatio')) {
      delete limits[key]
      continue
    }
    if (typeof value !== 'number') throw new InvalidOpError(`"limits.${key}" must be a number`)
    limits[key] = value
  }
  return limits
}

function arrayBuffer(bytes: Uint8Array): ArrayBuffer {
  return bytes.slice().buffer
}

/** The hash of one record's encoding, shortened: it only has to tell records apart. */
const shortHash = (value: unknown) =>
  createHash('sha256').update(encode(value)).digest('hex').slice(0, 12)

/**
 * `figParseBuffer`: `parseFigBuffer` as digests. `inflatedSchema` replaces the deflated schema's
 * digest by the digest of its inflated bytes, and drops `meta.json`'s wall-clock `exported_at`,
 * so a written archive compares by what it decodes to (ADR-031), not by compressor bytes.
 */
export function parseBufferResult(bytes: Uint8Array, headers: boolean, inflatedSchema = false): string {
  const parsed = parseFigBuffer(
    arrayBuffer(bytes),
    undefined,
    headers ? { NodeChange: RECORD_HEADER_FIELDS } : undefined
  )
  const result: Record<string, unknown> = {
    nodeCount: parsed.nodeChanges.length,
    nodeDigest: createHash('sha256').update(encode(parsed.nodeChanges)).digest('hex'),
    nodeHashes: parsed.nodeChanges.map(shortHash)
  }
  if (headers) {
    result.wholeHashes = parsed.nodeChanges.map((header) => {
      const whole = typeof header === 'object' && header !== null ? decodeWhole(header) : undefined
      if (!whole) return null
      deduplicateNodeChangePluginData([whole as never])
      return shortHash(whole)
    })
  }
  return encode({
    ...result,
    blobs: parsed.blobs.map(describe),
    images: entries(parsed.images),
    fonts: entries(parsed.fonts),
    fontsJSON: parsed.fontsJSON,
    figKiwiVersion: parsed.figKiwiVersion,
    figSchemaDeflated: describe(inflatedSchema ? inflateSync(parsed.figSchemaDeflated) : parsed.figSchemaDeflated),
    kind: parsed.kind,
    thumbnailPNG: describeOrNull(parsed.thumbnailPNG),
    metaJSON: inflatedSchema ? parsed.metaJSON?.replace(/,"exported_at":"[^"]*"/, '') ?? null : parsed.metaJSON
  })
}

export function figOps(name: string, op: Op): string | undefined {
  switch (name) {
    case 'figFile': {
      files.set(text(op, 'name'), base64(op, 'data'))
      return encode(undefined)
    }
    case 'figReadVerifiedArchive': {
      const archive = readVerifiedArchive(fileOf(op), archiveLimits(op))
      return encode(Object.entries(archive).map(([name, data]) => ({ name, ...describe(data) })))
    }
    case 'figReadArchiveParts': {
      const parts = readFigArchiveParts(arrayBuffer(fileOf(op)))
      return encode({
        schemaDeflated: describe(parts.schemaDeflated),
        dataRaw: describe(parts.dataRaw),
        figKiwiVersion: parts.figKiwiVersion,
        kind: parts.kind,
        images: entries(parts.images),
        fonts: entries(parts.fonts),
        fontsJSON: parts.fontsJSON,
        thumbnailPNG: describeOrNull(parts.thumbnailPNG),
        metaJSON: parts.metaJSON
      })
    }
    case 'figParseBuffer':
      return parseBufferResult(fileOf(op), op.headers === true)
    case 'figRecordPages': {
      const ids = op.ids
      if (!Array.isArray(ids) || !ids.every((id) => typeof id === 'string'))
        throw new InvalidOpError('"ids" must be a list of strings')
      return encode(figArchiveRecordPages(arrayBuffer(fileOf(op)), ids))
    }
    case 'figDocumentRead':
      return readDocument(fileOf(op), op.pageIds)
    default:
      return undefined
  }
}
