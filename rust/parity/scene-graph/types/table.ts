/**
 * The field table `gen/table.ts` writes from `packages/scene-graph/src/types.ts`: every type
 * `SceneNode` reaches, by name. `check.ts` and `gen/rust.ts` read it, so the TS checker, the
 * canonical encoder and the Rust `SceneNode` types share one description of the node.
 *
 * A type reference (`TypeRef`) is a base kind plus `null`/`undefined` flags when the TS type
 * admits those values. Named types are interfaces (`object`), string-literal unions (`enum`),
 * object unions told apart by a string tag (`union`), unions of distinct JS kinds (`oneOf`, such
 * as `number | boolean | string | number[]`) and records over a fixed key set (`keyed`, such as
 * `Partial<Record<'a' | 'b', string>>`).
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import * as v from 'valibot'

export type BaseRef =
  | { k: 'number' | 'string' | 'boolean' | 'bytes' | 'unknown' }
  | { k: 'ref'; name: string }
  | { k: 'array'; of: TypeRef }
  | { k: 'tuple'; items: TypeRef[] }
  | { k: 'record'; of: TypeRef }
  | { k: 'map'; key: TypeRef; value: TypeRef }

export type TypeRef = BaseRef & { null?: true; undefined?: true }

export interface Member {
  name: string
  optional: boolean
  type: TypeRef
}

export type NamedType =
  | { name: string; kind: 'object'; fields: Member[] }
  | { name: string; kind: 'keyed'; fields: Member[] }
  | { name: string; kind: 'enum'; values: string[] }
  | { name: string; kind: 'union'; tag: string; variants: { tags: string[]; type: string }[] }
  | { name: string; kind: 'oneOf'; members: TypeRef[] }

export interface Table {
  source: string
  root: string
  types: NamedType[]
}

const flags = { null: v.optional(v.literal(true)), undefined: v.optional(v.literal(true)) }

const typeRefSchema: v.GenericSchema<TypeRef> = v.lazy(() =>
  v.union([
    v.object({ k: v.picklist(['number', 'string', 'boolean', 'bytes', 'unknown']), ...flags }),
    v.object({ k: v.literal('ref'), name: v.string(), ...flags }),
    v.object({ k: v.literal('array'), of: typeRefSchema, ...flags }),
    v.object({ k: v.literal('tuple'), items: v.array(typeRefSchema), ...flags }),
    v.object({ k: v.literal('record'), of: typeRefSchema, ...flags }),
    v.object({ k: v.literal('map'), key: typeRefSchema, value: typeRefSchema, ...flags })
  ])
)

const memberSchema = v.object({ name: v.string(), optional: v.boolean(), type: typeRefSchema })

const tableSchema = v.object({
  source: v.string(),
  root: v.string(),
  types: v.array(
    v.variant('kind', [
      v.object({ name: v.string(), kind: v.literal('object'), fields: v.array(memberSchema) }),
      v.object({ name: v.string(), kind: v.literal('keyed'), fields: v.array(memberSchema) }),
      v.object({ name: v.string(), kind: v.literal('enum'), values: v.array(v.string()) }),
      v.object({
        name: v.string(),
        kind: v.literal('union'),
        tag: v.string(),
        variants: v.array(v.object({ tags: v.array(v.string()), type: v.string() }))
      }),
      v.object({ name: v.string(), kind: v.literal('oneOf'), members: v.array(typeRefSchema) })
    ])
  )
})

export const TYPES_DIR = import.meta.dirname

export function loadTable(): Table {
  const text = readFileSync(join(TYPES_DIR, 'table.json'), 'utf8')
  const parsed = v.safeParse(v.pipe(v.string(), v.parseJson(), tableSchema), text)
  if (!parsed.success) throw new Error(`table.json: ${v.summarize(parsed.issues)}`)
  return parsed.output
}

/** UTF-16 code unit order, which `Array.prototype.sort` uses without a comparator. */
export function byUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

function describeBase(ref: BaseRef): string {
  switch (ref.k) {
    case 'number':
    case 'string':
    case 'boolean':
    case 'unknown':
      return ref.k
    case 'bytes':
      return 'Uint8Array'
    case 'ref':
      return ref.name
    case 'array': {
      const inner = describe(ref.of)
      return inner.includes(' ') ? `(${inner})[]` : `${inner}[]`
    }
    case 'tuple':
      return `[${ref.items.map(describe).join(', ')}]`
    case 'record':
      return `Record<string, ${describe(ref.of)}>`
    case 'map':
      return `Map<${describe(ref.key)}, ${describe(ref.value)}>`
  }
}

/** The type as error messages name it: `string | null`, `Fill[]`, `Record<string, number>`. */
export function describe(ref: TypeRef): string {
  let text = describeBase(ref)
  if (ref.null) text += ' | null'
  if (ref.undefined) text += ' | undefined'
  return text
}

const IDENTIFIER = /^[A-Za-z_$][A-Za-z0-9_$]*$/

/** `path.key` for identifier keys, `path["key"]` (JSON quoted) for any other key. */
export function memberPath(path: string, key: string): string {
  if (!IDENTIFIER.test(key)) return `${path}[${JSON.stringify(key)}]`
  return path === '' ? key : `${path}.${key}`
}

/** `path["key"]`, as record entries are always written. */
export function entryPath(path: string, key: string): string {
  return `${path}[${JSON.stringify(key)}]`
}

export const ROOT_PATH = '(node)'
