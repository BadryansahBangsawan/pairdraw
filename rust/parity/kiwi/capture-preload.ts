/**
 * Bun preload that turns the Kiwi decoder calls the kiwi package tests make into inputs of the
 * `decode.ts` driver: every `decodeBinarySchema` of bytes becomes a `decodeSchema` row, and every
 * struct or message a compiled schema reads (`decodeX` of `compileSchema`, or `decode` of
 * `compileSchemaTables`) becomes a `decodeMessage` row with the schema's bytes, the bytes left
 * from the buffer's offset, the type and the header fields. A schema parsed from text is carried
 * as `encodeBinarySchema` of it, and skipped when it marks a field deprecated (bytes cannot).
 *
 * `record --from-tests` captures only calls to the driver's own exports, which the package
 * tests never make, so these rows reach `inputs.jsonl` through this preload instead:
 *
 *     KIWI_CAPTURE=<file> bun test --preload ./rust/parity/kiwi/capture-preload.ts packages/kiwi/tests
 *
 * Wrapping happens with `mock.module`, which re-exports the original functions; the tests run
 * the TS decoder unchanged.
 */
import { appendFileSync } from 'node:fs'
import { join } from 'node:path'

import { mock } from 'bun:test'

const root = join(import.meta.dir, '..', '..', '..')
const runtime = join(root, 'packages/kiwi/src/schema-runtime')
const out = process.env.KIWI_CAPTURE ?? '/dev/null'

const bb = await import(join(runtime, 'bb.ts'))
const binary = await import(join(runtime, 'binary.ts'))
const interpreter = await import(join(runtime, 'interpreter.ts'))
const { ByteBuffer } = bb
const { decodeBinarySchema, encodeBinarySchema } = binary
const { compileSchemaRuntime, compileSchemaTables } = interpreter

type Schema = { definitions: { name: string; fields: { isDeprecated: boolean }[] }[] }
type Buffer = { bytes: Uint8Array; offset: number; length: number }
const schemaBytes = new WeakMap<object, Uint8Array>()
const bytes = (data: Uint8Array) => ({ $bytes: Array.from(data) })
const emit = (fn: string, args: unknown[]) => appendFileSync(out, JSON.stringify({ fn, args }) + '\n')

const left = (input: unknown): Uint8Array | null => {
  if (input instanceof ByteBuffer) {
    const buffer = input as Buffer
    return buffer.bytes.slice(buffer.offset, buffer.length)
  }
  return input instanceof Uint8Array ? input.slice() : null
}

const bytesOf = (schema: Schema): Uint8Array | null => {
  const known = schemaBytes.get(schema)
  if (known) return known
  if (schema.definitions.some((d) => d.fields.some((f) => f.isDeprecated))) return null
  try {
    return encodeBinarySchema(schema)
  } catch {
    return null
  }
}

const capture = (schema: Schema, input: unknown, type: string, headers: unknown) => {
  const encoded = bytesOf(schema)
  const message = left(input)
  if (!encoded || !message) return
  emit('decodeMessage', [bytes(encoded), bytes(message), type, ...(headers === undefined ? [] : [headers])])
}

mock.module(join(runtime, 'binary.ts'), () => ({
  ...binary,
  decodeBinarySchema(input: unknown) {
    const data = left(input)
    if (data) emit('decodeSchema', [bytes(data)])
    const schema = decodeBinarySchema(input)
    if (data) schemaBytes.set(schema, data)
    return schema
  }
}))

mock.module(join(runtime, 'interpreter.ts'), () => ({
  ...interpreter,
  compileSchemaTables(schema: Schema, headers?: unknown) {
    const tables = compileSchemaTables(schema, headers)
    return {
      ...tables,
      decode(definition: { name: string }, buffer: unknown) {
        capture(schema, buffer, definition.name, headers)
        return tables.decode(definition, buffer)
      }
    }
  },
  compileSchemaRuntime(schema: Schema, headers?: unknown) {
    const codec = compileSchemaRuntime(schema, headers)
    for (const key of Object.keys(codec)) {
      const decode = codec[key]
      if (!key.startsWith('decode') || typeof decode !== 'function') continue
      codec[key] = (input: unknown) => {
        capture(schema, input, key.slice('decode'.length), headers)
        return decode(input)
      }
    }
    return codec
  }
}))
