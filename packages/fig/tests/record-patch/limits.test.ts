import { describe, expect, test } from 'bun:test'

import { figArchiveRecordPages } from '#fig/record-patch/record-pages'
import { deflateSync } from 'fflate'

import { getCompiledSchema, getSchemaBytes } from '@pairdraw/kiwi/fig/codec'
import { buildFigKiwi } from '@pairdraw/kiwi/fig/container'

describe('record lookups on an archive', () => {
  test('refuse a canvas whose schema chunk is a deflate bomb', () => {
    // A real schema followed by 80 MiB of zeros, deflated to about 80 KiB: a reader that unpacks
    // it all still finds a valid schema, since the schema decoder ignores what follows it.
    const schema = getSchemaBytes()
    const padded = new Uint8Array(schema.length + 80 * 1024 * 1024)
    padded.set(schema)
    const message = getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', nodeChanges: [] })
    const canvas = buildFigKiwi(deflateSync(padded), message)
    const bytes = new ArrayBuffer(canvas.byteLength)
    new Uint8Array(bytes).set(canvas)
    expect(() => figArchiveRecordPages(bytes, [])).toThrow(/expands \d+ times/)
  })
})
