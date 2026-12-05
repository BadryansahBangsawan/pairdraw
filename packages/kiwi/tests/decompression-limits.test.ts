import { describe, expect, test } from 'bun:test'

import { deflateSync } from 'fflate'

import { getCompiledSchema, getSchemaBytes } from '@pairdraw/kiwi/fig/codec'
import {
  buildFigKiwi,
  decompressFigKiwiData,
  decompressFigKiwiDataAsync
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

  test('refuses a zstd frame that declares far less than its blocks unpack to', () => {
    // Declares 1 KiB; its blocks make 80 MiB. Refused from the headers, before any of it unpacks.
    const lying = zstdZeroFrame(80 * 1024 * 1024, 1024)
    expect(() => decompressFigKiwiData(lying)).toThrow(/expands \d+ times/)
  })

  test('counts every frame of a chunk, not only the first', () => {
    const honest = zstdZeroFrame(1024)
    const lying = zstdZeroFrame(80 * 1024 * 1024, 1024)
    const chunk = new Uint8Array(honest.length + lying.length)
    chunk.set(honest)
    chunk.set(lying, honest.length)
    expect(() => decompressFigKiwiData(chunk)).toThrow(/expands \d+ times/)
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
