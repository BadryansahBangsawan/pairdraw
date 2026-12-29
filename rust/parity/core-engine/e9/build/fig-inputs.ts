/**
 * The `.fig` file scripts of `core-editor-e9-rs/inputs.jsonl` (slice E9b), appended by `build-inputs.ts`: the
 * repo's five real `.fig` fixtures read and damaged in many ways, their raw canvases, and
 * hand-built archives and canvases that reach every branch and every thrown error of
 * `packages/fig/src/{zip,archive}.ts`, `packages/kiwi/src/fig/{container,parse}.ts` and
 * `packages/fig/src/record-patch/record-pages.ts`. Each case names what it reaches (`ZIP:`
 * `zip.ts`, `ARC:` `archive.ts`, `CON:` `container.ts`, `PAR:` `parse.ts`, `REC:`
 * `record-pages.ts`); `coverage` lists them for the lane report.
 *
 * Own random generator (`SEED`), so the other sections of `inputs.jsonl` do not move.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { constants as zlibConstants, zstdCompressSync } from 'node:zlib'

import { deflateSync, inflateSync, unzipSync } from 'fflate'

import { buildFigKiwi } from '../../../../../packages/kiwi/src/fig/container.ts'
import { getCompiledSchema, getSchemaBytes } from '../../../../../packages/kiwi/src/fig/codec.ts'
import { parseFigBuffer } from '../../../../../packages/fig/src/archive.ts'
import {
  compileSchema,
  encodeBinarySchema,
  parseSchema
} from '../../../../../packages/kiwi/src/schema-runtime/index.ts'

const SEED = 20261216
const FIXTURES = join(import.meta.dirname, '../../../fixtures')

type Op = Record<string, unknown>

export const coverage: string[] = []
export const figLines: string[] = []

export const b64 = (bytes: ArrayLike<number>): string => Buffer.from(Uint8Array.from(bytes)).toString('base64')
const bytes = (...parts: ArrayLike<number>[]): Uint8Array => Uint8Array.from(parts.flatMap((p) => [...Array.from(p)]))
const utf8 = (text: string): Uint8Array => new TextEncoder().encode(text)

function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(SEED)

/** A script that stores `file` as `f` and runs `ops` on it (each op gets `file: 'f'`). */
function fileScript(label: string, file: Uint8Array, ops: Op[]): void {
  coverage.push(label)
  figLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      { op: 'figFile', name: 'f', data: b64(file) },
      ...ops.map((op) => ({ ...op, file: 'f' }))
    ])
  )
}

/** A script with a one-off `data` file for each op. */
function dataScript(label: string, file: Uint8Array, ops: Op[]): void {
  coverage.push(label)
  figLines.push(
    JSON.stringify([{ op: 'editorCreate' }, ...ops.map((op) => ({ ...op, data: b64(file) }))])
  )
}

const READ = (): Op[] => [
  { op: 'figReadVerifiedArchive' },
  { op: 'figReadArchiveParts' },
  { op: 'figParseBuffer' }
]

// --- CRC-32 and a ZIP writer that can write damaged archives -------------------------------------
const CRC = (() => {
  const table = new Uint32Array(256)
  for (let i = 0; i < 256; i++) {
    let v = i
    for (let b = 0; b < 8; b++) v = v & 1 ? 0xedb88320 ^ (v >>> 1) : v >>> 1
    table[i] = v >>> 0
  }
  return table
})()
function crc32(data: Uint8Array): number {
  let crc = 0xffffffff
  for (const byte of data) crc = CRC[(crc ^ byte) & 0xff] ^ (crc >>> 8)
  return (crc ^ 0xffffffff) >>> 0
}
const u16 = (n: number) => [n & 255, (n >> 8) & 255]
const u32 = (n: number) => [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, (n >>> 24) & 255]

interface ZEntry {
  name: string | number[]
  data?: Uint8Array
  /** 0 stored, 8 deflate (default), or any other number written as is. */
  method?: number
  /** Compressed bytes to write instead of what `method` makes of `data`. */
  packed?: Uint8Array
  crc?: number
  csize?: number
  usize?: number
  /** The central directory's local offset, when it should point elsewhere. */
  lofs?: number
  /** Bytes written where the local header's signature goes, when it should be another. */
  lsig?: number
  csig?: number
  extraLocal?: number[]
  extraCentral?: number[]
  commentCentral?: number[]
}

interface ZOpts {
  eocdCount?: number
  cdOfs?: number
  cdSize?: number
  comment?: number[]
  noEocd?: boolean
  /** Written after the EOCD. */
  suffix?: number[]
}

export function zip(entries: ZEntry[], o: ZOpts = {}): Uint8Array {
  const out: number[] = []
  const central: number[] = []
  for (const e of entries) {
    const name = typeof e.name === 'string' ? [...utf8(e.name)] : e.name
    const data = e.data ?? new Uint8Array()
    const method = e.method ?? 8
    const packed = e.packed ?? (method === 0 ? data : deflateSync(data))
    const crc = e.crc ?? crc32(data)
    const csize = e.csize ?? packed.length
    const usize = e.usize ?? data.length
    const offset = out.length
    out.push(
      ...u32(e.lsig ?? 0x04034b50),
      ...u16(20),
      ...u16(0),
      ...u16(method),
      ...u16(0),
      ...u16(0x21),
      ...u32(crc),
      ...u32(csize),
      ...u32(usize),
      ...u16(name.length),
      ...u16(e.extraLocal?.length ?? 0),
      ...name,
      ...(e.extraLocal ?? []),
      ...packed
    )
    central.push(
      ...u32(e.csig ?? 0x02014b50),
      ...u16(20),
      ...u16(20),
      ...u16(0),
      ...u16(method),
      ...u16(0),
      ...u16(0x21),
      ...u32(crc),
      ...u32(csize),
      ...u32(usize),
      ...u16(name.length),
      ...u16(e.extraCentral?.length ?? 0),
      ...u16(e.commentCentral?.length ?? 0),
      ...u16(0),
      ...u16(0),
      ...u32(0),
      ...u32(e.lofs ?? offset),
      ...name,
      ...(e.extraCentral ?? []),
      ...(e.commentCentral ?? [])
    )
  }
  const cdOfs = out.length
  out.push(...central)
  if (!o.noEocd) {
    const comment = o.comment ?? []
    out.push(
      ...u32(0x06054b50),
      ...u16(0),
      ...u16(0),
      ...u16(o.eocdCount ?? entries.length),
      ...u16(o.eocdCount ?? entries.length),
      ...u32(o.cdSize ?? central.length),
      ...u32(o.cdOfs ?? cdOfs),
      ...u16(comment.length),
      ...comment
    )
  }
  out.push(...(o.suffix ?? []))
  return Uint8Array.from(out)
}

// --- canvases ----------------------------------------------------------------------------------
const figSchemaBytes = getSchemaBytes()
const figSchemaDeflated = deflateSync(figSchemaBytes)

function node(
  id: number,
  parent: number | null,
  type: string,
  extra: Record<string, unknown> = {}
): Record<string, unknown> {
  return {
    guid: { sessionID: 0, localID: id },
    phase: 'CREATED',
    ...(parent === null
      ? {}
      : { parentIndex: { guid: { sessionID: 0, localID: parent }, position: '!' } }),
    type,
    name: `n${id}`,
    ...extra
  }
}

