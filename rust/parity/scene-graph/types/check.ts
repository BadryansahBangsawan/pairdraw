/**
 * The TS side of ADR-029: checks node values against `table.json` and writes nodes as canonical
 * marker JSON. The Rust types `gen/rust.ts` writes from the same table give the same error
 * strings and the same text.
 *
 * `undefined` follows the TS types as the repo compiles them (no `exactOptionalPropertyTypes`): a
 * top-level node key admits it, in partials (`Partial<SceneNode>`, which `createNode` keeps as a
 * present `undefined`) and in whole nodes (the graph produces such nodes); an optional nested
 * member admits it; a required nested member admits it only when its type does.
 *
 * Errors are one string: `InvalidField: <path>: expected <type>`, `InvalidField: <path>: unknown
 * field` or `InvalidField: <path>: missing`, for the first problem in JS key order (an object's
 * own keys first, then its missing required members in table order). Paths read
 * `fills[0].color.r`; record keys are always quoted (`boundVariables["fills"]`), member names
 * only when they are not identifiers; a map entry's key and value are `[i][0]` and `[i][1]`;
 * the node itself is `(node)`.
 *
 * Canonical text: node keys and typed object keys sorted by UTF-16 code units, an absent key
 * omitted and a present `undefined` written `{"$undefined":true}`; records and `unknown` payloads
 * keep JavaScript's key order; NaN, ±Infinity and -0 as `{"$num":...}`, bytes as `{"$bytes":[...]}`,
 * maps as `{"$map":[[k,v],...]}`, sets as `{"$set":[...]}`, strings with lone surrogates as
 * `{"$utf16":[units]}`, and a plain object whose only key is a marker name under `{"$object":...}`.
 */
import {
  byUnits,
  describe,
  entryPath,
  loadTable,
  type Member,
  memberPath,
  type NamedType,
  ROOT_PATH,
  type TypeRef
} from './table.ts'

const table = loadTable()
const types = new Map<string, NamedType>(table.types.map((t) => [t.name, t]))

function named(name: string): NamedType {
  const type = types.get(name)
  if (!type) throw new Error(`table.json has no type ${name}`)
  return type
}

function membersOf(name: string): Member[] {
  const type = named(name)
  if (type.kind !== 'object' && type.kind !== 'keyed') throw new Error(`${name} has no members`)
  return type.fields
}

const nodeMembers = new Map(membersOf(table.root).map((m) => [m.name, m]))

const MARKERS = ['$undefined', '$utf16', '$num', '$bigint', '$date', '$bytes', '$buffer', '$map', '$set', '$object']

function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null) return false
  const proto: unknown = Object.getPrototypeOf(value)
  return proto === Object.prototype || proto === null
}

function own(value: Record<string, unknown>, key: string): unknown {
  return Object.hasOwn(value, key) ? value[key] : undefined
}

// --- Checking ---------------------------------------------------------------------------------

function expected(path: string, ref: TypeRef): string {
  return `InvalidField: ${path}: expected ${describe(ref)}`
}

/** The JS kind of a value, as `oneOf` members are told apart. */
function kindOfValue(value: unknown): string {
  if (typeof value === 'number' || typeof value === 'string' || typeof value === 'boolean') return typeof value
  if (Array.isArray(value)) return 'array'
  if (value instanceof Uint8Array) return 'bytes'
  if (value instanceof Map) return 'map'
  if (isPlainObject(value)) return 'object'
  return 'other'
}

function kindOfRef(ref: TypeRef): string {
  switch (ref.k) {
    case 'array':
    case 'tuple':
      return 'array'
    case 'record':
      return 'object'
    case 'ref':
      return named(ref.name).kind === 'enum' ? 'string' : 'object'
    default:
      return ref.k
  }
}

/** `top`: the node's own keys, each of which admits `undefined`. */
function checkMembers(fields: Member[], value: Record<string, unknown>, path: string, top = false): string | null {
  const byName = new Map(fields.map((m) => [m.name, m]))
  for (const key of Object.keys(value)) {
    const member = byName.get(key)
    const at = memberPath(path, key)
    if (!member) return `InvalidField: ${at}: unknown field`
    if (top && value[key] === undefined) continue
    const error = checkMember(member, value[key], at)
    if (error) return error
  }
  for (const member of fields) {
    if (!member.optional && !Object.hasOwn(value, member.name)) return `InvalidField: ${memberPath(path, member.name)}: missing`
  }
  return null
}

function checkMember(member: Member, value: unknown, path: string): string | null {
  if (value === undefined && member.optional) return null
  return checkRef(member.type, value, path)
}

