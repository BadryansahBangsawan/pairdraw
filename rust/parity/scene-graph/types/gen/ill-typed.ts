/**
 * Writes `ill-typed.json`: generated partial nodes (`mode: "fields"`, what `createNode` and
 * `updateNode` take) and whole nodes (`mode: "node"`), valid and ill-typed, each with the TS
 * checker's verdict. An entry holds `input` (marker JSON in the value's own key order), `error`
 * (the checker's string, or null) and, for a valid entry, `canonical` (`canonicalNodeFields` or
 * `canonicalNode`). The Rust tests decode every `input` and compare.
 *
 * Valid values come from the table with a fixed-seed generator; ill-typed ones mutate one place of
 * a valid value: a wrong primitive, a wrong literal, `null` or `undefined` where the type forbids
 * it (a node's own keys always admit `undefined`, see `check.ts`), a missing required member, an unknown key, a wrong array element, a wrong record or map
 * value, a wrong union tag.
 *
 * Usage, from the worktree root: bun rust/parity/scene-graph/types/gen/ill-typed.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { canonicalNode, canonicalNodeFields, checkNode, checkNodeFields, encodeValue } from '../check.ts'
import { loadTable, type Member, type NamedType, TYPES_DIR, type TypeRef } from '../table.ts'

const table = loadTable()
const types = new Map<string, NamedType>(table.types.map((t) => [t.name, t]))

function named(name: string): NamedType {
  const type = types.get(name)
  if (!type) throw new Error(`no type ${name}`)
  return type
}

// mulberry32: a fixed-seed generator, so the file is the same on every run.
let seed = 0x5eed2029
function random(): number {
  seed = (seed + 0x6d2b79f5) | 0
  let t = seed
  t = Math.imul(t ^ (t >>> 15), t | 1)
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
function pick<T>(items: readonly T[]): T {
  const item = items[Math.floor(random() * items.length)]
  if (item === undefined) throw new Error('pick from an empty list')
  return item
}
function chance(p: number): boolean {
  return random() < p
}
function shuffled<T>(items: readonly T[]): T[] {
  const out = [...items]
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1))
    const held = out[i]
    out[i] = out[j]
    out[j] = held
  }
  return out
}
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

const NUMBERS = [0, 1.5, -2, 1e21, 5e-324, 0.1, NaN, Infinity, -Infinity, -0]
const STRINGS = ['', 'a', 'é', '\ud800', 'x\udc00y', '😀', '"q\\', 'two words', '2', '$num']
const UNKNOWNS: (() => unknown)[] = [
  () => 1,
  () => 'x',
  () => null,
  () => ({ a: 1, 2: 'two', 1: [NaN] }),
  () => [1, 'b', { c: -0 }],
  () => ({ $num: 1 }),
  () => true,
  () => undefined,
  () => ({ raw: Uint8Array.from([0, 7, 255]), 1: undefined }),
  () => new Map<unknown, unknown>([['k', undefined], [2, new Set(['s', NaN])]]),
  () => [Uint8Array.from([]), 5n, '\ud800'],
  () => ({ $bytes: [1] })
]
const RECORD_KEYS = ['a', '2', '1', '$num', 'b c', 'é']

interface Shape {
  /** Arrays, records and maps get at least one item, and optional members are all present. */
  rich: boolean
}

