/**
 * Writes the recording inputs of `kiwi-decode-rs` (the `decode.ts` driver) as JSON lines on
 * stdout: every Kiwi schema and message in the `.fig` fixture copies (split out by the TS
 * archive reader), truncated and corrupted copies of them, hand-built buffers that reach every
 * throw of the decoder, and a fixed-seed generator of schemas, messages and corruptions.
 *
 * Run from the worktree root: `bun rust/parity/kiwi/build-inputs.ts > inputs.part.jsonl`.
 * The output is the same on every run.
 */
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

import { unzipSync } from 'fflate'

import { inflateFigKiwiChunk } from '../../../packages/kiwi/src/fig/container.ts'
import { parseFigKiwiContainer } from '../../../packages/kiwi/src/fig/parse.ts'
import {
  ByteBuffer,
  compileSchema,
  encodeBinarySchema,
  type Definition,
  type Field,
  type Schema
} from '../../../packages/kiwi/src/schema-runtime/index.ts'

type Headers = Record<string, unknown>
const rows: string[] = []
const bytes = (data: Uint8Array) => ({ $bytes: Array.from(data) })
const row = (fn: string, args: unknown[]) => rows.push(JSON.stringify({ fn, args }))
const schemaRow = (schema: Uint8Array) => row('decodeSchema', [bytes(schema)])
const messageRow = (schema: Uint8Array, message: Uint8Array | unknown, root: unknown, headers?: Headers) =>
  row('decodeMessage', [
    schema,
    message instanceof Uint8Array ? bytes(message) : message,
    root,
    ...(headers === undefined ? [] : [headers])
  ].map((value) => (value instanceof Uint8Array ? bytes(value) : value)))

// ---- fixed-seed random numbers (mulberry32) --------------------------------------------------
let seed = 0x6b697769
const random = () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const int = (n: number) => Math.floor(random() * n)
const pick = <T>(items: readonly T[]): T => items[int(items.length)]

// ---- corruptions -----------------------------------------------------------------------------
const truncations = (data: Uint8Array, count: number): Uint8Array[] => {
  const cuts = new Set<number>([0, 1, data.length - 1])
  for (let i = 1; i <= count; i++) cuts.add(Math.floor((data.length * i) / (count + 1)))
  return [...cuts].filter((n) => n >= 0 && n < data.length).map((n) => data.slice(0, n))
}
const flipped = (data: Uint8Array): Uint8Array => {
  const copy = data.slice()
  if (copy.length > 0) copy[int(copy.length)] ^= 1 << int(8)
  return copy
}
const inserted = (data: Uint8Array): Uint8Array => {
  const at = int(data.length + 1)
  return Uint8Array.from([...data.slice(0, at), pick([0, 0x7f, 0x80, 0xff, int(256)]), ...data.slice(at)])
}

// ---- the fixture copies ----------------------------------------------------------------------
const fixtures = 'rust/parity/fixtures'
const NODE_CHANGE_HEADERS = { NodeChange: ['guid', 'phase', 'parentIndex', 'type', 'name'] }
for (const file of readdirSync(fixtures).filter((name) => name.endsWith('.fig')).sort()) {
  const archive = unzipSync(new Uint8Array(readFileSync(join(fixtures, file))))
  const canvas = archive['canvas.fig']
  if (!canvas) continue
  const payload = parseFigKiwiContainer(canvas)
  if (!payload) continue
  const schema = inflateFigKiwiChunk(payload.schemaDeflated)
  const message = payload.dataRaw
  schemaRow(schema)
  messageRow(schema, message, 'Message')
  messageRow(schema, message, 'Message', NODE_CHANGE_HEADERS)
  messageRow(schema, message.slice(0, message.length - 1), 'Message')
  // Prefixes keep the recording small; a message over 1 MB is recorded whole only twice.
  for (const length of [0, 1, 16, 256, 4096, 65536].filter((n) => n < message.length))
    messageRow(schema, message.slice(0, length), 'Message')
  for (const length of [4096, 65536].filter((n) => n < message.length))
    messageRow(schema, message.slice(0, length), 'Message', NODE_CHANGE_HEADERS)
  messageRow(schema, flipped(message.slice(0, 65536)), 'Message')
  if (message.length <= 1 << 20) {
    messageRow(schema, message, 'Message', { Message: ['type', 'sessionID'] })
    messageRow(schema, message, 'NodeChange')
    messageRow(schema, flipped(message), 'Message')
  }
  for (const cut of truncations(schema, 4)) schemaRow(cut)
  for (let i = 0; i < 3; i++) schemaRow(flipped(schema))
}

