// Writes cases.json, the fixture `tests/fixtures.rs` checks this crate against, from Node's own
// answers. Run from this folder with Node (never Bun): node generate.mjs
// `enc` and `revive` are copied from a generated `index.cjs` (rust/fig-rs/index.cjs).
// Strings are stored as arrays of UTF-16 code units; numbers as `String(n)`, with "-0" for -0.
import { writeFileSync } from 'node:fs'

const MARKERS = ['$undefined', '$utf16', '$num', '$bigint', '$date', '$bytes', '$buffer', '$map', '$set', '$object']
const single = (v, key) => Object.keys(v).length === 1 && key in v
const looksLikeMarker = (v) => {
  const keys = Object.keys(v)
  return keys.length === 1 && MARKERS.includes(keys[0])
}
const enc = (v, key = '', skipToJson = false) => {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if (typeof v === 'number') return Number.isFinite(v) && !Object.is(v, -0) ? v : { $num: Object.is(v, -0) ? '-0' : String(v) }
  if (typeof v === 'string' && !v.isWellFormed()) return { $utf16: Array.from({ length: v.length }, (_, i) => v.charCodeAt(i)) }
  if (v === null || typeof v !== 'object') return v
  if (Array.isArray(v)) return v.map((x, i) => enc(x, String(i)))
  if (v instanceof Date) return { $date: Number.isNaN(v.getTime()) ? 'Invalid' : v.toISOString() }
  if (typeof Buffer !== 'undefined' && Buffer.isBuffer(v)) return { $buffer: Array.from(v) }
  if (v instanceof Uint8Array) return { $bytes: Array.from(v) }
  if (v instanceof Map) return { $map: [...v].map(([k, x]) => [enc(k), enc(x)]) }
  if (v instanceof Set) return { $set: [...v].map((x) => enc(x)) }
  if (!skipToJson && typeof v.toJSON === 'function') return enc(v.toJSON(key), key, true)
  const plain = Object.fromEntries(
    Object.entries(v)
      .filter(([, x]) => typeof x !== 'function')
      .map(([k, x]) => [k, enc(x, k)])
  )
  return looksLikeMarker(plain) ? { $object: plain } : plain
}
const fromUnits = (units) => String.fromCharCode(...units)
const revive = (v) => Array.isArray(v) ? v.map(revive)
  : v !== null && typeof v === 'object'
    ? (single(v, '$object') && v.$object !== null && typeof v.$object === 'object' && !Array.isArray(v.$object)
        ? Object.fromEntries(Object.entries(v.$object).map(([k, x]) => [k, revive(x)]))
      : single(v, '$undefined') ? undefined
      : single(v, '$utf16') ? fromUnits(v.$utf16)
      : single(v, '$num') ? Number(v.$num)
      : single(v, '$bigint') ? BigInt(v.$bigint)
      : single(v, '$date') ? new Date(v.$date)
      : single(v, '$bytes') ? Uint8Array.from(v.$bytes)
      : single(v, '$buffer') ? Buffer.from(v.$buffer)
      : single(v, '$map') ? new Map(v.$map.map(([k, x]) => [revive(k), revive(x)]))
      : single(v, '$set') ? new Set(v.$set.map(revive))
      : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, revive(x)])))
    : v

const units = (s) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i))
const num = (n) => (Object.is(n, -0) ? '-0' : String(n))
const attempt = (f, out) => {
  try {
    return out(f())
  } catch (e) {
    return { error: `${e.name}: ${e.message}` }
  }
}
const hasValidDate = (v) =>
  (v instanceof Date && !Number.isNaN(v.getTime())) || (Array.isArray(v) && v.some(hasValidDate))