/** A canvas holding `nodes`, the Figma schema, and `blobs`. */
export function canvas(
  nodes: Record<string, unknown>[],
  options: {
    blobs?: Uint8Array[]
    version?: number
    kind?: 'design' | 'board'
    compress?: (data: Uint8Array) => Uint8Array
  } = {}
): Uint8Array {
  const message = getCompiledSchema().encodeMessage({
    type: 'NODE_CHANGES',
    sessionID: 0,
    ackID: 0,
    nodeChanges: nodes,
    ...(options.blobs ? { blobs: options.blobs.map((b) => ({ bytes: b })) } : {})
  })
  return buildFigKiwi(
    figSchemaDeflated,
    message,
    options.version ?? 101,
    options.compress ?? ((d) => deflateSync(d)),
    options.kind ?? 'design'
  )
}

const DOC = node(0, null, 'DOCUMENT')
const PAGE = node(1, 0, 'CANVAS')
const FRAME = node(2, 1, 'FRAME')
const small = canvas([DOC, PAGE, FRAME])

/** A container with arbitrary chunks. */
function container(chunks: Uint8Array[], header = 'fig-kiwi', version = 101): Uint8Array {
  return bytes([...utf8(header)], u32(version), ...chunks.map((c) => bytes(u32(c.length), c)))
}

// --- the real fixtures -------------------------------------------------------------------------
const fixtures = ['circle-text', 'design-system', 'gold-preview', 'slots', 'variable-override-precedence']
const fixtureBytes = (name: string) => new Uint8Array(readFileSync(join(FIXTURES, `${name}.fig`)))

/** `n` offsets inside a file of `size` bytes, from the generator. */
const offsets = (size: number, n: number) =>
  Array.from({ length: n }, () => Math.floor(rand() * size))

for (const name of fixtures) {
  const file = fixtureBytes(name)
  const parsed = parseFigBuffer(file.slice().buffer)
  const ids = parsed.nodeChanges.slice(0, 40).map((n) => `${n.guid?.sessionID}:${n.guid?.localID}`)
  const last = parsed.nodeChanges.at(-1)
  const more = [...ids, `${last?.guid?.sessionID}:${last?.guid?.localID}`, '0:0', '9:9', 'x', '']
  fileScript(`fixture ${name}: read, parts, parse, headers, pages`, file, [
    ...READ(),
    { op: 'figParseBuffer', headers: true },
    { op: 'figRecordPages', ids: more }
  ])
  const damaged: Op[] = []
  const edits = (list: Op[]) => damaged.push({ op: 'figReadVerifiedArchive', edits: list })
  edits([{ edit: 'flip', at: 0 }])
  edits([{ edit: 'flip', at: 3 }])
  edits([{ edit: 'truncate', at: 0 }])
  edits([{ edit: 'truncate', at: 3 }])
  edits([{ edit: 'truncate', at: 4 }])
  edits([{ edit: 'truncate', at: 21 }])
  edits([{ edit: 'truncate', at: 22 }])
  edits([{ edit: 'truncate', at: file.length - 23 }])
  edits([{ edit: 'truncate', at: file.length - 22 }])
  edits([{ edit: 'truncate', at: file.length - 1 }])
  edits([{ edit: 'truncate', at: Math.floor(file.length / 2) }])
  edits([{ edit: 'append', bytes: b64([1, 2, 3]) }])
  edits([{ edit: 'append', bytes: b64(new Array(70000).fill(7)) }])
  edits([{ edit: 'flip', at: file.length - 1 }])
  edits([{ edit: 'flip', at: file.length - 4 }])
  for (const at of offsets(file.length, 14)) edits([{ edit: 'flip', at }])
  for (const at of offsets(file.length, 6)) damaged.push({ op: 'figReadArchiveParts', edits: [{ edit: 'flip', at }] })
  for (const at of offsets(file.length, 3)) damaged.push({ op: 'figParseBuffer', edits: [{ edit: 'flip', at }] })
  for (const at of offsets(file.length, 2)) damaged.push({ op: 'figParseBuffer', headers: true, edits: [{ edit: 'flip', at }] })
  damaged.push({ op: 'figRecordPages', ids: ['0:1'], edits: [{ edit: 'truncate', at: Math.floor(file.length / 3) }] })
  fileScript(`ZIP: fixture ${name} damaged`, file, damaged)

  // The raw canvas of the archive, as a legacy `.fig` and as a FigJam board.
  const entries = unzipSync(file)
  const raw = entries['canvas.fig']
  const rawOps: Op[] = [...READ(), { op: 'figParseBuffer', headers: true }, { op: 'figRecordPages', ids: more.slice(0, 12) }]
  rawOps.push({ op: 'figParseBuffer', edits: [{ edit: 'set', at: 0, bytes: b64(utf8('fig-jam.')) }] })
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'set', at: 0, bytes: b64(utf8('fig-jam.')) }] })
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'set', at: 8, bytes: b64(u32(7)) }] })
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'truncate', at: raw.length - 1 }] })
  rawOps.push({ op: 'figParseBuffer', edits: [{ edit: 'truncate', at: raw.length - 1 }] })
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'append', bytes: b64([1, 2, 3]) }] })
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'append', bytes: b64([0, 0, 0, 0]) }] })
  const thumb = entries['thumbnail.png']
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'append', bytes: b64(bytes(u32(thumb.length), thumb)) }] })
  rawOps.push({ op: 'figParseBuffer', edits: [{ edit: 'append', bytes: b64(bytes(u32(thumb.length), thumb)) }] })
  rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'append', bytes: b64(bytes(u32(3), [1, 2, 3])) }] })
  for (const at of offsets(raw.length, 5)) rawOps.push({ op: 'figParseBuffer', edits: [{ edit: 'flip', at }] })
  for (const at of offsets(raw.length, 3)) rawOps.push({ op: 'figReadArchiveParts', edits: [{ edit: 'flip', at }] })
  fileScript(`CON/PAR/ARC: fixture ${name} raw canvas`, raw, rawOps)
}

// --- hand-built archives -----------------------------------------------------------------------
const PNG = unzipSync(fixtureBytes('slots'))['thumbnail.png']
const meta = utf8('{"file_name":"x"}')
const entryList = (...entries: ZEntry[]) => entries
const okEntries = (): ZEntry[] =>
  entryList(
    { name: 'canvas.fig', data: small, method: 0 },
    { name: 'thumbnail.png', data: PNG, method: 0 },
    { name: 'meta.json', data: meta }
  )