// ---- hand-built schemas and buffers ----------------------------------------------------------
const field = (name: string, type: string | null, value: number, isArray = false): Field => ({
  name,
  line: 0,
  column: 0,
  type,
  isArray,
  isDeprecated: false,
  value
})
const definition = (name: string, kind: Definition['kind'], fields: Field[]): Definition => ({
  name,
  line: 0,
  column: 0,
  kind,
  fields
})
const binary = (definitions: Definition[]) => encodeBinarySchema({ package: null, definitions })
const write = (fill: (bb: ByteBuffer) => void) => {
  const bb = new ByteBuffer()
  fill(bb)
  return bb.toUint8Array()
}

const handSchema: Definition[] = [
  definition('Color', 'ENUM', [field('RED', null, 0), field('GREEN', null, 1), field('BLUE', null, 7)]),
  definition('Point', 'STRUCT', [field('x', 'float', 1), field('y', 'float', 2)]),
  definition('Item', 'MESSAGE', [
    field('id', 'uint', 1),
    field('name', 'string', 2),
    field('color', 'Color', 3),
    field('point', 'Point', 4),
    field('tags', 'string', 5, true),
    field('data', 'byte', 6, true),
    field('big', 'int64', 7),
    field('ubig', 'uint64', 8),
    field('flag', 'bool', 9),
    field('small', 'int', 10),
    field('octet', 'byte', 11),
    field('child', 'Item', 12),
    field('points', 'Point', 13, true),
    field('colors', 'Color', 14, true)
  ]),
  definition('Document', 'MESSAGE', [field('items', 'Item', 1, true), field('title', 'string', 2)])
]
const hand = binary(handSchema)
const codec = compileSchema({ package: null, definitions: handSchema })
const encodeItem = codec.encodeItem as (message: unknown) => Uint8Array
const encodeDocument = codec.encodeDocument as (message: unknown) => Uint8Array
const item = {
  id: 7,
  name: 'café \u{1f600}',
  color: 'BLUE',
  point: { x: 1.5, y: -0.25 },
  tags: ['a', '', 'ÿ'],
  data: new Uint8Array([0, 1, 255]),
  big: -9007199254740993n,
  ubig: 18446744073709551615n,
  flag: true,
  small: -2147483648,
  octet: 200,
  child: { id: 1, child: { name: 'deep' } },
  points: [{ x: 0, y: 3.4028234663852886e38 }],
  colors: ['RED', 'GREEN']
}
const itemBytes = encodeItem(item)
const documentBytes = encodeDocument({ items: [item, { id: 2 }, { id: 3, name: 'x' }], title: 't' })
schemaRow(hand)
messageRow(hand, itemBytes, 'Item')
messageRow(hand, documentBytes, 'Document')
messageRow(hand, documentBytes, 'Document', { Item: ['id'] })
messageRow(hand, documentBytes, 'Document', { Item: [], Document: ['title'] })
messageRow(hand, documentBytes, 'Document', { Item: ['id', 'child', 'points'], Other: ['x'] })
messageRow(hand, documentBytes, 'Document', { Item: { $undefined: true } })
messageRow(hand, documentBytes, 'Document', { Item: 'id' })
messageRow(hand, documentBytes, 'Document', null)
for (const cut of truncations(documentBytes, 40)) messageRow(hand, cut, 'Document')
for (const cut of truncations(documentBytes, 20)) messageRow(hand, cut, 'Document', { Item: ['id'] })
for (const cut of truncations(itemBytes, 30)) messageRow(hand, cut, 'Item')
messageRow(hand, write((bb) => bb.writeVarFloat(1.25)), 'Point')
messageRow(hand, write((bb) => bb.writeByte(0)), 'Point')
messageRow(hand, new Uint8Array([0x00, 0x01]), 'Point')
messageRow(hand, new Uint8Array([0x40, 0x00, 0x00]), 'Point')
messageRow(hand, new Uint8Array([0xff, 0xff, 0xff, 0xff]), 'Point')
// Bad varints: unfinished, and five bytes whose top bits overflow 32.
messageRow(hand, new Uint8Array([0x80]), 'Item')
messageRow(hand, new Uint8Array([0xff, 0xff, 0xff, 0xff, 0xff, 0x00]), 'Item')
messageRow(hand, new Uint8Array([1, 0xff, 0xff, 0xff, 0xff, 0x7f, 0]), 'Item')
messageRow(hand, new Uint8Array([10, 0xff, 0xff, 0xff, 0xff, 0x0f, 0]), 'Item')
messageRow(hand, new Uint8Array([10, 0xfe, 0xff, 0xff, 0xff, 0x0f, 0]), 'Item')
// Enum values the schema lacks.
messageRow(hand, new Uint8Array([3, 2, 0]), 'Item')
messageRow(hand, new Uint8Array([3, 0xff, 0xff, 0xff, 0xff, 0x0f, 0]), 'Item')
messageRow(hand, new Uint8Array([14, 3, 0, 5, 7, 0]), 'Item')
// Unknown field IDs.
messageRow(hand, new Uint8Array([99, 0]), 'Item')
messageRow(hand, new Uint8Array([1, 5, 15, 0]), 'Item')
messageRow(hand, new Uint8Array([12, 99, 0, 0]), 'Item')
messageRow(hand, new Uint8Array([1, 2, 0x7f, 0, 0]), 'Document', { Item: ['name'] })
// Strings past the end, and string bytes TextDecoder repairs.
messageRow(hand, new Uint8Array([2, 0x61, 0x62]), 'Item')
messageRow(hand, new Uint8Array([2]), 'Item')
messageRow(hand, new Uint8Array([2, 0xef, 0xbb, 0xbf, 0x61, 0, 0]), 'Item')
messageRow(hand, new Uint8Array([2, 0xc3, 0x28, 0xed, 0xa0, 0x80, 0xf0, 0x9f, 0x98, 0, 0]), 'Item')
messageRow(hand, new Uint8Array([5, 2, 0xef, 0xbb, 0xbf, 0, 0x61]), 'Item')
// Arrays and byte arrays declaring more than is left.
messageRow(hand, new Uint8Array([5, 9, 0, 0]), 'Item')
messageRow(hand, new Uint8Array([6, 9, 1, 2]), 'Item')
messageRow(hand, new Uint8Array([13, 3, 0, 0]), 'Item')
messageRow(hand, new Uint8Array([1, 2, 0, 9, 0]), 'Document', { Item: ['id'] })
messageRow(hand, new Uint8Array([1, 1, 6, 9, 1, 0]), 'Document', { Item: ['id'] })
// 64-bit values: unfinished, ten bytes, and both ends.
messageRow(hand, new Uint8Array([7, 0x80]), 'Item')
messageRow(hand, new Uint8Array([8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]), 'Item')
messageRow(hand, new Uint8Array([7, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]), 'Item')
messageRow(hand, new Uint8Array([7, 0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]), 'Item')
// Duplicate fields keep their first place.
messageRow(hand, new Uint8Array([2, 0x61, 0, 1, 1, 2, 0x62, 0, 0]), 'Item')
// Roots: an enum, a struct, unknown and non-string types; falsy and wrong message arguments.
messageRow(hand, new Uint8Array([0]), 'Color')
messageRow(hand, new Uint8Array([1, 0]), 'Color')
messageRow(hand, new Uint8Array([]), 'Missing')
messageRow(hand, new Uint8Array([]), '')
messageRow(hand, new Uint8Array([]), 7)
messageRow(hand, new Uint8Array([]), null)
messageRow(hand, new Uint8Array([]), { $utf16: [0xd800, 0x49, 0x74, 0x65, 0x6d] })
messageRow(hand, null, 'Item')
messageRow(hand, 0, 'Point')
messageRow(hand, [1, 2, 0], 'Item')
messageRow(hand, 'abc', 'Item')
messageRow(hand, { $buffer: [1, 2, 0] }, 'Item')
row('decodeMessage', [null, bytes(new Uint8Array([0])), 'Item'])
row('decodeMessage', [[0], bytes(new Uint8Array([0])), 'Item'])
row('decodeSchema', [null])
row('decodeSchema', [''])
row('decodeSchema', [[1, 2]])
row('decodeSchema', [{ x: 1 }])
row('decodeSchema', [{ $buffer: Array.from(hand) }])
// `__proto__` as a field name: `result["__proto__"] = value` sets the prototype and adds no
// own property.
const protoSchema = binary([
  definition('Proto', 'MESSAGE', [field('__proto__', 'Child', 1)]),
  definition('Child', 'MESSAGE', [field('x', 'uint', 1)])
])
const protoCodec = compileSchema({
  package: null,
  definitions: [
    definition('Proto', 'MESSAGE', [field('__proto__', 'Child', 1)]),
    definition('Child', 'MESSAGE', [field('x', 'uint', 1)])
  ]
})
const protoMessage = Object.defineProperty({}, '__proto__', {
  value: { x: 1 },
  enumerable: true,
  writable: true,
  configurable: true
})
messageRow(protoSchema, (protoCodec.encodeProto as (value: unknown) => Uint8Array)(protoMessage), 'Proto')
// Nesting: shallow succeeds, deep overflows V8's stack, which Rust reports as the same RangeError.
const deepSchema = binary([definition('Deep', 'MESSAGE', [field('child', 'Deep', 1)])])
const deepMessage = (depth: number) => Uint8Array.from([...Array(depth).fill(1), 0])
messageRow(deepSchema, deepMessage(100), 'Deep')
messageRow(deepSchema, deepMessage(50000), 'Deep')

