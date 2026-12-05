import { describe, expect, test } from 'bun:test'

import { deflateSync } from 'fflate'
import { encode, fromUint8Array } from 'js-base64'

import { parseFigmaClipboard } from '@pairdraw/fig/clipboard'
import { getSchemaBytes } from '@pairdraw/kiwi/fig/codec'
import { buildFigKiwi, FIG_KIWI_DEFAULT_VERSION } from '@pairdraw/kiwi/fig/container'

/** Clipboard HTML in Figma's markers around a canvas of `schema` and `data` chunks, as stored. */
function clipboardHTML(data: Uint8Array, schema = deflateSync(getSchemaBytes())): string {
  const binary = buildFigKiwi(schema, new Uint8Array(0), FIG_KIWI_DEFAULT_VERSION, () => data)
  const meta = encode(JSON.stringify({ fileKey: 'page', pasteID: 1, dataType: 'scene' }))
  return `<span data-metadata="<!--(figmeta)${meta}(/figmeta)-->"></span><span data-buffer="<!--(figma)${fromUint8Array(binary)}(/figma)-->"></span>`
}

describe('Figma clipboard limits', () => {
  test('refuses a paste whose data chunk is a deflate bomb instead of unpacking it', async () => {
    // 80 MiB of zeros deflate to about 80 KiB, far past the 200:1 the `.fig` reader allows.
    const html = clipboardHTML(deflateSync(new Uint8Array(80 * 1024 * 1024)))
    expect(await parseFigmaClipboard(html)).toBeNull()
  })

  test('still reads a paste within the limits', async () => {
    const html = clipboardHTML(deflateSync(new Uint8Array(1)))
    expect(await parseFigmaClipboard(html)).not.toBeNull()
  })

  test('refuses a paste whose schema chunk is a deflate bomb instead of unpacking it', async () => {
    // A real schema followed by 80 MiB of zeros still decodes as that schema once unpacked.
    const schema = getSchemaBytes()
    const padded = new Uint8Array(schema.length + 80 * 1024 * 1024)
    padded.set(schema)
    const html = clipboardHTML(deflateSync(new Uint8Array(1)), deflateSync(padded))
    expect(await parseFigmaClipboard(html)).toBeNull()
  })
})