dataScript('ZIP: stored and deflated entries read', zip(okEntries()), READ())
dataScript(
  'ZIP: entries that are directories and empty files',
  zip([...okEntries(), { name: 'images/', data: new Uint8Array() }, { name: 'empty', data: new Uint8Array(), method: 0 }]),
  READ()
)
dataScript(
  'ZIP: key order of integer-like names',
  zip([
    { name: 'b', data: utf8('b') },
    { name: '10', data: utf8('10') },
    { name: '2', data: utf8('2') },
    { name: '01', data: utf8('01') },
    { name: '4294967295', data: utf8('x') },
    { name: '4294967294', data: utf8('y') },
    { name: '0', data: utf8('0') },
    { name: '-1', data: utf8('m') },
    { name: '1.5', data: utf8('f') },
    ...okEntries()
  ]),
  [{ op: 'figReadVerifiedArchive' }, { op: 'figReadArchiveParts' }]
)
dataScript(
  'ZIP: a repeated name keeps its place and the last data',
  zip([
    { name: 'a', data: utf8('1') },
    { name: 'canvas.fig', data: canvas([DOC]) },
    { name: 'b', data: utf8('2') },
    { name: 'a', data: utf8('3') },
    { name: 'canvas.fig', data: small },
    { name: 'meta.json', data: utf8('one') },
    { name: 'meta.json', data: meta }
  ]),
  READ()
)
dataScript(
  'ZIP: __proto__ is no entry',
  zip([{ name: '__proto__', data: utf8('p') }, ...okEntries()]),
  READ()
)
dataScript('ZIP: only __proto__ and a canvas', zip([{ name: '__proto__', data: small }]), READ())
dataScript(
  'ZIP: names with a byte order mark and invalid UTF-8',
  zip([
    { name: [0xef, 0xbb, 0xbf, 0x61] },
    { name: [0x62, 0xff, 0x63] },
    { name: [0xe2, 0x82] },
    { name: [0xf0, 0x9f, 0x98, 0x80, 0xef, 0xbb, 0xbf] },
    { name: [0xed, 0xa0, 0x80] },
    { name: 'ÄÖ ü 😀' },
    { name: 'canvas.fig', data: small },
    { name: [0xef, 0xbb, 0xbf, 0x6d, 0x65, 0x74, 0x61, 0x2e, 0x6a, 0x73, 0x6f, 0x6e], data: meta }
  ]),
  [{ op: 'figReadVerifiedArchive' }, { op: 'figReadArchiveParts' }]
)
dataScript(
  'ARC: meta.json, fonts.json with a byte order mark or invalid UTF-8',
  zip([
    { name: 'canvas.fig', data: small },
    { name: 'meta.json', data: bytes([0xef, 0xbb, 0xbf], meta) },
    { name: 'fonts.json', data: bytes([0xef, 0xbb, 0xbf, 0xef, 0xbb, 0xbf, 0x5b, 0xff, 0x5d]) },
    { name: 'fonts/a.ttf', data: utf8('font') },
    { name: 'fonts/', data: new Uint8Array() },
    { name: 'fonts/dir/b.otf', data: utf8('font2') },
    { name: 'images/x', data: utf8('im') },
    { name: 'images/', data: new Uint8Array() },
    { name: 'images/dir/y.png', data: PNG },
    { name: 'thumbnail.png', data: PNG }
  ]),
  READ()
)
dataScript(
  'ARC: canvas, no .fig suffix; canvas.fig preferred; both removed from the rest',
  zip([{ name: 'canvas', data: small }, { name: 'a', data: utf8('a') }, { name: 'canvas.fig', data: canvas([DOC, PAGE]) }]),
  READ()
)
dataScript('ARC: canvas only as `canvas`', zip([{ name: 'canvas', data: small }]), READ())
dataScript('ARC: the largest non-asset entry is the canvas', zip([
  { name: 'tiny', data: utf8('xx') },
  { name: 'doc.bin', data: small },
  { name: 'big.PNG', data: new Uint8Array(small.length * 2) },
  { name: 'big.JPG', data: new Uint8Array(small.length * 3) },
  { name: 'big.Json', data: new Uint8Array(small.length * 3) },
  { name: 'thumbnail.png', data: PNG },
  { name: 'meta.json', data: meta }
]), READ())
dataScript('ARC: the first of two equally large candidates wins', zip([
  { name: 'first', data: small },
  { name: 'second', data: canvas([DOC, PAGE, FRAME, node(3, 2, 'TEXT')]).slice(0, small.length) }
]), READ())
dataScript('ARC: no canvas, only assets', zip([{ name: 'meta.json', data: meta }, { name: 'thumbnail.png', data: PNG }, { name: 'a.JPG', data: PNG }]), READ())
dataScript('ARC: no entries at all', zip([]), READ())
dataScript('ARC: an empty name', zip([{ name: '', data: small }]), READ())
dataScript('ARC: the canvas entry holds no container', zip([{ name: 'canvas.fig', data: utf8('not a canvas at all') }]), READ())
dataScript('ARC: the canvas entry holds one chunk only', zip([{ name: 'canvas.fig', data: container([figSchemaDeflated]) }]), READ())
dataScript('PAR: the canvas entry is 9 to 11 bytes', zip([{ name: 'canvas.fig', data: bytes([...utf8('fig-kiwi'), 1]) }]), READ())
dataScript('PAR: the canvas entry is only a header', zip([{ name: 'canvas.fig', data: utf8('fig-jam.') }]), READ())
dataScript('PAR: a chunk longer than the canvas entry', zip([{ name: 'canvas.fig', data: bytes(container([figSchemaDeflated, utf8('abc')]), u32(99), [1]) }]), READ())
dataScript('PAR: bytes after the last chunk', zip([{ name: 'canvas.fig', data: bytes(small, [9]) }]), READ())
dataScript('PAR: three trailing bytes after the last chunk', zip([{ name: 'canvas.fig', data: bytes(small, [9, 9, 9]) }]), READ())

// ZIP structure errors
const base = zip(okEntries())
const withEdit = (label: string, file: Uint8Array, ...edits: Op[]) =>
  dataScript(label, file, [
    { op: 'figReadVerifiedArchive', edits },
    { op: 'figReadArchiveParts', edits },
    { op: 'figParseBuffer', edits }
  ])
dataScript('ZIP: not a zip (empty, short, text)', new Uint8Array(), READ())
dataScript('ZIP: three bytes', bytes([0x50, 0x4b, 3]), READ())
dataScript('ZIP: text', utf8('hello world'), READ())
dataScript('ZIP: only the end record', zip([], {}), READ())
dataScript('ZIP: a local signature and nothing else', bytes(u32(0x04034b50), new Array(30).fill(0)), READ())
dataScript('ZIP: no end record', zip(okEntries(), { noEocd: true }), READ())
dataScript('ZIP: zero entries in the end record', zip(okEntries(), { eocdCount: 0 }), READ())
dataScript('ZIP: more entries than the directory holds', zip(okEntries(), { eocdCount: 9 }), READ())
dataScript('ZIP: fewer entries than the directory holds', zip(okEntries(), { eocdCount: 1 }), READ())
dataScript('ZIP: directory points outside the file', zip(okEntries(), { cdOfs: 1e6 }), READ())
dataScript('ZIP: directory size reaches outside the file', zip(okEntries(), { cdSize: 1e6 }), READ())
dataScript('ZIP: directory ends early', zip(okEntries(), { cdSize: 5, eocdCount: 3 }), READ())
dataScript('ZIP: directory entry without header', zip([{ name: 'a', data: small, csig: 0x12345678 }]), READ())
dataScript('ZIP: entry without local header (offset outside)', zip([{ name: 'canvas.fig', data: small, lofs: 9_000_000 }]), READ())
dataScript('ZIP: entry without local header (wrong signature)', zip([{ name: 'a', data: small }, { name: 'canvas.fig', data: small, lsig: 0x11111111 }]), READ())
dataScript('ZIP: first entry with a wrong local signature', zip([{ name: 'canvas.fig', data: small, lsig: 0x11111111 }]), READ())
const shortLocal = (lofs: number) =>
  zip([{ name: 'canvas.fig', data: small, method: 0, lofs }], { comment: [0x50, 0x4b, 3, 4] })
dataScript('ZIP: local header too short for its fields', shortLocal(shortLocal(0).length - 4), READ())
dataScript('ZIP: entry ends outside the file', zip([{ name: 'canvas.fig', data: small, csize: 5_000_000 }]), READ())
dataScript('ZIP: stored entry with two sizes', zip([{ name: 'canvas.fig', data: small, method: 0, usize: small.length + 3 }]), READ())
for (const method of [1, 6, 9, 12, 14, 93, 99])
  dataScript(`ZIP: unsupported compression ${method}`, zip([{ name: 'canvas.fig', data: small, method }]), READ())
