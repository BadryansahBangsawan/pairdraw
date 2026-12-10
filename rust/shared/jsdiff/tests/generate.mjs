// Writes cases.json, the expected results of jsdiff 8.0.4 under Node for this crate's tests.
// Run from the worktree root: node rust/shared/jsdiff/tests/generate.mjs
// Strings are JSON strings when well-formed and arrays of UTF-16 code units otherwise.
import { writeFileSync } from 'node:fs'
import { createTwoFilesPatch, diffLines, FILE_HEADERS_ONLY } from 'diff'

const enc = (s) => (s.isWellFormed() ? s : Array.from({ length: s.length }, (_, i) => s.charCodeAt(i)))

let seed = 12345
const next = () => ((seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) >>> 16)
const random = (n, alphabet) => Array.from({ length: n }, () => alphabet[next() % alphabet.length] + '\n').join('')
const cycle = (n, items) => Array.from({ length: n }, (_, i) => items[i % items.length] + '\n').join('')
const numbered = (n, change = {}) => Array.from({ length: n }, (_, i) => (change[i] ?? `line ${i}`) + '\n').join('')

const pairs = [
  ['empty texts', '', ''],
  ['identical', 'a\nb\n', 'a\nb\n'],
  ['empty old', '', 'a\nb\n'],
  ['empty new', 'a\nb\n', ''],
  ['first line', numbered(8), numbered(8, { 0: 'first' })],
  ['last line', numbered(8), numbered(8, { 7: 'last' })],
  ['old without trailing newline', 'a\nb', 'a\nb\n'],
  ['new without trailing newline', 'a\nb\n', 'a\nc'],
  ['neither with trailing newline', 'a\nb', 'a\nc'],
  ['crlf', 'a\r\nb\r\nc\r\n', 'a\r\nB\r\nc\r\n'],
  ['mixed line endings', 'a\r\nb\nc\r\n', 'a\nb\r\nc\n'],
  ['lone carriage return', 'a\rb\nc\n', 'a\rb\nd\n'],
  ['leading newlines', '\n\na\n', '\na\n\n'],
  ['lone surrogates', 'x\n\ud800y\nz\n', 'x\n\udc00y\nz\n'],
  ['surrogate pair split', 'a😀\n', 'a\ud83d\n\ude00\n'],
  ['two hunks', numbered(20), numbered(20, { 2: 'two', 10: 'ten' })],
  ['gap of six joins', numbered(20), numbered(20, { 2: 'two', 9: 'nine' })],
  ['gap of seven splits', numbered(20), numbered(20, { 2: 'two', 10: 'ten' })],
  ['jsx', '<Frame name="Card" w={320}>\n  <Text>Hello</Text>\n</Frame>\n', '<Frame name="Card" w={360}>\n  <Text>Hello</Text>\n  <Text>World</Text>\n</Frame>\n'],
  ['cycles', cycle(200, ['x', 'y', 'x', 'z']), cycle(180, ['y', 'x', 'z', 'x', 'x'])],
  ['random two letters', random(300, ['a', 'b']), random(280, ['a', 'b'])],
  ['random three letters', random(250, ['a', 'b', 'c']), random(260, ['a', 'b', 'c'])],
  ['repeated blank lines', '\n'.repeat(30), '\n'.repeat(12) + 'x\n' + '\n'.repeat(20)],
]

const patches = []
for (const [name, old, neu] of pairs) {
  const variants = [
    { label: 'jsxPatch', oldName: 'Card #1:2', newName: 'Card #1:2', options: { context: 3, headerOptions: FILE_HEADERS_ONLY } },
    { label: 'defaults', oldName: 'a.txt', newName: 'a.txt', oldHeader: 'old', newHeader: 'new', options: undefined },
    { label: 'context 0', oldName: 'a', newName: 'b', options: { context: 0, headerOptions: FILE_HEADERS_ONLY } },
    { label: 'surrogate names', oldName: 'n\ud800', newName: '\udfff', options: { context: 1 } },
  ]
  for (const v of variants) {
    const context = v.options?.context
    const headers = v.options === undefined ? null : v.options.headerOptions === FILE_HEADERS_ONLY ? 'file' : null
    patches.push({
      name: `${name} / ${v.label}`,
      old: enc(old),
      new: enc(neu),
      oldName: enc(v.oldName),
      newName: enc(v.newName),
      oldHeader: v.oldHeader ?? null,
      newHeader: v.newHeader ?? null,
      context: context ?? 4,
      headers,
      patch: enc(createTwoFilesPatch(v.oldName, v.newName, old, neu, v.oldHeader, v.newHeader, v.options)),
    })
  }
}
const changes = pairs.map(([name, old, neu]) => ({
  name,
  old: enc(old),
  new: enc(neu),
  changes: diffLines(old, neu).map((c) => ({ count: c.count, added: c.added, removed: c.removed, value: enc(c.value) })),
}))
writeFileSync(new URL('./cases.json', import.meta.url), JSON.stringify({ patches, changes }, null, 1) + '\n')
console.log(`${patches.length} patches, ${changes.length} change lists`)