function genValid(ref: TypeRef, depth: number, shape: Shape): unknown {
  if (ref.k === 'unknown') return pick(UNKNOWNS)()
  if (!shape.rich && ref.undefined && chance(0.15)) return undefined
  if (!shape.rich && ref.null && chance(0.25)) return null
  const count = (): number => (depth > 4 ? 0 : shape.rich ? 1 + Math.floor(random() * 2) : Math.floor(random() * 3))
  switch (ref.k) {
    case 'number':
      return pick(NUMBERS)
    case 'string':
      return pick(STRINGS)
    case 'boolean':
      return chance(0.5)
    case 'bytes':
      return Uint8Array.from({ length: Math.floor(random() * 4) }, (_, i) => (i * 97) % 256)
    case 'array':
      return Array.from({ length: count() }, () => genValid(ref.of, depth + 1, shape))
    case 'tuple':
      return ref.items.map((item) => genValid(item, depth + 1, shape))
    case 'record': {
      const record: Record<string, unknown> = {}
      for (let i = count(); i > 0; i--) record[pick(RECORD_KEYS)] = genValid(ref.of, depth + 1, shape)
      return record
    }
    case 'map': {
      const map = new Map<unknown, unknown>()
      for (let i = count(); i > 0; i--) map.set(genValid(ref.key, depth + 1, shape), genValid(ref.value, depth + 1, shape))
      return map
    }
    case 'ref':
      return genNamed(named(ref.name), depth, shape)
  }
}

function genMembers(fields: Member[], depth: number, shape: Shape, shuffle: boolean): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  const order = shuffle ? shuffled(fields) : fields
  for (const member of order) {
    if (member.optional && !shape.rich && chance(0.5)) continue
    out[member.name] = member.optional && !shape.rich && chance(0.1) ? undefined : genValid(member.type, depth + 1, shape)
  }
  return out
}

function genNamed(type: NamedType, depth: number, shape: Shape): unknown {
  switch (type.kind) {
    case 'enum':
      return pick(type.values)
    case 'object':
      return genMembers(type.fields, depth, shape, chance(0.3))
    case 'keyed':
      return genMembers(type.fields, depth, shape, true)
    case 'union': {
      const variant = pick(type.variants)
      const value = genNamed(named(variant.type), depth, shape)
      if (typeof value === 'object' && value !== null) Reflect.set(value, type.tag, pick(variant.tags))
      return value
    }
    case 'oneOf':
      return genValid(pick(type.members), depth, shape)
  }
}

// --- Mutation sites ---------------------------------------------------------------------------

type Step = { k: 'key'; key: string } | { k: 'index'; i: number } | { k: 'mapKey'; i: number } | { k: 'mapValue'; i: number }

interface Site {
  path: Step[]
  ref: TypeRef
  /** The member this value fills, when it fills one. */
  member?: Member
}

function walk(ref: TypeRef, value: unknown, path: Step[], sites: Site[], member?: Member): void {
  sites.push({ path, ref, member })
  if (value === undefined || value === null || ref.k === 'unknown') return
  switch (ref.k) {
    case 'array':
    case 'tuple':
      if (Array.isArray(value)) {
        value.forEach((item: unknown, i) => walk(ref.k === 'array' ? ref.of : (ref.items[i] ?? ref.items[0]), item, [...path, { k: 'index', i }], sites))
      }
      return
    case 'record':
      if (typeof value === 'object') {
        for (const [key, item] of Object.entries(value)) walk(ref.of, item, [...path, { k: 'key', key }], sites)
      }
      return
    case 'map':
      if (value instanceof Map) {
        let i = 0
        for (const [key, item] of value) {
          walk(ref.key, key, [...path, { k: 'mapKey', i }], sites)
          walk(ref.value, item, [...path, { k: 'mapValue', i }], sites)
          i++
        }
      }
      return
    case 'ref': {
      const type = named(ref.name)
      if (typeof value !== 'object') return
      if (type.kind === 'object' || type.kind === 'keyed') {
        for (const m of type.fields) {
          if (Object.hasOwn(value, m.name)) walk(m.type, Reflect.get(value, m.name), [...path, { k: 'key', key: m.name }], sites, m)
        }
      } else if (type.kind === 'union') {
        const tag: unknown = Reflect.get(value, type.tag)
        const variant = type.variants.find((v) => typeof tag === 'string' && v.tags.includes(tag))
        if (variant) walk({ k: 'ref', name: variant.type }, value, path, sites)
      } else if (type.kind === 'oneOf') {
        const member = type.members.find((m) => (m.k === 'array' ? Array.isArray(value) : typeof value === m.k))
        if (member) walk(member, value, path, sites)
      }
      return
    }
    default:
      return
  }
}