// Schemas only bytes can spell: bad kinds, bad types, odd names.
const raw = (fill: (bb: ByteBuffer) => void) => write(fill)
const def = (bb: ByteBuffer, name: string, kind: number, fields: [string, number, number, number][]) => {
  bb.writeString(name)
  bb.writeByte(kind)
  bb.writeVarUint(fields.length)
  for (const [fieldName, type, isArray, value] of fields) {
    bb.writeString(fieldName)
    bb.writeVarInt(type)
    bb.writeByte(isArray)
    bb.writeVarUint(value)
  }
}
const oddSchemas: [Uint8Array, [unknown, unknown, Headers?][]][] = [
  [new Uint8Array([]), []],
  [new Uint8Array([0]), [[new Uint8Array([]), 'X']]],
  [new Uint8Array([0x80]), []],
  [new Uint8Array([1, 0x41]), []],
  [new Uint8Array([1, 0x41, 0]), []],
  [new Uint8Array([1, 0x41, 0, 2]), []],
  [new Uint8Array([1, 0x41, 0, 2, 1, 0x62, 0]), []],
  [raw((bb) => { bb.writeVarUint(1); def(bb, 'A', 2, [['b', ~8, 0, 1]]) }), []],
  [raw((bb) => { bb.writeVarUint(1); def(bb, 'A', 2, [['b', -100, 0, 1]]) }), []],
  [raw((bb) => { bb.writeVarUint(1); def(bb, 'A', 2, [['b', 1, 0, 1]]) }), []],
  [raw((bb) => { bb.writeVarUint(1); def(bb, 'A', 0, [['b', 99, 3, 1]]) }), [[new Uint8Array([]), 'A']]],
  [
    raw((bb) => { bb.writeVarUint(2); def(bb, 'A', 2, [['b', 1, 0, 1]]); def(bb, 'B', 9, [['c', ~2, 1, 4]]) }),
    [[new Uint8Array([1, 4, 1, 2, 3, 4, 5, 0, 0]), 'A'], [new Uint8Array([4, 1, 7, 0]), 'B'], [new Uint8Array([4, 1, 7, 0]), 'B', { B: ['c'] }]]
  ],
  [
    raw((bb) => { bb.writeVarUint(2); def(bb, 'int', 1, [['v', ~5, 0, 1]]); def(bb, 'M', 2, [['a', 0, 0, 1], ['1', ~3, 0, 2], ['0', ~3, 0, 3], ['__proto__', ~3, 0, 4]]) }),
    [[new Uint8Array([1, 5, 2, 9, 3, 1, 4, 2, 0]), 'M'], [new Uint8Array([0x68, 0x69, 0]), 'int']]
  ],
  [
    raw((bb) => { bb.writeVarUint(3); def(bb, 'D', 2, [['x', ~3, 0, 1]]); def(bb, 'D', 2, [['y', ~5, 0, 1]]); def(bb, 'R', 2, [['d', 0, 0, 1], ['e', 1, 0, 2]]) }),
    [[new Uint8Array([1, 0x61, 0, 0]), 'D'], [new Uint8Array([1, 1, 0x61, 0, 0, 0]), 'R'], [new Uint8Array([2, 1, 0x62, 0, 0, 0]), 'R']]
  ],
  [
    raw((bb) => { bb.writeVarUint(3); def(bb, 'constructor', 2, [['a', ~3, 0, 1]]); def(bb, 'toString', 2, []); def(bb, 'E', 0, [['A', 0, 0, 1], ['B', 0, 0, 1], ['C', 0, 0, 4294967295]]) }),
    [
      [new Uint8Array([1, 5, 0]), 'constructor'],
      [new Uint8Array([1, 5, 0]), 'constructor', {}],
      [new Uint8Array([0]), 'toString', {}],
      [new Uint8Array([1, 5, 0]), 'constructor', { constructor: ['a'] }]
    ]
  ],
  [
    raw((bb) => { bb.writeVarUint(2); def(bb, 'E', 0, [['A', 0, 0, 1], ['B', 0, 0, 1], ['C', 0, 0, 4294967295]]); def(bb, 'S', 1, [['e', 0, 1, 1], ['f', ~6, 1, 2]]) }),
    [[new Uint8Array([3, 1, 0, 0xff, 0xff, 0xff, 0xff, 0x0f, 1, 3]), 'S'], [new Uint8Array([0, 0]), 'S']]
  ],
  [raw((bb) => { bb.writeVarUint(1); bb.writeString('﻿BOM'); bb.writeByte(1); bb.writeVarUint(0) }), [[new Uint8Array([]), 'BOM']]],
  [new Uint8Array([1, 0xc3, 0x28, 0, 1, 0, 0xff]), []]
]
for (const [schema, messages] of oddSchemas) {
  schemaRow(schema)
  for (const [message, root, headers] of messages) messageRow(schema, message, root, headers)
}

