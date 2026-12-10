// Writes the fixtures `tests/fixtures.rs` checks this crate against, from Node's own answers.
// Run from this folder: node generate.mjs
// Strings are stored as arrays of UTF-16 code units so lone surrogates survive the fixture file;
// numbers as the two 32-bit halves of their bits.
import { writeFileSync } from 'node:fs'

let seed = 0x5eed
const rand = () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const pick = (items) => items[Math.floor(rand() * items.length)]
const units = (s) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i))

const keys = ['a', 'b', '0', '1', '10', '01', '-1', '4294967294', '4294967295', '__proto__', 'é', '\ud800', '😀', '']
const strings = ['', 'x', 'a"b', 'back\\slash', '\u0000\u001f\u007f', '  ', '\ud800', '\udc00z', '😀', 'tab\there']
const numberTexts = ['0', '-0', '1', '-1.5', '1e400', '-1e400', '1E+2', '1e-7', '0.1', '123456789012345678901234567890', '5e-324', '2e-324', '1.7976931348623157e308', '0.30000000000000004', '9007199254740993']
const space = () => pick(['', '', ' ', '\n', '\t', '\r\n  '])

function text(depth) {
  const r = rand()
  if (depth > 3 || r < 0.35) {
    const s = rand()
    if (s < 0.3) return pick(numberTexts)
    if (s < 0.6) return JSON.stringify(pick(strings))
    if (s < 0.7) return '"\\u' + pick(['00e9', 'D800', 'dc00', '0000', '2028']) + '\\/\\b\\f\\n\\r\\t"'
    return pick(['true', 'false', 'null'])
  }
  const n = Math.floor(rand() * 4)
  if (r < 0.65) {
    const items = Array.from({ length: n }, () => space() + text(depth + 1) + space())
    return '[' + items.join(',') + (n ? '' : space()) + ']'
  }
  const entries = Array.from({ length: n + 1 }, () => space() + JSON.stringify(pick(keys)) + space() + ':' + space() + text(depth + 1) + space())
  return '{' + entries.join(',') + '}'
}

function mutate(t) {
  const i = Math.floor(rand() * (t.length + 1))
  const r = rand()
  if (r < 0.4) return t.slice(0, i) + t.slice(i + 1)
  if (r < 0.8) return t.slice(0, i) + pick([',', ']', '}', '"', '\\', '-', '.', 'e', '0', ' ', '\u000b', ' ', 'x']) + t.slice(i)
  return t.slice(0, i)
}

const fixed = ['[01]', '{"a":1,}', '[1,]', ' 1 ', '1.', '-', '-0', '1e', '"\\x"', '"\t"', '["\\uD800"]', '"\\u00e9"', ' 1', '1\u000b', 'nul', '"\\uZZZZ"', '1E+2', '-0.0e-0', '', ' ', '{}', '[]', '{"b":1,"2":2,"a":3,"1":4,"b":5,"01":6,"4294967295":7,"4294967294":8,"__proto__":9}', '"\ud800"', '{"a":1}x', '+1', '.5', '0x10', 'Infinity', 'NaN', "'a'", '{a:1}', '[1 2]', '{"a" 1}', '{"a":}', '"\\u12"', '"\u0080￿"', '[[[[[]]]]]', '{"":{"":[]}}']
const parseCases = []
for (const t of fixed) parseCases.push(t)
for (let i = 0; i < 600; i++) {
  const t = text(0)
  parseCases.push(t)
  parseCases.push(mutate(t))
}
const parse = parseCases.map((t) => {
  let result = null
  try {
    result = units(JSON.stringify(JSON.parse(t)))
  } catch (error) {
    if (!(error instanceof SyntaxError)) throw error
  }
  return { text: units(t), result }
})
writeFileSync('parse.json', JSON.stringify(parse))

const view = new DataView(new ArrayBuffer(8))
const halves = (x) => {
  view.setFloat64(0, x)
  return [view.getUint32(0), view.getUint32(4)]
}
const numbers = [0, -0, 1, -1, 0.1, 0.2 + 0.1, 1e21, 1e-7, 1e-6, 123e-20, 2 ** 53, 2 ** 53 + 2, 1e20, 5e-324, Number.MAX_VALUE, -1e-7, 1.5e-10, 100, 123456789012345680000, 4.35, 0.000001234, 1e300, NaN, Infinity, -Infinity]
for (let i = 0; i < 3000; i++) {
  view.setUint32(0, Math.floor(rand() * 4294967296))
  view.setUint32(4, Math.floor(rand() * 4294967296))
  numbers.push(view.getFloat64(0))
  numbers.push(Math.round(rand() * 10 ** Math.floor(rand() * 25)) / 10 ** Math.floor(rand() * 25))
}
writeFileSync('numbers.json', JSON.stringify(numbers.map((x) => [...halves(x), String(x)])))
