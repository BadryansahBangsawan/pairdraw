import { describe, expect, test } from 'bun:test'

import { deflateSync } from 'fflate'

import { getCompiledSchema, getSchemaBytes } from '@pairdraw/kiwi/fig/codec'
import {
  buildFigKiwi,
  decompressFigKiwiData,
  decompressFigKiwiDataAsync,
  loadWasmFigDataDecompressor
} from '@pairdraw/kiwi/fig/container'
import { decodeFigKiwiCanvas } from '@pairdraw/kiwi/fig/parse'

const BLOCK = 128 * 1024

/**
 * A valid zstd frame of `size` zero bytes made of RLE blocks: four bytes per 128 KiB, so a few
 * kilobytes of input make hundreds of megabytes of output. The frame header declares `declared`
 * bytes, `size` by default, or no size at all for null.
 */
function zstdZeroFrame(size: number, declared: number | null = size): Uint8Array {
  const blocks = Math.ceil(size / BLOCK)
  const header = declared === null ? 6 : 10
  const out = new Uint8Array(header + blocks * 4)
  const view = new DataView(out.buffer)
  view.setUint32(0, 0xfd2fb528, true)
  out[4] = declared === null ? 0x00 : 0x80 // no content size or a 4-byte one, window descriptor present
  out[5] = 0x38 // 128 KiB window
  if (declared !== null) view.setUint32(6, declared, true)
  for (let index = 0, at = header; index < blocks; index++, at += 4) {
    const length = Math.min(BLOCK, size - index * BLOCK)
    const header = (index === blocks - 1 ? 1 : 0) | (1 << 1) | (length << 3)
    out[at] = header & 0xff
    out[at + 1] = (header >> 8) & 0xff
    out[at + 2] = (header >> 16) & 0xff
  }
  return out
}

/**
 * `size` bytes of a repeating pattern zstd-compressed into compressed blocks: unlike RLE blocks,
 * whose output the headers state, nothing before decoding says what these unpack to beyond the
 * frame's declared size, here replaced by `declared`, or removed for null.
 */
function zstdCompressedPattern(size: number, declared: number | null): Uint8Array {
  const data = new Uint8Array(size)
  for (let index = 0; index < size; index++) data[index] = index % 251
  const frame = Bun.zstdCompressSync(data, { level: 3 })
  expect(frame[4]).toBe(0x80) // a 4-byte content size after the window descriptor
  if (declared !== null) {
    new DataView(frame.buffer, frame.byteOffset).setUint32(6, declared, true)
    return frame
  }
  const out = new Uint8Array(frame.length - 4)
  out.set(frame.subarray(0, 6))
  out[4] = 0x00
  out.set(frame.subarray(10), 6)
  return out
}

