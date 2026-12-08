import { describe, expect, test } from 'bun:test'

import { readFixtureArrayBuffer } from '#core-tests/helpers/fig/fixtures'

import { encodeFigFilePayload, FIG_FILE_PAYLOAD_VERSION } from '#core/io/formats/fig/export/payload'

const decoder = new TextDecoder()

function readFrame(bytes: Uint8Array) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  let offset = 0
  const u32 = () => {
    const value = view.getUint32(offset, true)
    offset += 4
    return value
  }
  const part = () => {
    const length = u32()
    const value = bytes.subarray(offset, offset + length)
    offset += length
    return value
  }
  return {
    u32,
    part,
    text: () => decoder.decode(part()),
    remaining: () => bytes.byteLength - offset
  }
}

const parts = {
  schemaDeflated: new Uint8Array([1, 2]),
  kiwiData: new Uint8Array([3, 4, 5]),
  thumbnailPNG: new Uint8Array([6, 7]),
  metaJSON: '{"fileName":"x.fig"}',
  fontsJSON: ''
}

describe('the archive payload the desktop shell receives', () => {
  test('frames every part once, in the order the shell reads it', () => {
    const image = new Uint8Array([9, 8, 7])
    const payload = encodeFigFilePayload({
      ...parts,
      images: [{ name: 'images/abc', data: image }],
      fonts: [{ name: 'fonts/0.ttf', data: new Uint8Array([11]) }]
    })
    const frame = readFrame(payload)

    expect(frame.u32()).toBe(FIG_FILE_PAYLOAD_VERSION)
    expect(frame.text()).toBe(parts.metaJSON)
    expect(frame.text()).toBe('')
    expect([...frame.part()]).toEqual([...parts.schemaDeflated])
    expect([...frame.part()]).toEqual([...parts.kiwiData])
    expect([...frame.part()]).toEqual([...parts.thumbnailPNG])
    expect(frame.u32()).toBe(1)
    expect(frame.text()).toBe('images/abc')
    expect([...frame.part()]).toEqual([...image])
    expect(frame.u32()).toBe(1)
    expect(frame.text()).toBe('fonts/0.ttf')
    expect([...frame.part()]).toEqual([11])
    expect(frame.remaining()).toBe(0)
  })

  test('keeps one copy of the image bytes, not a number per byte', () => {
    const image = new Uint8Array(8 * 1024 * 1024).fill(7)
    const payload = encodeFigFilePayload({
      ...parts,
      images: [{ name: 'images/large', data: image }],
      fonts: []
    })

    expect(payload.byteLength).toBeGreaterThan(image.byteLength)
    expect(payload.byteLength).toBeLessThan(image.byteLength + 4096)
    const frame = readFrame(payload)
    frame.u32()
    frame.text()
    frame.text()
    frame.part()
    frame.part()
    frame.part()
    expect(frame.u32()).toBe(1)
    frame.text()
    expect(frame.part()).toEqual(image)
  })

  test('matches the checked-in golden payload byte for byte', () => {
    const payload = encodeFigFilePayload({
      ...parts,
      images: [{ name: 'images/abc', data: new Uint8Array([9, 8, 7]) }],
      fonts: [{ name: 'fonts/0.ttf', data: new Uint8Array([11]) }]
    })

    expect(payload).toEqual(new Uint8Array(readFixtureArrayBuffer('fig-export-payload.bin')))
  })

  test('keeps a fonts manifest when the document has fonts', () => {
    const payload = encodeFigFilePayload({
      ...parts,
      fontsJSON: '{"families":[]}',
      images: [],
      fonts: []
    })
    const frame = readFrame(payload)
    frame.u32()
    frame.text()
    expect(frame.text()).toBe('{"families":[]}')
  })
})
