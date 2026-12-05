import type { Zstd } from '@hpcc-js/wasm-zstd'
import { deflateSync, Inflate } from 'fflate'

import { isZstdCompressed } from './protocol'

export const FIG_KIWI_DEFAULT_VERSION = 101

/**
 * The header a canvas starts with. Figma's design files and FigJam boards differ only here:
 * a board's `.jam` archive holds the same records under `fig-jam.`.
 */
export const FIG_FILE_HEADERS = { design: 'fig-kiwi', board: 'fig-jam.' } as const

/** What a canvas is for, by its header. */
export type FigFileKind = keyof typeof FIG_FILE_HEADERS

/** The kind a canvas's header names, or null when it is no Figma canvas. */
export function figFileKind(binary: Uint8Array): FigFileKind | null {
  const header = new TextDecoder().decode(binary.slice(0, 8))
  if (header === FIG_FILE_HEADERS.design) return 'design'
  if (header === FIG_FILE_HEADERS.board) return 'board'
  return null
}

/** Compresses a fig-kiwi data chunk. */
export type FigDataCompressor = (data: Uint8Array) => Uint8Array

/** Decompresses a fig-kiwi data chunk, zstd or deflate. */
export type FigDataDecompressor = (data: Uint8Array) => Uint8Array

/** The zstd level Figma itself saves with. */
export const FIG_ZSTD_DEFAULT_LEVEL = 3

type BunZstdCompress = (data: Uint8Array, options?: { level?: number }) => Uint8Array
type BunZstdDecompress = (data: Uint8Array) => Uint8Array

function bunZstdCompress(): BunZstdCompress | undefined {
  const g = globalThis as { Bun?: { zstdCompressSync?: BunZstdCompress } }
  return g.Bun?.zstdCompressSync
}

function bunZstdDecompress(): BunZstdDecompress | undefined {
  const g = globalThis as { Bun?: { zstdDecompressSync?: BunZstdDecompress } }
  return g.Bun?.zstdDecompressSync
}

/**
 * Bun's zstd at its default level, or deflate where zstd needs loading first. Figma reads both,
 * so writers that cannot wait, such as the clipboard, use this one.
 */
export const defaultFigDataCompressor: FigDataCompressor = (data) =>
  bunZstdCompress()?.(data) ?? deflateSync(data)

let wasmZstd: Zstd | undefined
let wasmZstdLoading: Promise<Zstd> | undefined

/** The WebAssembly zstd, loaded once; a failed load is retried on the next call. */
function loadWasmZstd(): Promise<Zstd> {
  wasmZstdLoading ??= import('@hpcc-js/wasm-zstd')
    .then(({ Zstd }) => Zstd.load())
    .then((zstd) => (wasmZstd = zstd))
    .catch((error: unknown) => {
      wasmZstdLoading = undefined
      throw error
    })
  return wasmZstdLoading
}

/** The WebAssembly zstd encoder at `level`. */
export async function loadWasmFigDataCompressor(
  level = FIG_ZSTD_DEFAULT_LEVEL
): Promise<FigDataCompressor> {
  const zstd = await loadWasmZstd()
  return (data) => zstd.compress(data, level)
}

/**
 * A zstd compressor at `level`: Bun's own where it runs, the WebAssembly build elsewhere. Figma
 * opens every level, but only frames that declare their decompressed size, which both write.
 */
export async function loadFigDataCompressor(
  level = FIG_ZSTD_DEFAULT_LEVEL
): Promise<FigDataCompressor> {
  const native = bunZstdCompress()
  if (native) return (data) => native(data, { level })
  return loadWasmFigDataCompressor(level)
}

/** The WebAssembly zstd decoder. */
export async function loadWasmFigDataDecompressor(): Promise<FigDataDecompressor> {
  const zstd = await loadWasmZstd()
  return (data) => {
    if (!isZstdCompressed(data)) return inflateFigKiwiChunk(data)
    assertZstdAllowed(data)
    return zstd.decompress(data)
  }
}

/**
 * Makes `decompressFigKiwiData` ready for zstd chunks: Bun's own zstd needs nothing, the
 * WebAssembly build elsewhere loads once. Every path that opens a `.fig` synchronously awaits
 * this first, so a document session, its worker, and the patches they write never wait.
 */