function checkNamed(ref: TypeRef & { k: 'ref' }, value: unknown, path: string): string | null {
  const type = named(ref.name)
  switch (type.kind) {
    case 'enum':
      return typeof value === 'string' && type.values.includes(value) ? null : expected(path, ref)
    case 'object':
    case 'keyed':
      return isPlainObject(value) ? checkMembers(type.fields, value, path) : expected(path, ref)
    case 'union': {
      if (!isPlainObject(value)) return expected(path, ref)
      const tag = own(value, type.tag)
      const variant = type.variants.find((v) => typeof tag === 'string' && v.tags.includes(tag))
      if (!variant) return `InvalidField: ${memberPath(path, type.tag)}: expected ${type.name}["${type.tag}"]`
      return checkRef({ k: 'ref', name: variant.type }, value, path)
    }
    case 'oneOf': {
      const kind = kindOfValue(value)
      const member = type.members.find((m) => kindOfRef(m) === kind)
      return member ? checkRef(member, value, path) : expected(path, ref)
    }
  }
}

function checkRef(ref: TypeRef, value: unknown, path: string): string | null {
  if (ref.k === 'unknown') return null
  if (value === undefined) return ref.undefined ? null : expected(path, ref)
  if (value === null) return ref.null ? null : expected(path, ref)
  switch (ref.k) {
    case 'number':
    case 'string':
    case 'boolean':
      return typeof value === ref.k ? null : expected(path, ref)
    case 'bytes':
      return value instanceof Uint8Array ? null : expected(path, ref)
    case 'ref':
      return checkNamed(ref, value, path)
    case 'array': {
      if (!Array.isArray(value)) return expected(path, ref)
      for (let i = 0; i < value.length; i++) {
        const error = checkRef(ref.of, value[i], `${path}[${i}]`)
        if (error) return error
      }
      return null
    }
    case 'tuple': {
      if (!Array.isArray(value) || value.length !== ref.items.length) return expected(path, ref)
      for (let i = 0; i < ref.items.length; i++) {
        const error = checkRef(ref.items[i], value[i], `${path}[${i}]`)
        if (error) return error
      }
      return null
    }
    case 'record': {
      if (!isPlainObject(value)) return expected(path, ref)
      for (const key of Object.keys(value)) {
        const error = checkRef(ref.of, value[key], entryPath(path, key))
        if (error) return error
      }
      return null
    }
    case 'map': {
      if (!(value instanceof Map)) return expected(path, ref)
      let i = 0
      for (const [key, item] of value) {
        const error = checkRef(ref.key, key, `${path}[${i}][0]`) ?? checkRef(ref.value, item, `${path}[${i}][1]`)
        if (error) return error
        i++
      }
      return null
    }
  }
}

/** The first problem of a partial node a script passes to `createNode` or `updateNode`, or null. */
export function checkNodeFields(fields: Record<string, unknown>): string | null {
  if (!isPlainObject(fields)) return `InvalidField: ${ROOT_PATH}: expected Partial<${table.root}>`
  for (const key of Object.keys(fields)) {
    const member = nodeMembers.get(key)
    const at = memberPath('', key)
    if (!member) return `InvalidField: ${at}: unknown field`
    if (fields[key] === undefined) continue
    const error = checkMember(member, fields[key], at)
    if (error) return error
  }
  return null
}

/** The first problem of a whole node (`loadSnapshot`), or null. */
export function checkNode(node: unknown): string | null {
  if (!isPlainObject(node)) return `InvalidField: ${ROOT_PATH}: expected ${table.root}`
  return checkMembers(membersOf(table.root), node, '', true)
}

// --- Canonical text ---------------------------------------------------------------------------

function isWellFormed(text: string): boolean {
  for (let i = 0; i < text.length; i++) {
    const unit = text.charCodeAt(i)
    if (unit >= 0xd800 && unit <= 0xdbff) {
      const next = text.charCodeAt(i + 1)
      if (next >= 0xdc00 && next <= 0xdfff) i++
      else return false
    } else if (unit >= 0xdc00 && unit <= 0xdfff) return false
  }
  return true
}

function encodeNumber(value: number): string {
  if (Number.isNaN(value)) return '{"$num":"NaN"}'
  if (value === Infinity) return '{"$num":"Infinity"}'
  if (value === -Infinity) return '{"$num":"-Infinity"}'
  if (Object.is(value, -0)) return '{"$num":"-0"}'
  return String(value)
}

function encodeString(value: string): string {
  if (isWellFormed(value)) return JSON.stringify(value)
  const units = Array.from({ length: value.length }, (_, i) => value.charCodeAt(i))
  return `{"$utf16":[${units.join(',')}]}`
}

function encodeBytes(value: Uint8Array): string {
  return `{"$bytes":[${Array.from(value).join(',')}]}`
}

/** A plain object's entries in JS key order, escaped under `$object` when it looks like a marker. */
function encodeEntries(keys: string[], write: (key: string) => string): string {
  const body = `{${keys.map((key) => `${JSON.stringify(key)}:${write(key)}`).join(",")}}`
  return keys.length === 1 && MARKERS.includes(keys[0]) ? `{"$object":${body}}` : body
}