// ---- a fixed-seed generator -------------------------------------------------------------------
const NATIVE = ['bool', 'byte', 'int', 'uint', 'float', 'string', 'int64', 'uint64'] as const
const NAMES = ['a', 'b', 'id', 'name', 'value', 'kids', 'x', 'y', '0', '7', 'data', 'Ünï', 'type']
const randomString = () =>
  Array.from({ length: int(6) }, () => pick(['a', 'Z', ' ', 'é', '中', '\u{1f600}', '\n', '﻿'])).join('')
const randomSchema = (): Definition[] => {
  const count = 1 + int(5)
  const kinds = Array.from({ length: count }, (_, i) => (i === count - 1 ? 'MESSAGE' : pick(['ENUM', 'STRUCT', 'MESSAGE'] as const)))
  return kinds.map((kind, index) => {
    const name = `T${index}`
    if (kind === 'ENUM')
      return definition(name, kind, Array.from({ length: 1 + int(4) }, (_, i) => field(`V${i}`, null, i * (1 + int(3)))))
    const used = new Set<string>()
    const fields: Field[] = []
    for (let i = 0, n = int(6); i < n; i++) {
      const fieldName = pick(NAMES)
      if (used.has(fieldName)) continue
      used.add(fieldName)
      // Structs refer only to earlier definitions, so every value is finite.
      const targets = kinds.map((k, j) => [k, j] as const).filter(([k, j]) => j < index || (kind === 'MESSAGE' && k === 'MESSAGE'))
      const type = targets.length > 0 && random() < 0.35 ? `T${pick(targets)[1]}` : pick(NATIVE)
      fields.push(field(fieldName, type, kind === 'MESSAGE' ? 1 + int(30) : i + 1, random() < 0.3))
    }
    if (kind === 'MESSAGE') {
      const seen = new Set<number>()
      for (const f of fields) {
        while (seen.has(f.value)) f.value++
        seen.add(f.value)
      }
    }
    return definition(name, kind, fields)
  })
}
const randomValue = (schema: Definition[], type: string, depth: number): unknown => {
  switch (type) {
    case 'bool': return random() < 0.5
    case 'byte': return int(256)
    case 'int': return pick([0, -1, 1, 2147483647, -2147483648, int(1000) - 500])
    case 'uint': return pick([0, 1, 127, 128, 4294967295, int(100000)])
    case 'float': return pick([0, 1.5, -2.25, 1e-40, 3.4e38, Infinity, -Infinity, NaN, Math.fround(random())])
    case 'string': return randomString()
    case 'int64': return pick([0n, -1n, 9223372036854775807n, -9223372036854775808n, BigInt(int(1e9))])
    case 'uint64': return pick([0n, 1n, 18446744073709551615n, BigInt(int(1e9))])
  }
  const target = schema.find((d) => d.name === type)
  if (!target) return undefined
  if (target.kind === 'ENUM') return pick(target.fields).name
  return randomMessage(schema, target, depth + 1)
}
const randomMessage = (schema: Definition[], target: Definition, depth: number): Record<string, unknown> => {
  const message: Record<string, unknown> = {}
  for (const f of target.fields) {
    const type = f.type ?? 'bool'
    const isMessage = schema.find((d) => d.name === type)?.kind === 'MESSAGE'
    if (target.kind === 'MESSAGE' && (random() < 0.3 || (isMessage && depth > 2))) continue
    message[f.name] = f.isArray
      ? type === 'byte'
        ? Uint8Array.from({ length: int(4) }, () => int(256))
        : Array.from({ length: isMessage && depth > 2 ? 0 : int(3) }, () => randomValue(schema, type, depth))
      : randomValue(schema, type, depth)
  }
  return message
}
for (let n = 0; n < 160; n++) {
  const definitions = randomSchema()
  const schema = binary(definitions)
  const root = definitions[definitions.length - 1]
  const compiled = compileSchema({ package: null, definitions } satisfies Schema)
  const encode = compiled[`encode${root.name}`] as (message: unknown) => Uint8Array
  const message = encode(randomMessage(definitions, root, 0))
  const messages = definitions.filter((d) => d.kind === 'MESSAGE').map((d) => d.name)
  const headers = Object.fromEntries(messages.filter(() => random() < 0.6).map((name) => {
    const target = definitions.find((d) => d.name === name)
    return [name, (target?.fields ?? []).filter(() => random() < 0.5).map((f) => f.name)]
  }))
  schemaRow(schema)
  messageRow(schema, message, root.name)
  messageRow(schema, message, root.name, headers)
  messageRow(schema, message, pick(definitions).name)
  messageRow(schema, flipped(message), root.name)
  messageRow(schema, inserted(message), root.name, headers)
  if (message.length > 1) messageRow(schema, message.slice(0, int(message.length)), root.name, random() < 0.5 ? headers : undefined)
  if (n % 4 === 0) schemaRow(flipped(schema))
  if (n % 4 === 1) schemaRow(schema.slice(0, int(schema.length)))
  if (n % 4 === 2) messageRow(inserted(schema), message, root.name)
}

process.stdout.write(rows.join('\n') + '\n')