/** Replaces (or, with `remove`, deletes) the value at `path` inside `root`. */
function setAt(root: unknown, path: Step[], value: unknown, remove = false): unknown {
  if (path.length === 0) return value
  let parent: unknown = root
  for (const step of path.slice(0, -1)) parent = stepInto(parent, step)
  const last = path[path.length - 1]
  if (last.k === 'key' && typeof parent === 'object' && parent !== null) {
    if (remove) Reflect.deleteProperty(parent, last.key)
    else Reflect.set(parent, last.key, value)
  } else if (last.k === 'index' && Array.isArray(parent)) parent[last.i] = value
  else if ((last.k === 'mapKey' || last.k === 'mapValue') && parent instanceof Map) {
    const entries = [...parent]
    const entry = entries[last.i]
    if (entry) entries[last.i] = last.k === 'mapKey' ? [value, entry[1]] : [entry[0], value]
    parent.clear()
    for (const [k, v] of entries) parent.set(k, v)
  }
  return root
}

function stepInto(value: unknown, step: Step): unknown {
  if (step.k === 'key') return typeof value === 'object' && value !== null ? Reflect.get(value, step.key) : undefined
  if (step.k === 'index') return Array.isArray(value) ? value[step.i] : undefined
  if (!(value instanceof Map)) return undefined
  const entry = [...value][step.i]
  return entry ? entry[step.k === 'mapKey' ? 0 : 1] : undefined
}

function valueAt(root: unknown, path: Step[]): unknown {
  return path.reduce<unknown>((value, step) => stepInto(value, step), root)
}

/** A value of the wrong JS kind for `ref`. */
function wrongValue(ref: TypeRef): unknown {
  switch (ref.k) {
    case 'number':
      return pick(['1', true, [1], { n: 1 }])
    case 'string':
      return pick([1, false, ['s'], new Set(['s'])])
    case 'boolean':
      return pick([0, 'true', [], {}])
    case 'bytes':
      return pick([[1, 2], 'AQI=', {}])
    case 'array':
      return pick([{}, 'list', 3, new Map()])
    case 'tuple':
      return pick([[], {}, 'pair'])
    case 'record':
      return pick([[], 'record', 1, new Map([['a', 1]])])
    case 'map':
      return pick([{}, [], 'map'])
    case 'unknown':
      return undefined
    case 'ref': {
      const type = named(ref.name)
      if (type.kind === 'enum') return pick(['NOT_A_VALUE', type.values[0].toLowerCase() + '_', 7])
      if (type.kind === 'oneOf') return pick([new Set([1]), null])
      return pick(['object', [], 5, new Map()])
    }
  }
}

function clone<T>(value: T): T {
  return structuredClone(value)
}

