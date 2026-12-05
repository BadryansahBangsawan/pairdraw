import { describe, expect, test } from 'bun:test'

import { decompressFigKiwiData } from '@pairdraw/kiwi/fig/container'

const BLOCK = 128 * 1024

/**
 * A valid zstd frame of `size` zero bytes made of RLE blocks: four bytes per 128 KiB, so a few
 * kilobytes of input declare hundreds of megabytes of output.
 */
function zstdZeroFrame(size: number): Uint8Array {
  const blocks = Math.ceil(size / BLOCK)
  const out = new Uint8Array(10 + blocks * 4)
  const view = new DataView(out.buffer)
  view.setUint32(0, 0xfd2fb528, true)
  out[4] = 0x80 // 4-byte content size, window descriptor present
  out[5] = 0x38 // 128 KiB window
  view.setUint32(6, size, true)
  for (let index = 0, at = 10; index < blocks; index++, at += 4) {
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
    let unpacked = -1
    try {
      unpacked = decompressFigKiwiData(bomb).length
    } catch {
      unpacked = 0
    }
    // The ZIP layer refuses entries over 64 MiB that expand more than 200:1 (DEFAULT_ARCHIVE_LIMITS);
    // the canvas data inside the archive or a Figma clipboard paste has no limit at all.
    expect(unpacked).toBe(0)
  })
})