export async function loadFigDataDecompressor(): Promise<FigDataDecompressor> {
  if (!bunZstdDecompress()) await loadWasmZstd()
  return decompressFigKiwiData
}

/**
 * What a data chunk may unpack to, so a small crafted file or clipboard paste cannot exhaust
 * memory. The same bounds as the `.fig` ZIP reader's `DEFAULT_ARCHIVE_LIMITS` in `@pairdraw/fig`:
 * room for any real canvas, while a chunk over 64 MiB that expands more than 200 times is a bomb.
 */
export const FIG_DATA_LIMITS = {
  maxBytes: 1024 * 1024 * 1024,
  compressionRatioFromBytes: 64 * 1024 * 1024,
  maxCompressionRatio: 200
} as const

function megabytes(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`
}

/** Throws when `compressed` bytes unpacking to `bytes` breaks `FIG_DATA_LIMITS`. */
function assertDataSizeAllowed(bytes: number, compressed: number): void {
  const limits = FIG_DATA_LIMITS
  if (bytes > limits.maxBytes)
    throw new RangeError(
      `fig-kiwi data unpacks to more than ${megabytes(limits.maxBytes)} (${megabytes(bytes)})`
    )
  if (bytes > limits.compressionRatioFromBytes && bytes > compressed * limits.maxCompressionRatio)
    throw new RangeError(
      `fig-kiwi data expands ${Math.round(bytes / compressed)} times to ${megabytes(bytes)}, more than ${limits.maxCompressionRatio} times allowed`
    )
}

/** Input fed per step; deflate expands at most about 1032 times, so each step stays small. */
const INFLATE_STEP_BYTES = 4096

/**
 * A deflated fig-kiwi chunk, the schema or the data, unpacked and stopped as soon as its output
 * breaks `FIG_DATA_LIMITS`.
 */
export function inflateFigKiwiChunk(compressed: Uint8Array): Uint8Array {
  const chunks: Uint8Array[] = []
  let size = 0
  const inflater = new Inflate((chunk) => {
    size += chunk.length
    assertDataSizeAllowed(size, compressed.length)
    chunks.push(chunk)
  })
  try {
    for (let start = 0; start < compressed.length; start += INFLATE_STEP_BYTES) {
      const end = start + INFLATE_STEP_BYTES
      inflater.push(compressed.subarray(start, end), end >= compressed.length)
    }
    if (compressed.length === 0) inflater.push(compressed, true)
  } catch (error) {
    if (error instanceof RangeError) throw error
    throw new Error('Failed to decompress fig-kiwi data')
  }
  const output = new Uint8Array(size)
  let offset = 0
  for (const chunk of chunks) {
    output.set(chunk, offset)
    offset += chunk.length
  }
  return output
}

/** The most one zstd block unpacks to (RFC 8878, Block_Maximum_Size). */
const ZSTD_MAX_BLOCK_BYTES = 128 * 1024

/**
 * The most a zstd chunk unpacks to, read from its frame headers before any of it is unpacked:
 * for every frame, the most its blocks can produce, or its declared content size if that is
 * larger. A declared size alone is not trusted, since a decoder may unpack past it before it
 * notices the lie. Throws when the frames are malformed.
 */
function zstdUnpackedBound(data: Uint8Array): number {
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength)
  const corrupt = () => new Error('Failed to decompress fig-kiwi data: malformed zstd frame')
  let total = 0
  let at = 0
  while (at < data.length) {
    if (at + 8 > data.length) throw corrupt()
    const magic = view.getUint32(at, true)
    if ((magic & 0xfffffff0) === 0x184d2a50) {
      at += 8 + view.getUint32(at + 4, true)
      continue
    }
    if (magic !== 0xfd2fb528) throw corrupt()
    const descriptor = data[at + 4]
    const sizeFlag = descriptor >> 6
    const singleSegment = (descriptor & 0x20) !== 0
    const hasChecksum = (descriptor & 0x04) !== 0
    const dictionaryBytes = [0, 1, 2, 4][descriptor & 0x03]
    const sizeBytes = [singleSegment ? 1 : 0, 2, 4, 8][sizeFlag]
    let cursor = at + 5 + (singleSegment ? 0 : 1) + dictionaryBytes
    if (cursor + sizeBytes > data.length) throw corrupt()
    let declared: number | null = null
    if (sizeBytes === 1) declared = data[cursor]
    else if (sizeBytes === 2) declared = view.getUint16(cursor, true) + 256
    else if (sizeBytes === 4) declared = view.getUint32(cursor, true)
    else if (sizeBytes === 8)
      declared = view.getUint32(cursor, true) + view.getUint32(cursor + 4, true) * 2 ** 32
    cursor += sizeBytes
    let blockBound = 0
    for (let last = false; !last;) {
      if (cursor + 3 > data.length) throw corrupt()
      const header = data[cursor] | (data[cursor + 1] << 8) | (data[cursor + 2] << 16)
      last = (header & 1) === 1
      const type = (header >> 1) & 3
      const size = header >>> 3
      if (type === 3) throw corrupt()
      blockBound += type === 2 ? ZSTD_MAX_BLOCK_BYTES : size
      cursor += 3 + (type === 1 ? 1 : size)
    }
    at = cursor + (hasChecksum ? 4 : 0)
    if (at > data.length) throw corrupt()
    total += Math.max(declared ?? 0, blockBound)
  }
  return total
}

/** Refuses a zstd chunk that would break `FIG_DATA_LIMITS`, before any of it is unpacked. */
function assertZstdAllowed(compressed: Uint8Array): void {
  assertDataSizeAllowed(zstdUnpackedBound(compressed), compressed.length)
}

function decompressZstd(compressed: Uint8Array): Uint8Array {
  assertZstdAllowed(compressed)
  const native = bunZstdDecompress()
  if (native) {
    // Bun returns a Node Buffer, whose `slice` is a view: a reader slicing byte arrays out of
    // the message would then hand out views of the whole message, which `structuredClone`
    // copies in full each time. A plain Uint8Array over the same memory slices by copying.
    const buffer = native(compressed)
    return new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength)
  }
  if (!wasmZstd)
    throw new Error('Zstd is not loaded: await loadFigDataDecompressor() before reading')
  return wasmZstd.decompress(compressed)
}

/**
 * The chunks of a raw `fig-kiwi` container, or null for other data or fewer than two chunks.
 * Fewer than four trailing bytes declare no chunk; a chunk longer than the bytes left throws.
 */
export function parseFigKiwiChunks(binary: Uint8Array): Uint8Array[] | null {
  if (!figFileKind(binary)) return null

  const view = new DataView(binary.buffer, binary.byteOffset, binary.byteLength)
  let offset = 12

  const chunks: Uint8Array[] = []
  while (offset + 4 <= binary.length) {
    const chunkLen = view.getUint32(offset, true)
    offset += 4
    if (chunkLen > binary.length - offset)
      throw new Error(
        `Corrupted .fig file: chunk at offset ${offset - 4} declares length ${chunkLen} but only ${binary.length - offset} bytes remain`
      )
    chunks.push(binary.slice(offset, offset + chunkLen))
    offset += chunkLen
  }
  return chunks.length >= 2 ? chunks : null
}

/** A data chunk decompressed at once; a zstd chunk needs `loadFigDataDecompressor` first. */
export function decompressFigKiwiData(compressed: Uint8Array): Uint8Array {
  return isZstdCompressed(compressed) ? decompressZstd(compressed) : inflateFigKiwiChunk(compressed)
}

export async function decompressFigKiwiDataAsync(compressed: Uint8Array): Promise<Uint8Array> {
  const decompress = await loadFigDataDecompressor()
  return decompress(compressed)
}

export function buildFigKiwi(
  schemaDeflated: Uint8Array,
  dataRaw: Uint8Array,
  version = FIG_KIWI_DEFAULT_VERSION,
  compress: FigDataCompressor = defaultFigDataCompressor,
  kind: FigFileKind = 'design'
): Uint8Array {
  const dataCompressed = compress(dataRaw)

  const total = 8 + 4 + 4 + schemaDeflated.length + 4 + dataCompressed.length
  const out = new Uint8Array(total)
  const view = new DataView(out.buffer)

  out.set(new TextEncoder().encode(FIG_FILE_HEADERS[kind]), 0)
  view.setUint32(8, version, true)

  let offset = 12
  view.setUint32(offset, schemaDeflated.length, true)
  offset += 4
  out.set(schemaDeflated, offset)
  offset += schemaDeflated.length

  view.setUint32(offset, dataCompressed.length, true)
  offset += 4
  out.set(dataCompressed, offset)

  return out
}