describe('fig-kiwi data chunk limits', () => {
  test('refuses an 8 KiB data chunk that unpacks to 256 MiB, as the ZIP reader refuses bombs', () => {
    const bomb = zstdZeroFrame(256 * 1024 * 1024)
    expect(bomb.length).toBeLessThan(10 * 1024)
    let unpacked: number
    try {
      unpacked = decompressFigKiwiData(bomb).length
    } catch {
      unpacked = 0
    }
    // The ZIP layer refuses entries over 64 MiB that expand more than 200:1 (DEFAULT_ARCHIVE_LIMITS);
    // the canvas data inside the archive or a Figma clipboard paste has no limit at all.
    expect(unpacked).toBe(0)
  })

  test('refuses a zstd chunk that declares no size but whose blocks unpack to 256 MiB', async () => {
    const bomb = zstdZeroFrame(256 * 1024 * 1024, null)
    expect(() => decompressFigKiwiData(bomb)).toThrow(/expands \d+ times/)
    await expect(decompressFigKiwiDataAsync(bomb)).rejects.toThrow(/expands \d+ times/)
  })

  // Headers can lie, so the decoder itself stops: Bun and Node through `node:zlib`, browsers
  // through the WebAssembly build.
  for (const [decoder, load] of [
    ['native', async () => decompressFigKiwiData],
    ['WebAssembly', loadWasmFigDataDecompressor]
  ] as const) {
    test(`${decoder} zstd stops compressed blocks without a declared size at the limit`, async () => {
      const decompress = await load()
      const bomb = zstdCompressedPattern(256 * 1024 * 1024, null)
      expect(bomb.length).toBeLessThan(32 * 1024)
      expect(() => decompress(bomb)).toThrow(/expands \d+ times or more, past 64.0 MiB/)
    })

    test(`${decoder} zstd refuses a frame that declares far less than its blocks unpack to`, async () => {
      // Declares 1 KiB; its blocks make 80 MiB. The decoder stops at the first block past 1 KiB.
      const decompress = await load()
      expect(() => decompress(zstdZeroFrame(80 * 1024 * 1024, 1024))).toThrow(
        /Failed to decompress fig-kiwi data/
      )
      expect(() => decompress(zstdCompressedPattern(80 * 1024 * 1024, 1024))).toThrow(
        /Failed to decompress fig-kiwi data/
      )
    })

    test(`${decoder} zstd refuses a lying frame after an honest one`, async () => {
      const decompress = await load()
      const honest = zstdZeroFrame(1024)
      const lying = zstdCompressedPattern(80 * 1024 * 1024, 1024)
      const chunk = new Uint8Array(honest.length + lying.length)
      chunk.set(honest)
      chunk.set(lying, honest.length)
      expect(() => decompress(chunk)).toThrow(/Failed to decompress fig-kiwi data/)
    })

    test(`${decoder} zstd stops frames that each stay under the limit but not together`, async () => {
      const decompress = await load()
      const frame = zstdCompressedPattern(48 * 1024 * 1024, null)
      const chunk = new Uint8Array(frame.length * 2)
      chunk.set(frame)
      chunk.set(frame, frame.length)
      expect(() => decompress(chunk)).toThrow(/expands \d+ times or more, past 64.0 MiB/)
    })

    test(`${decoder} zstd refuses RLE blocks past the limit from their headers`, async () => {
      const decompress = await load()
      expect(() => decompress(zstdZeroFrame(80 * 1024 * 1024, null))).toThrow(
        /expands \d+ times to 80.0 MiB/
      )
    })
  }

  test('refuses a declared size past the limit from the headers alone', () => {
    expect(() => decompressFigKiwiData(zstdZeroFrame(1024, 80 * 1024 * 1024))).toThrow(
      /expands \d+ times to 80.0 MiB/
    )
  })

  test('refuses a deflate chunk that expands past the ratio, stopping as it unpacks', () => {
    const bomb = deflateSync(new Uint8Array(80 * 1024 * 1024))
    expect(() => decompressFigKiwiData(bomb)).toThrow(/expands \d+ times/)
  })

  test('still opens a chunk within the limits', () => {
    expect(decompressFigKiwiData(zstdZeroFrame(1024 * 1024)).length).toBe(1024 * 1024)
    expect(decompressFigKiwiData(deflateSync(new Uint8Array(1024))).length).toBe(1024)
  })
})

describe('fig-kiwi schema chunk limits', () => {
  /**
   * A real schema followed by 80 MiB of zeros, deflated to about 80 KiB: a reader that unpacks
   * it all still finds a valid schema, since the schema decoder ignores what follows it.
   */
  function bombSchema(): Uint8Array {
    const schema = getSchemaBytes()
    const padded = new Uint8Array(schema.length + 80 * 1024 * 1024)
    padded.set(schema)
    return deflateSync(padded)
  }

  test('refuses a .fig canvas whose schema chunk is a deflate bomb', () => {
    const message = getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', nodeChanges: [] })
    const canvas = buildFigKiwi(bombSchema(), message)
    expect(() => decodeFigKiwiCanvas(canvas)).toThrow(/expands \d+ times/)
  })
})