dataScript('ZIP: checksum fails (stored)', zip([{ name: 'canvas.fig', data: small, method: 0, crc: 1 }]), READ())
dataScript('ZIP: checksum fails (deflated)', zip([{ name: 'canvas.fig', data: small, crc: 1 }]), READ())
dataScript('ZIP: deflated entry shorter than recorded', zip([{ name: 'canvas.fig', data: small, usize: small.length + 10 }]), READ())
dataScript('ZIP: deflated entry longer than recorded (output dropped)', zip([{ name: 'canvas.fig', data: small, usize: small.length - 10 }]), READ())
dataScript('ZIP: deflated entry longer than recorded, same checksum as the cut', zip([{ name: 'canvas.fig', data: small, usize: 5, crc: crc32(small.slice(0, 5)) }]), READ())
dataScript('ZIP: deflated entry with no stream and zero bytes recorded', zip([{ name: 'z', data: new Uint8Array(5), packed: new Uint8Array(), csize: 0, usize: 5 }, { name: 'canvas.fig', data: small }]), [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: deflated entry with no stream and a checksum that fails', zip([{ name: 'z', data: new Uint8Array(5), packed: new Uint8Array(), csize: 0, usize: 5, crc: 9 }]), [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: stored block in a deflated entry that does not fit', zip([{ name: 'canvas.fig', data: utf8('hello'), packed: bytes([1, 5, 0, 0xfa, 0xff], utf8('hello')), usize: 3, crc: crc32(utf8('hel')) }]), [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: stored block in a deflated entry that fits exactly', zip([{ name: 'a', data: utf8('hello'), packed: bytes([1, 5, 0, 0xfa, 0xff], utf8('hello')) }]), [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: stored block with a bad length check (lax)', zip([{ name: 'a', data: utf8('hello'), packed: bytes([1, 5, 0, 1, 2], utf8('hello')) }]), [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: stored block that runs past the stream', zip([{ name: 'a', data: utf8('hello'), packed: bytes([1, 9, 0, 0xf6, 0xff], utf8('hello')), usize: 5 }]), [{ op: 'figReadVerifiedArchive' }])
for (const [label, packed] of [
  ['invalid block type', bytes([0x07])],
  ['unexpected end', bytes([0x05])],
  ['invalid length or literal', bytes([0x4b, 0xcb, 0xcf, 0x07, 0x00].slice(0, 2))],
  ['reserved distance code', bytes([0x63, 0xe0, 0x02, 0x00])],
  ['only the first bytes of a real stream', deflateSync(small).slice(0, 8)],
  ['dynamic block, truncated', deflateSync(new Uint8Array(400).map((_, i) => (i * 7) % 251)).slice(0, 40)],
  ['garbage', bytes([0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff])]
] as [string, Uint8Array][])
  dataScript(`ZIP: deflate stream with ${label}`, zip([{ name: 'a', data: small, packed, csize: packed.length }]), [{ op: 'figReadVerifiedArchive' }])
const inWindow = zip([{ name: 'canvas.fig', data: small, method: 0 }], { comment: new Array(65535).fill(0) })
dataScript('ZIP: the end record at the edge of the search window', inWindow, [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: the end record beyond the search window', bytes(inWindow, [0]), [{ op: 'figReadVerifiedArchive' }])
dataScript('ZIP: bytes after the end record', zip(okEntries(), { suffix: [1, 2, 3] }), READ())
dataScript('ZIP: extra fields and comments in the headers', zip([{ name: 'canvas.fig', data: small, extraLocal: [1, 2, 3, 4, 5], extraCentral: [9, 9], commentCentral: [7, 7, 7] }, { name: 'meta.json', data: meta }]), READ())
dataScript('ZIP: end record signature inside an entry', zip([{ name: 'canvas.fig', data: bytes(small, u32(0x06054b50), new Array(18).fill(0)), method: 0 }]), READ())
withEdit('ZIP: the first byte flipped in a small archive', base, { edit: 'flip', at: 0 })
withEdit('ZIP: the central signature flipped', base, { edit: 'flip', at: base.length - 22 - 40 })

// limits
const sized = (usize: number, csize = 10, name = 'a') => zip([{ name, data: utf8('x'), packed: new Uint8Array(csize), csize, usize, crc: 0 }])
const lim = (label: string, file: Uint8Array, limits: Op) => dataScript(label, file, [{ op: 'figReadVerifiedArchive', limits }])
lim('ZIP limits: too many entries', zip(okEntries()), { maxEntries: 2 })
lim('ZIP limits: entries at the limit', zip(okEntries()), { maxEntries: 3 })
lim('ZIP limits: an entry larger than the limit', sized(300_000), { maxEntryBytes: 262_144 })
lim('ZIP limits: an entry of exactly 256 KiB declared (ties in the size text)', sized(262_144 + 1), { maxEntryBytes: 262_144 })
lim('ZIP limits: an entry of 1.25 MiB declared', sized(1_310_720), { maxEntryBytes: 1_310_719 })
lim('ZIP limits: an entry of 0.75 MiB declared', sized(786_432), { maxEntryBytes: 786_431 })
lim('ZIP limits: the default entry limit', sized(0xffffffff), {})
lim('ZIP limits: the default entry limit, exactly 1 GiB plus one', sized(1_073_741_825), {})
lim('ZIP limits: ratio over the limit', sized(100 * 1024 * 1024, 1000), {})
lim('ZIP limits: ratio check skipped for an entry of exactly the threshold', sized(64 * 1024 * 1024, 10), {})
lim('ZIP limits: ratio check skipped without compressed bytes', sized(100 * 1024 * 1024, 0), {})
lim('ZIP limits: ratio threshold removed', sized(100 * 1024 * 1024, 1000), { compressionRatioFromBytes: null })
lim('ZIP limits: ratio limit removed', sized(100 * 1024 * 1024, 1000), { maxCompressionRatio: null })
lim('ZIP limits: ratio with small thresholds', sized(5000, 10), { compressionRatioFromBytes: 100, maxCompressionRatio: 3 })
lim('ZIP limits: ratio with fractional limits', sized(5000, 10), { compressionRatioFromBytes: 100.5, maxCompressionRatio: 3.5 })
lim('ZIP limits: ratio of a large expansion', sized(900_000_000, 1000), { compressionRatioFromBytes: 1, maxCompressionRatio: 150 })
lim('ZIP limits: the total passes the limit on the third entry', zip([
  { name: 'a', data: utf8('x'), packed: new Uint8Array(), csize: 0, usize: 1_073_741_824, crc: 0 },
  { name: 'b', data: utf8('x'), packed: new Uint8Array(), csize: 0, usize: 1_073_741_824, crc: 0 },
  { name: 'c', data: utf8('x'), packed: new Uint8Array(), csize: 0, usize: 1, crc: 0 }
]), {})
lim('ZIP limits: a small total limit', zip(okEntries()), { maxTotalBytes: 1000 })
lim('ZIP limits: a total of exactly the limit', zip([{ name: 'a', data: utf8('abcd'), method: 0 }]), { maxTotalBytes: 4 })
lim('ZIP limits: a fractional total limit', zip([{ name: 'a', data: utf8('abcd'), method: 0 }]), { maxTotalBytes: 3.5 })
lim('ZIP limits: a limit that is not a number', zip(okEntries()), { maxEntries: '3' })
lim('ZIP limits: limits that are no object', zip(okEntries()), 3 as never)

// --- container data: the data chunk ------------------------------------------------------------
const msg = (nodes: Record<string, unknown>[], blobs?: Uint8Array[]) =>
  getCompiledSchema().encodeMessage({
    type: 'NODE_CHANGES',
    sessionID: 0,
    ackID: 0,
    nodeChanges: nodes,
    ...(blobs ? { blobs: blobs.map((b) => ({ bytes: b })) } : {})
  })
const withData = (data: Uint8Array, schema = figSchemaDeflated) => container([schema, data])
const rawOps = (): Op[] => [{ op: 'figReadArchiveParts' }, { op: 'figParseBuffer' }, { op: 'figParseBuffer', headers: true }]

dataScript('CON: zstd data chunk', withData(zstdCompressSync(msg([DOC, PAGE, FRAME]))), rawOps())
dataScript('CON: zstd data chunk in two frames', withData(bytes(zstdCompressSync(msg([DOC, PAGE]).slice(0, 5)), zstdCompressSync(msg([DOC, PAGE]).slice(5)))), rawOps())
dataScript('CON: zstd data chunk with a skippable frame', withData(bytes(u32(0x184d2a50), u32(3), [1, 2, 3], zstdCompressSync(msg([DOC, PAGE])))), rawOps())
dataScript('CON: zstd chunk whose second frame is garbage', withData(bytes(zstdCompressSync(msg([DOC])), [1, 2, 3, 4, 5, 6, 7, 8, 9])), rawOps())
dataScript('CON: zstd chunk that is cut', withData(zstdCompressSync(msg([DOC, PAGE, FRAME])).slice(0, 12)), rawOps())
dataScript('CON: zstd chunk with a flipped byte', withData((() => { const z = zstdCompressSync(msg([DOC, PAGE, FRAME])); z[z.length - 8] ^= 0xff; return z })()), rawOps())
dataScript('CON: zstd magic only', withData(bytes([0x28, 0xb5, 0x2f, 0xfd])), rawOps())
dataScript('CON: zstd magic and a short header', withData(bytes([0x28, 0xb5, 0x2f, 0xfd, 0x20, 0, 0, 0])), rawOps())
const zstdFrame = (descriptor: number, size: number[], blocks: number[][], checksum = false) =>
  bytes([0x28, 0xb5, 0x2f, 0xfd, descriptor], size, ...blocks.map((b) => Uint8Array.from(b)), checksum ? [0, 0, 0, 0] : [])
const lastRaw = (n: number) => [...u32(((n << 3) | 1) >>> 0).slice(0, 3)]
dataScript('CON: zstd frame declaring 2 GiB (8-byte size)', withData(zstdFrame(0xe0, [...u32(0x80000000), ...u32(0)], [lastRaw(0)])), rawOps())
dataScript('CON: zstd frame declaring 2 GiB (4-byte size, single segment)', withData(zstdFrame(0xa0, u32(0x80000000), [lastRaw(0)])), rawOps())
dataScript('CON: zstd frame declaring 100 MiB in a few bytes (ratio)', withData(zstdFrame(0xa0, u32(100 * 1024 * 1024), [lastRaw(0)])), rawOps())
dataScript('CON: zstd frame declaring 200 bytes in a window frame', withData(zstdFrame(0x40, [0x10, ...u16(500 - 256)], [lastRaw(0)])), rawOps())
dataScript('CON: zstd frame with a one-byte size', withData(zstdFrame(0x20, [200], [lastRaw(0)])), rawOps())
dataScript('CON: zstd frame with dictionary id bytes', withData(zstdFrame(0x21, [1, 200], [lastRaw(0)])), rawOps())
dataScript('CON: zstd frame with a dictionary id of 4 bytes and a checksum', withData(zstdFrame(0x27, [0, 0, 0, 0, 5], [lastRaw(0)], true)), rawOps())
dataScript('CON: zstd frame without a declared size, raw and RLE blocks', withData(zstdFrame(0x00, [0x10], [[...u32(((5 << 3) | 0) >>> 0).slice(0, 3), 1, 2, 3, 4, 5], [...u32(((7 << 3) | 2 | 1) >>> 0).slice(0, 3), 9]])), rawOps())
dataScript('CON: zstd frame with a reserved block type', withData(zstdFrame(0x00, [0x10], [[...u32(((5 << 3) | 6 | 1) >>> 0).slice(0, 3)]])), rawOps())
dataScript('CON: zstd frame whose blocks run out', withData(zstdFrame(0x00, [0x10], [[...u32(((5 << 3) | 0) >>> 0).slice(0, 3), 1, 2]])), rawOps())
dataScript('CON: zstd frame cut inside the size', withData(bytes([0x28, 0xb5, 0x2f, 0xfd, 0xe0, 1, 2, 3, 4, 5, 6, 7])), rawOps())
dataScript('CON: zstd frame whose checksum is cut', withData(zstdFrame(0x24, [0x10, 0x05], [lastRaw(0)]).slice(0, -1)), rawOps())
dataScript('CON: zstd chunk starting with a skippable frame only', withData(bytes(u32(0x184d2a5f), u32(0))), rawOps())
const pattern = (size: number) => new Uint8Array(size).map((_, i) => (i * 7) % 13)
const noSize = { params: { [zlibConstants.ZSTD_c_contentSizeFlag]: 0 } }
dataScript('CON: zstd frame without a size that expands past the cap', withData(zstdCompressSync(pattern(100 * 1024 * 1024), noSize)), [{ op: 'figReadArchiveParts' }])
dataScript('CON: zstd frame without a size that stays inside the cap', withData(zstdCompressSync(msg([DOC, PAGE, FRAME]), noSize)), rawOps())
dataScript('CON: deflate data chunk', withData(deflateSync(msg([DOC, PAGE]))), rawOps())
dataScript('CON: empty data chunk', withData(new Uint8Array()), rawOps())
dataScript('CON: data chunk that does not inflate', withData(bytes([1, 2, 3, 4, 5, 6, 7])), rawOps())
dataScript('CON: data chunk with a stored block', withData(bytes([1, 3, 0, 0xfc, 0xff, 1, 2, 3])), rawOps())
dataScript('CON: data chunk that inflates to a bad message', withData(deflateSync(utf8('not a kiwi message'))), rawOps())
dataScript('CON: data chunk inflating to the empty message', withData(deflateSync(bytes([0]))), rawOps())
dataScript('CON: data chunk inflating to nothing', withData(deflateSync(new Uint8Array())), rawOps())
dataScript('CON: a deflate bomb in the data chunk (ratio)', withData(deflateSync(new Uint8Array(70 * 1024 * 1024))), rawOps())
dataScript('CON: 64 MiB of zeros is not over the ratio threshold', withData(deflateSync(new Uint8Array(64 * 1024 * 1024))), [{ op: 'figReadArchiveParts' }])
dataScript('CON: a deflate bomb in the schema chunk', container([deflateSync(new Uint8Array(70 * 1024 * 1024)), deflateSync(msg([DOC]))]), rawOps())
dataScript('CON: schema chunk that does not inflate', container([bytes([1, 2, 3]), deflateSync(msg([DOC]))]), rawOps())
dataScript('CON: schema chunk that is no schema', container([deflateSync(utf8('this is no kiwi schema')), deflateSync(msg([DOC]))]), rawOps())
dataScript('CON: empty schema chunk', container([new Uint8Array(), deflateSync(msg([DOC]))]), rawOps())
dataScript('CON: schema chunk that is not deflated at all', container([figSchemaBytes, deflateSync(msg([DOC]))]), rawOps())
dataScript('CON: version numbers', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE]))], 'fig-kiwi', 0xffffffff), rawOps())
dataScript('CON: version zero in a board', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE]))], 'fig-jam.', 0), rawOps())
dataScript('CON: a header that is not one', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE]))], 'fig-kiwX'), rawOps())
dataScript('CON: a header with a byte order mark', bytes([0xef, 0xbb, 0xbf], container([figSchemaDeflated, deflateSync(msg([DOC]))])), rawOps())
dataScript('CON: three chunks, the third not a PNG', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE])), utf8('zzz')]), rawOps())
dataScript('CON: three chunks, the third a PNG', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE])), PNG]), rawOps())
dataScript('CON: four chunks, the fourth a PNG', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE])), utf8('zzz'), PNG]), rawOps())
dataScript('CON: five chunks, two PNGs', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE])), PNG, utf8('a'), PNG.slice(0, PNG.length - 1)]), rawOps())
dataScript('CON: PNG header only as a thumbnail', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE])), PNG.slice(0, 33)]), rawOps())
dataScript('CON: a JPEG as the third chunk', container([figSchemaDeflated, deflateSync(msg([DOC, PAGE])), bytes([0xff, 0xd8, 0xff, 0xe0, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 0xff, 0xc0, 0, 11, 8, 0, 4, 0, 4, 1, 1, 17, 0])]), rawOps())
dataScript('CON: only the header and a short chunk', bytes([...utf8('fig-kiwi'), ...u32(101), ...u32(2), 1]), rawOps())
dataScript('CON: only the header and a chunk with no room for another', bytes([...utf8('fig-kiwi'), ...u32(101), ...u32(1), 1, 2, 3]), rawOps())
dataScript('CON: header, version and one empty chunk, then three bytes', bytes([...utf8('fig-kiwi'), ...u32(101), ...u32(0), 1, 2, 3]), rawOps())
dataScript('CON: two empty chunks', container([new Uint8Array(), new Uint8Array()]), rawOps())

