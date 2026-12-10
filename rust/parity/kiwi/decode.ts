/**
 * Parity driver for the Kiwi decoder (`packages/kiwi/src/schema-runtime/`): bytes in, plain
 * values out, so the decoder's classes, `instanceof` checks and returned functions stay inside.
 * It calls the TS decoder unchanged and lets every error it throws escape as it is.
 *
 * - `decodeSchema(schemaBytes)`: `decodeBinarySchema`'s schema object.
 * - `decodeMessage(schemaBytes, messageBytes, rootType, headers?)`: the schema compiled with
 *   `compileSchema(schema, headers)`, then `rootType` read from `messageBytes` through the
 *   compiled tables, as `{ message, wholes }`. `wholes` holds `decodeWhole` of every message the
 *   result holds that was decoded as a header, in a depth-first walk over `Object.keys` order.
 *
 * Values cross as the bindings' markers: `Uint8Array` as `$bytes`, int64 and uint64 as
 * `$bigint`, an enum value the schema lacks as `$undefined`, NaN and -0 as `$num`.
 */
import {
  ByteBuffer,
  compileSchema,
  decodeBinarySchema,
  decodeWhole
} from '../../../packages/kiwi/src/schema-runtime/index.ts'

export function decodeSchema(schemaBytes: Uint8Array): unknown {
  return decodeBinarySchema(schemaBytes)
}

export function decodeMessage(
  schemaBytes: Uint8Array,
  messageBytes: Uint8Array,
  rootType: string,
  headers?: Record<string, string[]>
): unknown {
  const tables = compileSchema(decodeBinarySchema(schemaBytes), headers).schema
  const message = tables.decode(tables.definition(rootType), new ByteBuffer(messageBytes))
  const wholes: unknown[] = []
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) {
      for (const item of value) visit(item)
      return
    }
    if (value === null || typeof value !== 'object' || ArrayBuffer.isView(value)) return
    const whole = decodeWhole(value)
    if (whole) wholes.push(whole)
    for (const key of Object.keys(value)) visit(Reflect.get(value, key))
  }
  visit(message)
  return { message, wholes }
}
