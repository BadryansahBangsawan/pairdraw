// Writes cases.json, the expected results of the TS Kiwi decoder under Node for this crate's
// tests, through the parity driver. Run from the worktree root:
// node --import="$(sh rust/parity/node-tools.sh)" rust/shared/kiwi/tests/generate.mjs
import { writeFileSync } from 'node:fs'

const { decodeSchema, decodeMessage } = await import('../../../parity/kiwi/decode.ts')
const { ByteBuffer, encodeBinarySchema, parseSchema, compileSchema } = await import(
  '../../../../packages/kiwi/src/schema-runtime/index.ts'
)

// The bindings' markers, as `enc` in a generated `index.cjs` writes them.
const enc = (v) => {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if (typeof v === 'number' && (Number.isNaN(v) || !Number.isFinite(v) || Object.is(v, -0)))
    return { $num: Object.is(v, -0) ? '-0' : String(v) }
  if (v instanceof Uint8Array) return { $bytes: Array.from(v) }
  if (Array.isArray(v)) return v.map(enc)
  if (v && typeof v === 'object') return Object.fromEntries(Object.keys(v).map((k) => [k, enc(v[k])]))
  return v
}
const run = (f) => {
  try {
    return { ok: enc(f()) }
  } catch (error) {
    return { error: `${error.name}: ${error.message}` }
  }
}

const schema = encodeBinarySchema(
  parseSchema(`
enum Kind { CARD = 1; BADGE = 2; }
struct Point { float x; float y; }
message Item { uint id = 1; Kind kind = 2; Point at = 3; string name = 4; byte[] data = 5; int64 big = 6; Item child = 7; bool flag = 8; uint64[] wide = 9; }
message Document { Item[] items = 1; Kind[] kinds = 2; }
`)
)
const codec = compileSchema(
  parseSchema(`
enum Kind { CARD = 1; BADGE = 2; }
struct Point { float x; float y; }
message Item { uint id = 1; Kind kind = 2; Point at = 3; string name = 4; byte[] data = 5; int64 big = 6; Item child = 7; bool flag = 8; uint64[] wide = 9; }
message Document { Item[] items = 1; Kind[] kinds = 2; }
`)
)
const document = codec.encodeDocument({
  items: [
    { id: 1, kind: 'BADGE', at: { x: 0.5, y: -2 }, name: 'né', data: new Uint8Array([1, 2]), big: -5n, child: { id: 9 }, flag: true, wide: [0n, 18446744073709551615n] },
    { id: 2 }
  ],
  kinds: ['CARD', 'BADGE']
})
const bytes = (fill) => {
  const bb = new ByteBuffer()
  fill(bb)
  return bb.toUint8Array()
}

const cases = [
  ['schema', Array.from(schema), null, null, null, run(() => decodeSchema(schema))],
  ['schema kind 3', [1, 65, 0, 3, 1, 98, 0, 3, 1, 4], null, null, null, run(() => decodeSchema(new Uint8Array([1, 65, 0, 3, 1, 98, 0, 3, 1, 4])))],
  ['schema bad type', [1, 65, 0, 2, 1, 98, 0, 4, 0, 1], null, null, null, run(() => decodeSchema(new Uint8Array([1, 65, 0, 2, 1, 98, 0, 4, 0, 1])))],
  ['schema truncated', [1, 65], null, null, null, run(() => decodeSchema(new Uint8Array([1, 65])))],
  ['document', Array.from(schema), Array.from(document), 'Document', null, run(() => decodeMessage(schema, document, 'Document'))],
  ['document headers', Array.from(schema), Array.from(document), 'Document', { Item: ['id', 'child'] }, run(() => decodeMessage(schema, document, 'Document', { Item: ['id', 'child'] }))],
  ['document cut', Array.from(schema), Array.from(document.slice(0, 20)), 'Document', null, run(() => decodeMessage(schema, document.slice(0, 20), 'Document'))],
  ['unknown field', Array.from(schema), [9, 0], 'Item', null, run(() => decodeMessage(schema, new Uint8Array([9, 0]), 'Item'))],
  ['enum out of range', Array.from(schema), [2, 7, 0], 'Item', null, run(() => decodeMessage(schema, new Uint8Array([2, 7, 0]), 'Item'))],
  ['array too long', Array.from(schema), [2, 9, 1], 'Document', null, run(() => decodeMessage(schema, new Uint8Array([2, 9, 1]), 'Document'))],
  ['string past end', Array.from(schema), [4, 97], 'Item', null, run(() => decodeMessage(schema, new Uint8Array([4, 97]), 'Item'))],
  ['float', Array.from(schema), Array.from(bytes((bb) => { bb.writeVarFloat(NaN); bb.writeVarFloat(-0) })), 'Point', null, run(() => decodeMessage(schema, bytes((bb) => { bb.writeVarFloat(NaN); bb.writeVarFloat(-0) }), 'Point'))],
  ['missing type', Array.from(schema), [], 'Nope', null, run(() => decodeMessage(schema, new Uint8Array([]), 'Nope'))],
  ['string header', Array.from(schema), Array.from(document), 'Document', { Item: 'id' }, run(() => decodeMessage(schema, document, 'Document', { Item: 'id' }))]
]
writeFileSync(
  new URL('./cases.json', import.meta.url),
  JSON.stringify(cases.map(([name, schemaBytes, message, root, headers, expected]) => ({ name, schemaBytes, message, root, headers, expected })), null, 1) + '\n'
)
console.log(`${cases.length} cases`)