/** One ill-typed variant per kind of mutation that applies at `site`. */
function mutations(root: unknown, site: Site): unknown[] {
  const out: unknown[] = []
  const ref = site.ref
  if (ref.k === 'unknown') return out
  out.push(setAt(clone(root), site.path, wrongValue(ref)))
  if (!ref.null) out.push(setAt(clone(root), site.path, null))
  // A node's own key (a path of one key) admits `undefined`, so that entry checks it is accepted.
  if (!ref.undefined && !site.member?.optional) out.push(setAt(clone(root), site.path, undefined))
  const value = valueAt(root, site.path)
  if (ref.k === 'ref' && typeof value === 'object' && value !== null && !(value instanceof Map)) {
    const type = named(ref.name)
    const fields = type.kind === 'object' || type.kind === 'keyed' ? type.fields : []
    const required = fields.filter((m) => !m.optional)
    if (required.length > 0) {
      const m = pick(required)
      out.push(setAt(clone(root), [...site.path, { k: 'key', key: m.name }], undefined, true))
    }
    if (type.kind !== 'enum' && type.kind !== 'oneOf') {
      out.push(setAt(clone(root), [...site.path, { k: 'key', key: pick(['bogusKey', 'not an identifier', '0']) }], 1))
    }
    if (type.kind === 'union') out.push(setAt(clone(root), [...site.path, { k: 'key', key: type.tag }], 'NO_SUCH_TAG'))
  }
  if ((ref.k === 'array' || ref.k === 'tuple') && Array.isArray(value)) {
    const element = ref.k === 'array' ? ref.of : ref.items[0]
    if (element) out.push(setAt(clone(root), [...site.path, { k: 'index', i: value.length }], wrongValue(element)))
  }
  if (ref.k === 'record' && typeof value === 'object' && value !== null) {
    out.push(setAt(clone(root), [...site.path, { k: 'key', key: pick(RECORD_KEYS) }], wrongValue(ref.of)))
  }
  if (ref.k === 'map' && value instanceof Map && value.size > 0) {
    out.push(setAt(clone(root), [...site.path, { k: 'mapValue', i: 0 }], wrongValue(ref.value)))
    out.push(setAt(clone(root), [...site.path, { k: 'mapKey', i: 0 }], wrongValue(ref.key)))
  }
  return out
}

// --- Entries ----------------------------------------------------------------------------------

interface Entry {
  mode: 'fields' | 'node'
  input: string
  error: string | null
  canonical?: string
}

const entries: Entry[] = []
const seen = new Set<string>()

function add(mode: Entry['mode'], value: unknown): void {
  const input = encodeValue(value)
  if (seen.has(`${mode}${input}`)) return
  seen.add(`${mode}${input}`)
  if (mode === 'fields' && !isRecord(value)) return
  const error = mode === 'fields' && isRecord(value) ? checkNodeFields(value) : checkNode(value)
  const entry: Entry = { mode, input, error }
  if (error === null && isRecord(value)) entry.canonical = mode === 'fields' ? canonicalNodeFields(value) : canonicalNode(value)
  entries.push(entry)
}

const root = named(table.root)
if (root.kind !== 'object') throw new Error('the root is not an object')

for (const member of root.fields) {
  for (const rich of [false, true]) {
    const partial = { [member.name]: genValid(member.type, 0, { rich }) }
    add('fields', partial)
    if (!rich) continue
    const sites: Site[] = []
    walk(member.type, partial[member.name], [{ k: 'key', key: member.name }], sites, member)
    const chosen = sites.length <= 4 ? sites : [sites[0], ...Array.from({ length: 3 }, () => pick(sites.slice(1)))]
    for (const site of chosen) for (const mutated of mutations(partial, site)) add('fields', mutated)
  }
}
// Several fields at once, in shuffled order, and the root itself of the wrong kind.
for (let i = 0; i < 40; i++) add('fields', genMembers(root.fields.filter(() => chance(0.05)), 0, { rich: false }, true))
add('fields', { bogusKey: 1, x: 1 })
add('fields', { 'not a field': 1 })
add('fields', { booleanOperation: undefined })
add('fields', { x: undefined })

for (let i = 0; i < 20; i++) {
  const node = genMembers(root.fields, 0, { rich: false }, i % 2 === 0)
  add('node', node)
  const sites: Site[] = []
  walk({ k: 'ref', name: table.root }, node, [], sites)
  for (let j = 0; j < 3; j++) for (const mutated of mutations(node, pick(sites))) add('node', mutated)
}
add('node', [])
add('node', 'node')

const invalid = entries.filter((e) => e.error !== null).length
writeFileSync(join(TYPES_DIR, 'ill-typed.json'), `${JSON.stringify({ entries }, null, 1)}\n`)
console.log(`ill-typed.json: ${entries.length} entries, ${invalid} ill-typed, ${entries.length - invalid} valid`)