// --- container data: the message ---------------------------------------------------------------
const pd = (pluginID: string, key: string, value: string) => ({ pluginID, key, value })
const rl = (pluginID: string, command: string, message: string, isDeleted: boolean) => ({ pluginID, command, message, isDeleted })
const full = (nodes: Record<string, unknown>[], blobs?: Uint8Array[]) => canvas(nodes, { blobs })
dataScript('PAR: no nodes', full([]), rawOps())
dataScript('PAR: a message without nodeChanges', withData(deflateSync(getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', sessionID: 1, ackID: 2 }))), rawOps())
dataScript('PAR: a message of another type', withData(deflateSync(getCompiledSchema().encodeMessage({ type: 'JOIN_START', sessionID: 1, ackID: 2, nodeChanges: [DOC] }))), rawOps())
dataScript('PAR: one node, no blobs', full([DOC]), rawOps())
dataScript('PAR: blobs of several sizes', full([DOC, PAGE], [new Uint8Array(), utf8('abc'), new Uint8Array(1000).map((_, i) => i)]), rawOps())
dataScript('PAR: plugin data repeated in full is kept once', full([
  node(0, null, 'DOCUMENT', { pluginData: [pd('p', 'k', 'v'), pd('p', 'k', 'v'), pd('p', 'k', 'w'), pd('q', 'k', 'v'), pd('p', 'k', 'v'), pd('p', 'k2', 'v')] }),
  node(1, 0, 'CANVAS', { pluginData: [pd('p', 'k', 'v')] }),
  node(2, 1, 'FRAME', { pluginData: [pd('a', 'b', 'c'), pd('a', 'b', 'c')] }),
  node(3, 1, 'FRAME', { pluginData: [] }),
  node(4, 1, 'FRAME', { pluginData: [pd('x', 'y', 'z'), pd('x', 'y', 'z'), pd('x', 'y', 'z')] })
]), rawOps())
dataScript('PAR: empty strings in plugin data', full([
  node(0, null, 'DOCUMENT', { pluginData: [pd('', '', ''), pd('', '', ''), pd('', 'k', '')] })
]), rawOps())
dataScript('PAR: relaunch data repeated in full is kept once', full([
  node(0, null, 'DOCUMENT', { pluginRelaunchData: [rl('p', 'c', 'm', false), rl('p', 'c', 'm', false), rl('p', 'c', 'm', true), rl('p', 'c', 'n', false), rl('p', 'd', 'm', false), rl('q', 'c', 'm', false)] }),
  node(1, 0, 'CANVAS', { pluginRelaunchData: [rl('p', 'c', 'm', true), rl('p', 'c', 'm', true)], pluginData: [pd('a', 'b', 'c'), pd('a', 'b', 'c')] }),
  node(2, 1, 'FRAME', { pluginRelaunchData: [rl('p', 'c', 'm', true)] })
]), rawOps())
dataScript('PAR: a lone surrogate in plugin data', full([
  node(0, null, 'DOCUMENT', { pluginData: [pd('p', 'k', 'v'), pd('p', 'k', 'v')] })
]), rawOps())
dataScript('PAR: unicode in names and plugin data', full([
  node(0, null, 'DOCUMENT', { name: 'Ünï 😀 end', pluginData: [pd('😀', 'ключ', '值'), pd('😀', 'ключ', '值')] })
]), rawOps())
dataScript('PAR: kind board', canvas([DOC, PAGE, FRAME], { kind: 'board', version: 7 }), rawOps())
dataScript('PAR: a message with a large version and many nodes', canvas([DOC, PAGE, ...Array.from({ length: 300 }, (_, i) => node(i + 2, 1, 'FRAME', { name: `frame ${i}`, size: { x: i, y: i * 2 }, opacity: i / 300 }))], { version: 1234567 }), rawOps())
dataScript('PAR: a message with an unknown field id', withData(deflateSync(bytes([...getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', nodeChanges: [DOC] }).slice(0, -1), 120, 1, 0]))), rawOps())

// a custom schema, to reach the shapes the Figma schema never produces
const custom = (text: string) => deflateSync(encodeBinarySchema(parseSchema(text)))
const customCanvas = (text: string, message: Record<string, unknown>): Uint8Array => {
  const schema = parseSchema(text)
  const data = compileSchema(schema).encodeMessage?.(message)
  if (!data) throw new Error('the custom schema has no Message')
  return container([custom(text), deflateSync(data)])
}
const NC = 'message NodeChange { string name = 1; uint a = 2; PluginData[] pluginData = 3; }\nmessage PluginData { string pluginID = 1; string key = 2; string value = 3; }\n'
const nodes = [{ name: 'x', a: 1 }, { name: 'y', a: 2 }]
dataScript('PAR: a schema without Message', container([custom('message Other { string a = 1; }'), deflateSync(bytes([0]))]), rawOps())
dataScript('PAR: blobs whose bytes is a string', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; Blob[] blobs = 2; }\nmessage Blob { string bytes = 1; }', { nodeChanges: nodes, blobs: [{ bytes: '123' }, { bytes: 'a1' }, { bytes: '' }, { bytes: '300' }] }), rawOps())
dataScript('PAR: blobs whose bytes is a list of numbers', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; Blob[] blobs = 2; }\nmessage Blob { uint[] bytes = 1; }', { nodeChanges: nodes, blobs: [{ bytes: [1, 2, 300, 70000] }, { bytes: [] }] }), rawOps())
dataScript('PAR: blobs whose bytes is a list of strings and bools', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; Blob[] blobs = 2; }\nmessage Blob { string[] bytes = 1; }', { nodeChanges: nodes, blobs: [{ bytes: ['7', 'x', ''] }] }), rawOps())
dataScript('PAR: blobs whose bytes is a number', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; Blob[] blobs = 2; }\nmessage Blob { uint bytes = 1; }', { nodeChanges: nodes, blobs: [{ bytes: 5 }] }), rawOps())
dataScript('PAR: blobs without a bytes field', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; Blob[] blobs = 2; }\nmessage Blob { string other = 1; }', { nodeChanges: nodes, blobs: [{ other: 'q' }, {}] }), rawOps())
dataScript('PAR: blobs that are strings', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; string[] blobs = 2; }', { nodeChanges: nodes, blobs: ['a', 'b'] }), rawOps())
dataScript('PAR: blobs that are numbers', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; uint[] blobs = 2; }', { nodeChanges: nodes, blobs: [1, 2] }), rawOps())
dataScript('PAR: blobs that are not a list', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; Blob blobs = 2; }\nmessage Blob { byte[] bytes = 1; }', { nodeChanges: nodes, blobs: { bytes: Uint8Array.of(1, 2) } }), rawOps())
dataScript('PAR: nodeChanges that are not a list', customCanvas('message Message { NodeChange nodeChanges = 1; }\nmessage NodeChange { string name = 1; }', { nodeChanges: { name: 'x' } }), rawOps())
dataScript('PAR: nodeChanges that are strings', customCanvas('message Message { string[] nodeChanges = 1; }', { nodeChanges: ['a'] }), rawOps())
dataScript('PAR: no nodeChanges but blobs', customCanvas('message Message { Blob[] blobs = 2; }\nmessage Blob { byte[] bytes = 1; }', { blobs: [{ bytes: Uint8Array.of(1) }] }), rawOps())
dataScript('PAR: plugin data on a custom node', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; }', { nodeChanges: [{ name: 'x', pluginData: [pd('a', 'b', 'c'), pd('a', 'b', 'c')] }] }), rawOps())
dataScript('PAR: plugin data with missing fields', customCanvas('message Message { NodeChange[] nodeChanges = 1; }\nmessage NodeChange { PluginData[] pluginData = 3; }\nmessage PluginData { string pluginID = 1; }', { nodeChanges: [{ pluginData: [{ pluginID: 'a' }, { pluginID: 'a' }, {}, {}, { pluginID: 'undefined' }] }] }), rawOps())
dataScript('PAR: plugin data whose fields are numbers', customCanvas('message Message { NodeChange[] nodeChanges = 1; }\nmessage NodeChange { PluginData[] pluginData = 3; PluginRelaunchData[] pluginRelaunchData = 4; }\nmessage PluginData { uint pluginID = 1; int key = 2; float value = 3; }\nmessage PluginRelaunchData { bool pluginID = 1; int64 command = 2; uint64 message = 3; byte isDeleted = 4; }', { nodeChanges: [{ pluginData: [{ pluginID: 1, key: -2, value: 0.5 }, { pluginID: 1, key: -2, value: 0.5 }, { pluginID: 1, key: -2, value: 1.5 }], pluginRelaunchData: [{ pluginID: true, command: 5n, message: 6n, isDeleted: 1 }, { pluginID: true, command: 5n, message: 6n, isDeleted: 1 }] }] }), rawOps())
dataScript('PAR: a node field that is not a message', customCanvas('message Message { NodeChange[] nodeChanges = 1; }\nstruct Pair { int a; int b; }\nmessage NodeChange { Pair pluginData = 3; string name = 1; }', { nodeChanges: [{ pluginData: { a: 1, b: 2 }, name: 'n' }] }), rawOps())
dataScript('PAR: enums with unknown values', customCanvas('enum Kind { A = 1; B = 2; }\nmessage Message { NodeChange[] nodeChanges = 1; }\nmessage NodeChange { Kind type = 1; }', { nodeChanges: [{ type: 'A' }, { type: 'B' }] }), rawOps())
dataScript('PAR: the real schema with an extra header-only field list', customCanvas('message Message { NodeChange[] nodeChanges = 1; }\nmessage NodeChange { string name = 1; string phase = 2; string key = 3; uint version = 4; }', { nodeChanges: [{ name: 'a', phase: 'REMOVED', key: 'k', version: 1 }] }), rawOps())

// --- records of an archive, and their pages ----------------------------------------------------
const pageIds = (...ids: string[]) => ids
const tree = (nodes: Record<string, unknown>[]) => zip([{ name: 'canvas.fig', data: canvas(nodes), method: 0 }])
const cyc = [
  node(0, null, 'DOCUMENT'),
  node(1, 0, 'CANVAS'),
  node(2, 1, 'FRAME'),
  node(3, 2, 'TEXT'),
  node(4, 5, 'FRAME'),
  node(5, 4, 'FRAME'),
  node(6, 99, 'FRAME'),
  node(7, 7, 'FRAME'),
  node(8, 0, 'FRAME'),
  node(9, 1, 'CANVAS'),
  node(10, 9, 'FRAME')
]
dataScript('REC: pages through parents, a cycle, a missing parent, a self-parent', tree(cyc), [
  { op: 'figRecordPages', ids: pageIds('0:3', '0:2', '0:1', '0:0', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:99', '5:5', '') }
])
dataScript('REC: pages of a flat archive', zip(okEntries()), [{ op: 'figRecordPages', ids: [] }, { op: 'figRecordPages', ids: ['0:2', '0:0'] }])
dataScript('REC: duplicate guids, the last record wins', tree([node(0, null, 'DOCUMENT'), node(1, 0, 'CANVAS'), node(2, 1, 'FRAME'), node(2, 0, 'FRAME'), node(3, 2, 'TEXT')]), [
  { op: 'figRecordPages', ids: ['0:2', '0:3', '0:1'] }
])
dataScript('REC: a record without a parent or type', tree([node(0, null, 'DOCUMENT'), { guid: { sessionID: 2, localID: 5 } }, { guid: { sessionID: 2, localID: 6 }, parentIndex: { guid: { sessionID: 2, localID: 5 }, position: 'a' } }, node(1, 0, 'CANVAS')]), [
  { op: 'figRecordPages', ids: ['2:5', '2:6', '0:1'] }
])
dataScript('REC: records with unknown enum type', tree([node(0, null, 'DOCUMENT'), { ...node(1, 0, 'CANVAS'), type: undefined }]), [{ op: 'figRecordPages', ids: ['0:1', '0:0'] }])
dataScript('REC: ids that are not strings', tree(cyc), [{ op: 'figRecordPages', ids: [1] }, { op: 'figRecordPages' }, { op: 'figRecordPages', ids: 'x' }])
dataScript('REC: an archive with no nodes', zip([{ name: 'canvas.fig', data: canvas([]), method: 0 }]), [{ op: 'figRecordPages', ids: ['0:1'] }])
dataScript('REC: a raw canvas', canvas(cyc), [{ op: 'figRecordPages', ids: ['0:3', '0:10', '0:0'] }])
dataScript('REC: a canvas with symbol data', tree([node(0, null, 'DOCUMENT'), node(1, 0, 'CANVAS'), node(2, 1, 'INSTANCE', { symbolData: { symbolID: { sessionID: 0, localID: 5 } } })]), [{ op: 'figRecordPages', ids: ['0:2'] }])
dataScript('REC: a file that is no archive', utf8('nope'), [{ op: 'figRecordPages', ids: ['0:1'] }])
dataScript('REC: a corrupt message', container([figSchemaDeflated, deflateSync(bytes([1, 2, 3, 4]))]), [{ op: 'figRecordPages', ids: ['0:1'] }])
dataScript('REC: schema without Message', container([custom('message Other { string a = 1; }'), deflateSync(bytes([0]))]), [{ op: 'figRecordPages', ids: ['0:1'] }])

// --- raw deflate streams in a ZIP entry, to match fflate's errors and its laxness ----------------
{
  const seen = new Map<string, number>()
  const ops: Op[] = []
  const attempt = (packed: Uint8Array, usize: number) => {
    let label = 'ok'
    try {
      label = `ok ${inflateSync(packed, { out: new Uint8Array(usize) }).length}`
    } catch (error) {
      label = String(error)
    }
    seen.set(label, (seen.get(label) ?? 0) + 1)
    const file = zip([{ name: 'a', data: new Uint8Array(usize), packed, csize: packed.length, usize, crc: crc32(new Uint8Array(usize)) }])
    ops.push({ op: 'figReadVerifiedArchive', data: b64(file) })
  }
  for (let i = 0; i < 160; i++) {
    const length = 1 + Math.floor(rand() * 24)
    attempt(Uint8Array.from({ length }, () => Math.floor(rand() * 256)), Math.floor(rand() * 80))
  }
  for (let i = 0; i < 80; i++) {
    const source = Uint8Array.from({ length: 20 + Math.floor(rand() * 400) }, () => Math.floor(rand() * (i % 2 ? 256 : 6)))
    const packed = deflateSync(source).slice()
    const flips = 1 + Math.floor(rand() * 3)
    for (let k = 0; k < flips; k++) packed[Math.floor(rand() * packed.length)] ^= 1 << Math.floor(rand() * 8)
    attempt(packed, i % 3 === 0 ? source.length : Math.floor(rand() * source.length * 1.2))
  }
  coverage.push('ZIP: random and damaged deflate streams')
  figLines.push(JSON.stringify([{ op: 'editorCreate' }, ...ops]))
  coverage.push(`  (outcomes: ${[...seen.keys()].sort().join(' | ')})`)
}

// the schema says one thing, the data another: unknown field ids in a record and in the message
{
  const mismatched = (schemaText: string, dataText: string, message: Record<string, unknown>) => {
    const data = compileSchema(parseSchema(dataText)).encodeMessage?.(message)
    if (!data) throw new Error('the data schema has no Message')
    return container([custom(schemaText), deflateSync(data)])
  }
  const narrow = 'message Message { NodeChange[] nodeChanges = 1; }\nmessage NodeChange { string name = 1; }'
  const wide = 'message Message { NodeChange[] nodeChanges = 1; }\nmessage NodeChange { string name = 1; uint extra = 9; }'
  const recordOps: Op[] = [{ op: 'figRecordPages', ids: ['0:1'] }, ...rawOps()]
  dataScript('REC: a record field the schema does not know', mismatched(narrow, wide, { nodeChanges: [{ name: 'a', extra: 3 }] }), recordOps)
  dataScript('REC: a message field the schema does not know', mismatched(narrow, 'message Message { NodeChange[] nodeChanges = 1; string extra = 7; }\nmessage NodeChange { string name = 1; }', { nodeChanges: [{ name: 'a' }], extra: 'x' }), recordOps)
  dataScript('REC: a message field that is skipped', customCanvas(NC + 'message Message { NodeChange[] nodeChanges = 1; string note = 4; uint[] numbers = 5; }', { nodeChanges: nodes, note: 'n', numbers: [1, 2] }), [{ op: 'figRecordPages', ids: ['0:1'] }])
  dataScript('REC: nodeChanges that are strings', customCanvas('message Message { string[] nodeChanges = 1; }', { nodeChanges: ['a'] }), recordOps)
  dataScript('REC: nodeChanges that are numbers', customCanvas('message Message { uint[] nodeChanges = 1; }', { nodeChanges: [1] }), recordOps)
  dataScript('REC: nodeChanges that are not an array', customCanvas('message Message { NodeChange nodeChanges = 1; }\nmessage NodeChange { string name = 1; }', { nodeChanges: { name: 'x' } }), recordOps)
  dataScript('REC: records with guid, parent, type and skipped fields in a custom schema', customCanvas('enum NodeType { DOCUMENT = 1; CANVAS = 2; }\nstruct GUID { uint sessionID; uint localID; }\nmessage ParentIndex { GUID guid = 1; string position = 2; }\nmessage NodeChange { GUID guid = 1; ParentIndex parentIndex = 2; NodeType type = 3; string name = 4; float[] sizes = 5; ParentIndex[] more = 6; GUID symbolData = 7; }\nmessage Message { NodeChange[] nodeChanges = 1; }', { nodeChanges: [{ guid: { sessionID: 0, localID: 0 }, type: 'DOCUMENT', name: 'd', sizes: [1.5, 2] }, { guid: { sessionID: 0, localID: 1 }, parentIndex: { guid: { sessionID: 0, localID: 0 }, position: 'a' }, type: 'CANVAS', more: [{ guid: { sessionID: 1, localID: 1 }, position: 'b' }], symbolData: { sessionID: 3, localID: 4 } }] }), [{ op: 'figRecordPages', ids: ['0:1', '0:0', '3:4'] }, ...rawOps()])
}

// --- argument errors of the operations ---------------------------------------------------------
coverage.push('driver: argument errors')
figLines.push(
  JSON.stringify([
    { op: 'editorCreate' },
    { op: 'figFile', name: 'f' },
    { op: 'figFile', data: 'AA==' },
    { op: 'figFile', name: 'f', data: 'AAAA' },
    { op: 'figFile', name: 'f', data: 'AAAA' },
    { op: 'figReadVerifiedArchive' },
    { op: 'figReadVerifiedArchive', file: 'missing' },
    { op: 'figReadVerifiedArchive', file: 3 },
    { op: 'figReadVerifiedArchive', data: 3 },
    { op: 'figReadVerifiedArchive', file: 'f', edits: 'x' },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [3] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{}] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'nope' }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'flip' }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'flip', at: 3 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'flip', at: -1 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'flip', at: 1.5 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'set', at: 0 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'set', at: 2, bytes: 'AAAA' }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'truncate', at: 4 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'append' }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'cut', at: 0 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'cut', at: 0, length: -1 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'cut', at: 2, length: 5 }] },
    { op: 'figReadVerifiedArchive', file: 'f', edits: [{ edit: 'cut', at: 0, length: 3 }] },
    { op: 'figReadArchiveParts', file: 'f' },
    { op: 'figParseBuffer', file: 'f', headers: 'yes' },
    { op: 'figRecordPages', file: 'f', ids: ['a'] }
  ])
)

// Regression (E9m, seed 363389414): figReadArchiveParts -> damaged figParseBuffer ->
// figParseBuffer(headers: true) must decode wholeHashes via the same @pairdraw/kiwi/schema-runtime
// module instance as parseFigBuffer (even in symlinked clean worktree copies).
coverage.push('driver: headers wholeHashes after damaged parse')
figLines.push(
  JSON.stringify([
    { op: 'editorCreate' },
    {
      op: 'figReadArchiveParts',
      data: 'ZmlnLWtpd2llAAAAZAAAAE2MQQqFMBBDM9PPd+Gt1I0LxStMcVCxVqEqeHtbBHGVhCTv1669lqP4QcHGy6LIQYIMvLljmHwlu4DJdJ9knqqu0nbWKwqf4o70NY2GIInG/kUHgMi61Qb8iYtoItJeeywyohseAAAADcLBDQAQAMDAtjE063gbzggkZ04SF/U57HT3QOAB'
    },
    {
      op: 'figParseBuffer',
      data: 'ZmlnLWtpd2llAAAAZAAAAE2MZQqFMBBDM9PPd+Gt1I0LxStMcVCxVqEqeHtbBHGVhCTv1669lqP4QcHGy6LIQYIMvLljmHwlu4DJdJ9knqqu0nbWKwqf4o70NY2GIInG/kUHgMi61Qb8iYtoItJeeywyohseAAAADcLBDQAQAMDAtjE063gbzggkZ04SF/U57HT3QOAB'
    },
    {
      op: 'figParseBuffer',
      headers: true,
      data: 'ZmlnLWtpd2llAAAAZAAAAE2MQQqFMBBDM9PPd+Gt1I0LxStMcVCxVqEqeHtbBHGVhCTv1669lqP4QcHGy6LIQYIMvLljmHwlu4DJdJ9knqqu0nbWKwqf4o70NY2GIInG/kUHgMi61Qb8iYtoItJeeywyohseAAAADcLBDQAQAMDAtjE063gbzggkZ04SF/U57HT3QOAB'
    }
  ])
)
