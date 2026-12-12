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
import { extractFigPageManifest } from '../../../packages/kiwi/src/fig/page-manifest.ts'

/**
 * `compileSchemaTables` as data: every definition with its kind, fields (id, array/deprecated
 * flags, type code, referenced definition name, kept flag), `byId` names, enum names and values.
 * The tables carry functions, so a case compares their data without crossing the closures; this
 * is the "same instruction table" proof for `compileSchemaRuntime`.
 */
export function schemaTables(schemaBytes: Uint8Array, headers?: Record<string, string[]>): unknown {
  const tables = compileSchema(decodeBinarySchema(schemaBytes), headers).schema
  return tables.definitions.map((definition) => ({
    name: definition.name,
    kind: definition.kind,
    header: definition.header,
    fields: definition.fields.map((field) => ({
      name: field.name,
      id: field.id,
      isArray: field.isArray,
      isDeprecated: field.isDeprecated,
      type: field.type,
      definition: field.definition ? field.definition.name : null,
      kept: field.kept
    })),
    byId: Array.from(definition.byId, (field) => (field ? field.name : null)),
    names: Array.from(definition.names, (name) => (name === undefined ? null : name)),
    values: [...definition.values]
  }))
}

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

/**
 * `extractFigPageManifest` over a schema's bytes: compiles the tables the way the package's
 * codec does, then scans a `Message` of `nodeChanges` for its document and pages.
 */
export function pageManifest(schemaBytes: Uint8Array, data: Uint8Array): unknown {
  const schema = compileSchema(decodeBinarySchema(schemaBytes)).schema
  return extractFigPageManifest(schema, data)
}