const values = [
  undefined, null, true, false, 0, -0, 1, -1.5, 0.1, 1e21, 1e-7, 2 ** 53 + 2, NaN, Infinity, -Infinity, 5e-324,
  '', 'a', 'abc', '0', ' 12 ', '\ud800', 'x\udc00', '😀', '0x1f', '1e3', '-0', 'Infinity', '   7 ﻿',
  0n, 1n, -5n, 123456789012345678901234567890n,
  [], [1, 2], [null, undefined, 3], [[1, [2]], 'x'], ['\ud800'], [new Uint8Array([1, 2])],
  {}, { a: 1 }, { b: 1, a: 2, 1: 'x', 0: 'y', '01': 'z', 4294967295: 'big', 4294967294: 'max' },
  { $num: 'NaN' }, { $object: 5 }, { $foo: 1 }, { length: 3, 0: 'a' }, { __proto__x: 1 },
  new Map(), new Map([[1, 'a'], ['k', { x: undefined }]]), new Set(), new Set([1, NaN, 'z']),
  new Uint8Array(), new Uint8Array([0, 255, 7]), Buffer.from('hié'), Buffer.from([0xff, 0x41]),
  new Date(0), new Date('2024-03-01T00:00:00.001Z'), new Date(-62198755200000), new Date(8.64e15), new Date(NaN),
]

const keys = ['length', '0', '1', '2', '01', 'byteLength', 'size', 'a', 'b', '4294967294', '-1', 'missing']

const valueCases = values.map((v) => ({
  marker: JSON.stringify(enc(v)),
  typeof: typeof v,
  truthy: Boolean(v),
  string: hasValidDate(v) ? { error: 'unsupported' } : attempt(() => String(v), units),
  number: attempt(() => +v, num),
  get: keys.map((key) => {
    if (v === null || v === undefined) return attempt(() => v[key], () => null)
    const own = Object.prototype.hasOwnProperty.call(v, key)
    const inherited = !own && key in Object(v)
    const getter = ['length', 'byteLength', 'size'].includes(key)
    if (inherited && !getter) return { inherited: true }
    return { value: JSON.stringify(enc(v[key])) }
  }),
}))

const pairs = []
for (let i = 0; i < values.length; i++) {
  for (let j = 0; j < values.length; j++) {
    const a = values[i]
    const b = values[j]
    const zero = new Set([a]).has(b)
    pairs.push([i, j, a === b, zero])
  }
}

const texts = [
  '', ' ', '0', '-0', '+5', '12', ' 12 ', '1.5', '.5', '5.', '.', '1e3', '1E-3', '1e', '1e+', 'e5', 'Infinity', '-Infinity',
  'infinity', 'NaN', '0x1F', '0X1f', '0o17', '0b101', '0x', '0xg', '-0x10', '0x1fffffffffffff', '0x20000000000001',
  '0xfffffffffffffffffffffffffff', '123456789012345678901234567890', '9007199254740993', '12px', '  -42abc', '   7 ﻿',
  '1_000', '٣', '00012', '-', '+', '1.7976931348623157e309', '5e-325',
]
const textCases = texts.map((t) => ({
  text: units(t),
  number: num(Number(t)),
  parseInt: num(parseInt(t, 10)),
  bigint: attempt(() => BigInt(t), String),
}))

const numbers = [0, -0, 1, -1, 1.9, -1.9, 255, 256, -256, 2 ** 31, 2 ** 32, 2 ** 32 + 5, -(2 ** 31) - 1, 1e20, -1e20, NaN, Infinity, -Infinity, 4294967295.5]
const numberCases = numbers.map((n) => ({
  n: num(n),
  uint32: n >>> 0,
  int32: n | 0,
  uint8: Uint8Array.of(n)[0],
}))

const roundTrips = values
  .map((v) => JSON.stringify(enc(v)))
  .concat([
    '{"$object":{"$num":"x"}}', '{"$object":[1]}', '{"$num":"-0"}', '{"$num":5}', '{"$utf16":[104,55296]}',
    '{"$bigint":"0x10"}', '{"$bytes":[300,-1]}', '{"b":{"$undefined":true},"2":1,"1":2}', '{"$map":[[{"$num":"NaN"},[]]]}',
    '{"$date":"Invalid"}', '{"$set":[{"$set":[]}]}', '{"a":1,"$num":2}',
  ])
  .map((text) => ({ text, back: JSON.stringify(enc(revive(JSON.parse(text)))) }))

writeFileSync(
  new URL('cases.json', import.meta.url),
  JSON.stringify({ values: valueCases, pairs, texts: textCases, numbers: numberCases, roundTrips }) + '\n'
)