/** Any value, with markers, keeping JavaScript's key order: `unknown` payloads. */
export function encodeValue(value: unknown): string {
  if (value === undefined) return '{"$undefined":true}'
  if (value === null) return 'null'
  if (typeof value === 'boolean') return value ? 'true' : 'false'
  if (typeof value === 'number') return encodeNumber(value)
  if (typeof value === 'string') return encodeString(value)
  if (typeof value === 'bigint') return `{"$bigint":"${String(value)}"}`
  if (Array.isArray(value)) return `[${value.map(encodeValue).join(',')}]`
  if (value instanceof Uint8Array) return encodeBytes(value)
  if (value instanceof Map) return `{"$map":[${[...value].map(([k, x]) => `[${encodeValue(k)},${encodeValue(x)}]`).join(',')}]}`
  if (value instanceof Set) return `{"$set":[${[...value].map(encodeValue).join(',')}]}`
  if (typeof value === 'object') {
    const object = value
    return encodeEntries(Object.keys(object), (key) => encodeValue(Reflect.get(object, key)))
  }
  throw new Error(`canonical: cannot encode a ${typeof value}`)
}

function encodeMembers(fields: Member[], value: Record<string, unknown>): string {
  const parts: string[] = []
  for (const member of [...fields].sort((a, b) => byUnits(a.name, b.name))) {
    if (!Object.hasOwn(value, member.name)) continue
    parts.push(`${encodeString(member.name)}:${encodeRef(member.type, value[member.name])}`)
  }
  if (Object.keys(value).some((key) => !fields.some((m) => m.name === key))) throw new Error('canonical: unknown key')
  return `{${parts.join(',')}}`
}

function encodeRef(ref: TypeRef, value: unknown): string {
  if (ref.k === 'unknown') return encodeValue(value)
  if (value === undefined) return '{"$undefined":true}'
  if (value === null) return 'null'
  switch (ref.k) {
    case 'number':
    case 'string':
    case 'boolean':
    case 'bytes':
      return encodeValue(value)
    case 'array':
    case 'tuple': {
      if (!Array.isArray(value)) throw new Error('canonical: expected an array')
      const items: unknown[] = value
      return `[${items.map((item, i) => encodeRef(ref.k === 'array' ? ref.of : (ref.items[i] ?? ref.items[0]), item)).join(',')}]`
    }
    case 'record': {
      if (!isPlainObject(value)) throw new Error('canonical: expected a record')
      return encodeEntries(Object.keys(value), (key) => encodeRef(ref.of, value[key]))
    }
    case 'map': {
      if (!(value instanceof Map)) throw new Error('canonical: expected a map')
      return `{"$map":[${[...value].map(([k, x]) => `[${encodeRef(ref.key, k)},${encodeRef(ref.value, x)}]`).join(',')}]}`
    }
    case 'ref': {
      const type = named(ref.name)
      switch (type.kind) {
        case 'enum':
          return encodeValue(value)
        case 'object':
          if (!isPlainObject(value)) throw new Error('canonical: expected an object')
          return encodeMembers(type.fields, value)
        case 'keyed': {
          if (!isPlainObject(value)) throw new Error('canonical: expected an object')
          const byName = new Map(type.fields.map((m) => [m.name, m]))
          return encodeEntries(Object.keys(value), (key) => {
            const member = byName.get(key)
            if (!member) throw new Error('canonical: unknown key')
            return encodeRef(member.type, value[key])
          })
        }
        case 'union': {
          if (!isPlainObject(value)) throw new Error('canonical: expected an object')
          const tag = own(value, type.tag)
          const variant = type.variants.find((v) => typeof tag === 'string' && v.tags.includes(tag))
          if (!variant) throw new Error('canonical: unknown tag')
          return encodeRef({ k: 'ref', name: variant.type }, value)
        }
        case 'oneOf': {
          const kind = kindOfValue(value)
          const member = type.members.find((m) => kindOfRef(m) === kind)
          if (!member) throw new Error('canonical: no member')
          return encodeRef(member, value)
        }
      }
    }
  }
}

/** The node as canonical marker JSON, the text snapshots compare. */
export function canonicalNode(node: object): string {
  if (!isPlainObject(node)) throw new Error('canonical: a node is a plain object')
  return encodeMembers(membersOf(table.root), node)
}

/** A partial node as marker JSON: its keys in their own order, each value canonical. */
export function canonicalNodeFields(fields: Record<string, unknown>): string {
  const parts = Object.keys(fields).map((key) => {
    const member = nodeMembers.get(key)
    if (!member) throw new Error(`canonical: unknown field ${key}`)
    return `${encodeString(key)}:${encodeRef(member.type, fields[key])}`
  })
  return `{${parts.join(',')}}`
}
