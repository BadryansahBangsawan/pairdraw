/**
 * Writes the recording inputs of `pen-graph-rs` (the `graph.ts` driver) as JSON lines on stdout.
 *
 *     bun rust/parity/pen/build-inputs.ts > rust/pen-graph-rs/inputs.jsonl
 *     bun rust/parity/pen/build-inputs.ts parse > <file>   # the parse scripts alone
 *     bun rust/parity/pen/build-inputs.ts read  > <file>   # the read scripts alone
 *
 * The crate's inputs are every script of both kinds (`all`, the default).
 * `parse` scripts run `parsePen` on: the `.pen` fixture copies, every document the pen package
 * tests read (`captured.jsonl`, written by `capture-preload.ts`), hand-written documents that
 * reach every schema branch and failure, JSON texts V8 refuses in each way it reports, and a
 * fixed-seed generator of documents and of broken copies of them. `read` scripts run `readPen`
 * and `writePen` on the same documents, then edit the read graph through S1 operations and write
 * and read it again (round trips). The output is the same on every run.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const here = import.meta.dirname
const fixtures = join(here, '..', 'fixtures')
const mode = process.argv[2] ?? 'all'
const rows: string[] = []
const script = (ops: unknown[]) => rows.push(JSON.stringify({ fn: 'runPenScript', args: [JSON.stringify(ops)] }))

// ---- fixed-seed random numbers (mulberry32) --------------------------------------------------
let seed = 0x70656e21
const random = () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const int = (n: number) => Math.floor(random() * n)
const pick = <T>(items: readonly T[]): T => items[int(items.length)]

// ---- documents --------------------------------------------------------------------------------
const FIXTURES = [
  'pen-imports.pen',
  'pen-layout-defaults.pen',
  'pen-variables.pen',
  'pencil_button.pen',
  'pencil_simple.pen'
]
const fixtureTexts = FIXTURES.map((name) => readFileSync(join(fixtures, name), 'utf8'))

type Captured = { text: string; options: Record<string, unknown>; functions: string[] }
const captured: Captured[] = readFileSync(join(here, 'captured.jsonl'), 'utf8')
  .split('\n')
  .filter((line) => line.length > 0)
  .map((line) => {
    const row: unknown = JSON.parse(line)
    if (typeof row !== 'object' || row === null || !('text' in row) || typeof row.text !== 'string')
      throw new Error('captured.jsonl: a row without text')
    const options = 'options' in row && typeof row.options === 'object' && row.options !== null ? row.options : {}
    const functions = 'functions' in row && Array.isArray(row.functions) ? row.functions.map(String) : []
    return { text: row.text, options: { ...options }, functions }
  })

const doc = (fields: Record<string, unknown>, children: unknown[] = []) =>
  JSON.stringify({ version: '2.21', ...fields, children })
const node = (fields: Record<string, unknown>) => ({ id: 'n', type: 'frame', ...fields })

/** Hand-written documents: every schema branch, and a failing value for each field kind. */
function handDocuments(): string[] {
  const out: string[] = []
  // Not a document at all.
  for (const text of ['', ' ', 'null', '3', '"x"', 'true', '[]', '{}', '{"children":{}}', '{"children":null}'])
    out.push(text)
  // Comments and trailing commas (stripJSONComments).
  out.push('// c\n{"children":[]}')
  out.push('/* a */{"children":[/* b */],}')
  out.push('{"children":[{"id":"a","type":"frame",},],} // end')
  out.push('{"name":"a//b","children":[]}')
  out.push('{"name":"a/*b*/","children":[]}')
  out.push('{"children":[] /* unterminated')
  out.push('{"name":"esc\\"//x","children":[]}')
  out.push('{"children":[],\n}\n')
  out.push('{"children":[1,]}')
  // Document fields.
  out.push(doc({ name: 'Page', fonts: [{ name: 'Geist', url: 'g.ttf', extra: 1 }] }))
  out.push(doc({ fonts: [{ name: 1, url: 'g.ttf' }] }))
  out.push(doc({ themes: { Mode: ['Light', 'Dark'] }, modeConditions: { C: { Dark: '.dark' } } }))
  out.push(doc({ themes: { Mode: 'Light' } }))
  out.push(doc({ imports: { lib: './lib.pen' } }))
  out.push(doc({ imports: { lib: 3 } }))
  out.push(doc({ variables: { a: { type: 'color', value: '#fff' }, b: { type: 'number', value: 3 }, c: { type: 'boolean', value: true } } }))
  out.push(doc({ variables: { a: { type: 'color', value: [{ value: '#fff' }, { value: '#000', theme: { Mode: 'Dark' } }] } } }))
  out.push(doc({ variables: { a: { type: 'number', value: [{ value: 1, theme: { Mode: 3 } }] } } }))
  out.push(doc({ variables: { a: { type: 'color', value: null } } }))
  out.push(doc({ variables: { a: { type: 'string', value: 'x', codeSyntax: { WEB: 'var(--a)', iOS: 'a' } } } }))
  out.push(doc({ variables: { a: { type: 'string', value: 'x', codeSyntax: { CSS: 'a' } } } }))
  out.push(doc({ tokenSources: 'nope' }))
  out.push(doc({ tokenSources: [] }))
  out.push(doc({ tokenSources: [{ kind: 'css', path: 'a.css' }] }))
  out.push(doc({ designMemory: 3 }))
  out.push(doc({ designMemory: {} }))
  out.push(doc({ designMemory: { allowedColors: ['#fff'], decisions: [{ text: 'x' }] } }))
  out.push(doc({ statuses: 'x' }))
  out.push(doc({ statuses: { states: [{ id: 'todo', name: 'To do', color: '#fff' }] } }))
  out.push(doc({ enabledLibraries: [] }))
  out.push(doc({ enabledLibraries: 'x' }))
  out.push(doc({ sourceLibraryPublication: 3 }))
  out.push(doc({ unknownField: { deep: [1, 2] }, '1': 'integer key', b: 2 }))
  // Node fields.
  out.push(doc({}, [{ type: 'frame' }]))
  out.push(doc({}, [{ id: 'a' }]))
  out.push(doc({}, [3]))
  out.push(doc({}, [node({ x: 'a' })]))
  out.push(doc({}, [node({ x: 1, y: 2, width: 'fill_container', height: '$h', rotation: '$r' })]))
  out.push(doc({}, [node({ reusable: 'yes' })]))
  out.push(doc({}, [node({ theme: { Mode: 'Dark' }, enabled: '$on', opacity: 0.5, flipX: true })]))
  out.push(doc({}, [node({ theme: { Mode: 1 } })]))
  out.push(doc({}, [node({ fill: '#fff' })]))
  out.push(doc({}, [node({ fill: ['#fff', { type: 'color', color: '#000', enabled: false, blendMode: 'multiply' }] })]))
  out.push(doc({}, [node({ fill: { type: 'color' } })]))
  out.push(doc({}, [node({ fill: { type: 'gradient', gradientType: 'radial', center: { x: 0.5, y: 0.5 }, size: { width: 1, height: '$s' }, rotation: 45, colors: [{ color: '#fff', position: 0 }, { color: '#000', position: 1 }] } })]))
  out.push(doc({}, [node({ fill: { type: 'gradient', colors: [{ color: '#fff' }] } })]))
  out.push(doc({}, [node({ fill: { type: 'gradient', center: { x: 'a' } } })]))
  out.push(doc({}, [node({ fill: { type: 'image', url: 'a.png', mode: 'fill', transform: [1, 0, 0, 1, 0, 0], opacity: 1 } })]))
  out.push(doc({}, [node({ fill: { type: 'image', transform: [1, 0, 0] } })]))
  out.push(doc({}, [node({ fill: { type: 'image', transform: [1, 0, 0, 1, 0, 0, 9] } })]))
  out.push(doc({}, [node({ fill: { type: 'mesh_gradient', columns: 2, rows: 2, colors: ['#fff', 3], points: [[0, 0]] } })]))
  out.push(doc({}, [node({ fill: { type: 'shader', url: 's.sksl', opacity: '$o' } })]))
  out.push(doc({}, [node({ fill: { type: 'pattern', blendMode: 3 } })]))
  out.push(doc({}, [node({ fill: { type: 3 } })]))
  out.push(doc({}, [node({ fill: 3 })]))
  out.push(doc({}, [node({ stroke: { thickness: 2, fill: '#000', align: 'inside', join: 'round', cap: 'round' } })]))
  out.push(doc({}, [node({ stroke: { thickness: { top: 1, left: '$w' } } })]))
  out.push(doc({}, [node({ stroke: { thickness: { top: 'a', left: true } } })]))
  out.push(doc({}, [node({ stroke: { fill: '#000' } })]))
  out.push(doc({}, [node({ stroke: '#000', strokeWidth: { top: 1, right: 2 }, strokeLinecap: 'round', strokeLinejoin: 'miter', strokeAlignment: 'outside' })]))
  out.push(doc({}, [node({ strokeWidth: [1, 2] })]))
  out.push(doc({}, [node({ effect: { type: 'shadow', shadowType: 'inner', offset: { x: 1, y: 2 }, blur: 3, spread: 1, color: '#0008', blendMode: 'normal' } })]))
  out.push(doc({}, [node({ effect: [{ type: 'blur', radius: 4, enabled: '$e' }, { type: 'shader', url: 's.sksl' }] })]))
  out.push(doc({}, [node({ effect: { type: 'shadow', offset: { x: 1 } } })]))
  out.push(doc({}, [node({ effect: { radius: 1 } })]))
  out.push(doc({}, [node({ cornerRadius: [1, 2, '$r', 4] })]))
  out.push(doc({}, [node({ cornerRadius: [1, true] })]))
  out.push(doc({}, [node({ layout: 'vertical', gap: '$g', layoutIncludeStroke: true, padding: [1, 2, 3, 4], justifyContent: 'center', alignItems: 'end' })]))
  out.push(doc({}, [node({ padding: [1, 2] })]))
  out.push(doc({}, [node({ padding: [1, 2, 3] })]))
  out.push(doc({}, [node({ padding: [1, 2, 3, 4, 5] })]))
  out.push(doc({}, [node({ padding: [1] })]))
  out.push(doc({}, [node({ padding: ['a', true] })]))
  out.push(doc({}, [node({ layoutIncludeStroke: 'yes' })]))
  out.push(doc({}, [node({ clip: '$c', placeholder: true, slot: ['a', 'b'] })]))
  out.push(doc({}, [node({ slot: false })]))
  out.push(doc({}, [node({ slot: true })]))
  out.push(doc({}, [node({ placeholder: 'yes' })]))
  out.push(doc({}, [node({ type: 'ellipse', innerRadius: 0.5, startAngle: 0, sweepAngle: 180 })]))
  out.push(doc({}, [node({ type: 'polygon', polygonCount: 6 })]))
  out.push(doc({}, [node({ type: 'path', geometry: 'M0 0L1 1', fillRule: 'evenodd', viewBox: [0, 0, 24, 24] })]))
  out.push(doc({}, [node({ type: 'path', viewBox: [0, 0, 24] })]))
  out.push(doc({}, [node({ type: 'path', viewBox: [0, 0, 24, 'a'] })]))
  out.push(doc({}, [node({ type: 'text', content: 'Hi', textGrowth: 'auto', fontFamily: 'Inter', fontSize: 12, fontWeight: '$w', fontStyle: 'italic', letterSpacing: 1, lineHeight: 1.2, textAlign: 'center', textAlignVertical: 'middle', underline: true, strikethrough: '$s', href: null })]))
  out.push(doc({}, [node({ type: 'text', href: 3 })]))
  out.push(doc({}, [node({ type: 'text', content: 3 })]))
  out.push(doc({}, [node({ type: 'icon_font', iconFontName: 'star', iconFontFamily: 'lucide', weight: 400 })]))
  out.push(doc({}, [node({ type: 'icon', library: 'lucide', icon: 'star' })]))
  out.push(doc({}, [node({ type: 'ref', ref: 'c', descendants: { a: { fill: '#fff' }, 'a/b': { type: 'frame', id: 'x', children: [] } } })]))
  out.push(doc({}, [node({ type: 'ref', descendants: { a: { fill: 3 } } })]))
  out.push(doc({}, [node({ type: 'ref', descendants: { a: { children: [{ id: 'x' }] } } })]))
  out.push(doc({}, [node({ type: 'ref', descendants: { a: { descendants: { b: { x: 'a' } } } } })]))
  out.push(doc({}, [node({ type: 'ref', descendants: 3 })]))
  out.push(doc({}, [node({ type: 'prompt', model: 'm' }), node({ id: 's', type: 'script', scriptUri: 'a.js', inputs: { a: 1 } })]))
  out.push(doc({}, [node({ type: 'browser', url: 'https://x', deviceId: 'd', zoom: 1, scrollX: 0, scrollY: '$y' })]))
  out.push(doc({}, [node({ inputs: 3 })]))
  out.push(doc({}, [node({ status: 'todo' }), node({ id: 'b', status: 3 }), node({ id: 'c', status: '' })]))
  out.push(doc({}, [node({ metadata: { type: 'x' }, context: 'c' })]))
  out.push(doc({}, [node({ children: [node({ id: 'c', children: [node({ id: 'd', x: 'bad' })] })] })]))
  out.push(doc({}, [node({ children: 3 })]))
  out.push(doc({}, [node({ name: 1, context: 2, x: 'a', y: 'b' })]))
  out.push(doc({}, [node({ zoom: true, scrollX: null })]))
  // Numbers JSON reads as non-finite.
  out.push('{"children":[{"id":"a","type":"frame","x":1e999}]}')
  out.push('{"children":[{"id":"a","type":"frame","width":-1e999}]}')
  out.push('{"variables":{"a":{"type":"number","value":1e400}},"children":[]}')
  out.push('{"children":[{"id":"a","type":"frame","x":-0}]}')
  // Duplicate keys, prototype-like keys, odd strings.
  out.push('{"children":[],"children":[{"id":"a","type":"frame"}]}')
  out.push('{"name":"\\ud800","children":[]}')
  out.push('{"name":"\\u00e9\\u{","children":[]}')
  out.push('{"name":"é😀","children":[{"id":"😀","type":"frame","name":"\\u2028"}]}')
  // Lone surrogates and CJK text in names, ids and the keys a failure's path names.
  out.push('{"name":"\\udc00x","children":[{"id":"\\ud83d","type":"frame","name":"漢字"}]}')
  out.push('{"variables":{"\\ud83d":{"type":"color","value":3}},"children":[]}')
  out.push('{"name":"漢字","children":[{"id":"字","type":"text","content":"漢字 👍🏽"}]}')
  return out
}

/** JSON texts V8 refuses in each of the ways it reports (`JSON.parse` messages). */
function brokenJSON(): string[] {
  const out = [
    '{', '[', '{"a"', '{"a":', '{"a":1', '{"a":1,', '{"a" 1}', '{a:1}', "{'a':1}", '{"a":1 "b":2}',
    '[1 2]', '[1,]', '{"a":[1,2}', '"abc', '"a\\x"', '"a\\u12"', '"a\\u12g4"', '"\u0001"', '-', '-a',
    '1e', '1e+', '1.', '1.e3', '01', '00', '1 2', '{} x', 'tru', 'nul', 'undefined', 'NaN', 'Infinity',
    '-Infinity', '[object Object]', '{"a":tru}', '{"a":nulx}', '{"a":-}', '{"a":.5}', '{"a":+1}',
    '\t\n\r {', '{"a":"\n"}', '{"children":[{"id":"a","type":"frame","x":1.5.5}]}',
    '{"children": [ {"id": "a", "type": "frame"}, ] x }', '{"version":"2.21","children":[{"id":"a","type":"frame","name":"long enough text"} }',
    'a', 'ab', 'abcdefghijklmnopqrstuvwxyz', '{"x":1}abcdefghijklmnopqrstuvwxyz', '﻿{"children":[]}',
    '{"a":1} ', '{"é":1 x}', '[1,2,3,4,5,6,7,8,9,10,11,12,13 x]', '{"a":"b"}}', ']', '}', ',', ':',
    '{,}', '{"a":1,,"b":2}', '[,1]', '{"a"::1}', '{"a":1:}', '"\\', '"\\u', '[-]', '[1e]', '[1.]', '[01]',
    // V8 quotes the first UTF-16 unit of a bad token: half of a surrogate pair, or a CJK character.
    '👍🏽 thumbs', '{"children":[]} 👍🏽', '[1, 😀]', '漢字', '{"children":[]}漢', '{"漢":1 x}'
  ]
  return out
}

// ---- generator ----------------------------------------------------------------------------------
const TYPES = ['frame', 'rectangle', 'ellipse', 'text', 'group', 'line', 'path', 'polygon', 'icon_font', 'ref', 'note', 'unknown']
const NAMES = ['A', 'Box', 'Hero', '', 'é', 'Card/Primary']
const nums = () => pick<unknown>([0, 1, -1, 2.5, 100, '$v', 'fill_container', 'fit_content(40)', 1e21, -0.5])
const bools = () => pick<unknown>([true, false, '$b'])
const paints = (): unknown =>
  pick<() => unknown>([
    () => '#ff0000',
    () => '$c',
    () => ({ type: 'color', color: pick(['#fff', '#00000080', '$c']), enabled: bools() }),
    () => ({ type: 'gradient', gradientType: pick(['linear', 'radial', 'angular']), rotation: nums(), colors: [{ color: '#fff', position: 0 }, { color: '$c', position: 1 }] }),
    () => ({ type: 'image', url: 'a.png', mode: pick(['fill', 'fit', 'stretch']) }),
    () => [paints(), paints()]
  ])()

function genNode(depth: number, at: number): Record<string, unknown> {
  const type = pick(TYPES)
  const out: Record<string, unknown> = { type, id: `g${depth}_${at}_${int(1000)}` }
  if (random() < 0.6) out.name = pick(NAMES)
  if (random() < 0.5) out.x = int(400) - 100
  if (random() < 0.5) out.y = int(400) - 100
  if (random() < 0.5) out.width = nums()
  if (random() < 0.5) out.height = nums()
  if (random() < 0.3) out.fill = paints()
  if (random() < 0.2) out.stroke = paints()
  if (random() < 0.2) out.strokeWidth = pick<unknown>([1, { top: 1 }, '$w'])
  if (random() < 0.2) out.cornerRadius = pick<unknown>([4, [1, 2, 3, 4], '$r'])
  if (random() < 0.2) out.layout = pick(['horizontal', 'vertical', 'none'])
  if (random() < 0.2) out.padding = pick<unknown>([4, [1, 2], [1, 2, 3, 4]])
  if (random() < 0.15) out.effect = { type: pick(['shadow', 'blur', 'background_blur']), radius: nums() }
  if (random() < 0.15) out.opacity = nums()
  if (random() < 0.1) out.rotation = nums()
  if (random() < 0.1) out.enabled = bools()
  if (random() < 0.1) out.reusable = random() < 0.5
  if (random() < 0.1) out.theme = { Mode: pick(['Light', 'Dark']) }
  if (random() < 0.1) out.extraField = pick<unknown>([1, 'x', null, { a: [1] }])
  if (type === 'text') out.content = pick(['Hello', '', 'multi\nline'])
  if (type === 'ref') out.ref = pick(['g1_0_1', 'missing'])
  if (type === 'path') out.geometry = 'M0 0L10 10'
  if (depth < 3 && (type === 'frame' || type === 'group') && random() < 0.6) {
    out.children = Array.from({ length: int(4) }, (_, i) => genNode(depth + 1, i))
  }
  return out
}

function genDocument(): Record<string, unknown> {
  const out: Record<string, unknown> = { version: pick(['2.21', '2.8', '1.0']) }
  if (random() < 0.5) out.name = pick(NAMES)
  if (random() < 0.4) out.themes = { Mode: ['Light', 'Dark'] }
  if (random() < 0.5)
    out.variables = {
      c: { type: 'color', value: random() < 0.5 ? '#123456' : [{ value: '#fff' }, { value: '#000', theme: { Mode: 'Dark' } }] },
      v: { type: 'number', value: int(50) },
      b: { type: 'boolean', value: random() < 0.5 }
    }
  out.children = Array.from({ length: 1 + int(4) }, (_, i) => genNode(0, i))
  return out
}

/** A value of the wrong kind put at a random place in the document. */
function mutate(value: unknown, depth = 0): unknown {
  const wrong = () => pick<unknown>([3, 'x', true, null, [], {}, [1, 'a'], -1.5])
  if (Array.isArray(value)) {
    if (value.length === 0 || random() < 0.15) return wrong()
    const copy = [...value]
    const at = int(copy.length)
    copy[at] = mutate(copy[at], depth + 1)
    return copy
  }
  if (typeof value === 'object' && value !== null) {
    const keys = Object.keys(value)
    if (keys.length === 0 || random() < 0.15) return wrong()
    const key = pick(keys)
    return { ...value, [key]: mutate(Reflect.get(value, key), depth + 1) }
  }
  return wrong()
}

/** A text cut short, or with one character dropped, doubled or replaced. */
function breakText(text: string): string {
  const at = int(text.length + 1)
  switch (int(4)) {
    case 0:
      return text.slice(0, at)
    case 1:
      return text.slice(0, at) + text.slice(at + 1)
    case 2:
      return text.slice(0, at) + text.charAt(at) + text.slice(at)
    default:
      return text.slice(0, at) + pick(['x', '"', '{', '}', ',', ':', ']', '-', '1', '\u0001']) + text.slice(at + 1)
  }
}

// ---- output -------------------------------------------------------------------------------------
const documents = [...fixtureTexts, ...captured.map((row) => row.text), ...handDocuments()]
const generated = Array.from({ length: 200 }, () => JSON.stringify(genDocument()))

if (mode !== 'parse' && mode !== 'read' && mode !== 'all') throw new Error(`unknown mode ${mode}`)
if (mode === 'parse' || mode === 'all') {
  for (const text of documents) script([{ op: 'parsePen', text }])
  for (const text of brokenJSON()) script([{ op: 'parsePen', text }])
  for (const text of generated) script([{ op: 'parsePen', text }])
  for (const text of generated.slice(0, 150)) script([{ op: 'parsePen', text: JSON.stringify(mutate(JSON.parse(text))) }])
  for (const text of [...generated.slice(0, 100), ...fixtureTexts]) script([{ op: 'parsePen', text: breakText(text) }])
  for (const text of fixtureTexts) script([{ op: 'parsePen', text: breakText(text) }, { op: 'parsePen', text: breakText(text) }])
}
if (mode === 'read' || mode === 'all') {
  const quiet = [{ op: 'unsubscribe', name: 'main' }, { op: 'unsubscribe', name: 'recorder' }]
  for (const text of fixtureTexts) script([{ op: 'readPen', text }, { op: 'writePen' }])
  for (const row of captured)
    script([...quiet, { op: 'readPen', text: row.text, ...row.options }, { op: 'variablesState' }, { op: 'writePen' }])
  for (const text of [...handDocuments(), ...generated]) script([...quiet, { op: 'readPen', text }, { op: 'writePen' }])
  // Round trips: read, edit through S1, write; the written text is read again by the next row.
  for (const text of generated.slice(0, 50))
    script([
      ...quiet,
      { op: 'readPen', text },
      { op: 'createNode', type: pick(['FRAME', 'RECTANGLE', 'TEXT']), parent: '0:3', overrides: { x: int(50), name: 'Added' } },
      { op: 'writePen' }
    ])
  // Instance operations (S4 and S6) on a read graph, then written: refs, swaps, detaches, syncs.
  const library = doc({}, [
    { id: 'card', type: 'frame', reusable: true, layout: 'vertical', fill: '#fff', children: [{ id: 'title', type: 'text', content: 'Card' }] },
    { id: 'chip', type: 'frame', reusable: true, width: 40, height: 20, children: [{ id: 'label', type: 'text', content: 'Chip' }] },
    { id: 'panel', type: 'frame', reusable: true, layout: 'vertical', children: [{ id: 'body', type: 'frame', slot: ['card', 'chip'] }] },
    { id: 'c1', type: 'ref', ref: 'card', x: 100, descendants: { title: { content: 'First' } } },
    { id: 'c2', type: 'ref', ref: 'card', x: 300 },
    { id: 'p1', type: 'ref', ref: 'panel', y: 200, descendants: { body: { children: [{ id: 'in', type: 'ref', ref: 'chip' }] } } }
  ])
  const instanceScripts: unknown[][] = [
    [{ op: 'getInstances', componentId: 'card' }, { op: 'getMainComponent', id: 'c1' }],
    [{ op: 'detachInstance', id: 'c1' }],
    [{ op: 'swapInstanceComponent', id: 'c2', componentId: 'chip' }],
    [{ op: 'syncInstances', componentId: 'card' }],
    [{ op: 'createInstance', componentId: 'chip', parent: '0:3', overrides: { x: 500 } }],
    [{ op: 'getInstances', componentId: 'chip' }, { op: 'detachInstance', id: 'p1' }],
    [{ op: 'detachInstance', id: 'missing' }],
    // An unknown variable mutator quotes the name it was given, lone surrogates and the mark included.
    [{ op: 'updateVariable', id: 'v', mutator: '\ud83d' }, { op: 'updateVariable', id: 'v', mutator: 'a\udc00b \ufdd0' }],
    [{ op: 'updateVariableCollection', id: 'c', mutator: '\udfffx\ud800' }, { op: 'updateVariableCollection', id: 'c', mutator: '\ud83d\ude00\ufdd0' }]
  ]
  for (const ops of instanceScripts)
    script([...quiet, { op: 'readPen', text: library }, ...ops, { op: 'writePen' }])

  // Bundled fonts (`fonts` option) and error paths.
  const fontDoc = doc(
    {
      variables: { headingFont: { type: 'string', value: 'Geist-BoldItalic' } }
    },
    [
      { id: 't1', type: 'text', content: 'Hello', fontFamily: 'Geist-SemiBold', fontSize: 16 },
      { id: 't2', type: 'text', content: 'Bound', fontFamily: '$headingFont', fontSize: 18 },
      { id: 't3', type: 'icon_font', iconFontName: 'star', iconFontFamily: 'Geist-SemiBold' },
      { id: 't4', type: 'text', content: 'Unmapped', fontFamily: 'Inter', fontWeight: '700' }
    ]
  )
  script([
    ...quiet,
    {
      op: 'readPen',
      text: fontDoc,
      fonts: {
        'Geist-SemiBold': { family: 'Geist', style: 'SemiBold' },
        'Geist-BoldItalic': { family: 'Geist', style: 'Bold Italic' }
      }
    },
    { op: 'writePen' }
  ])
  script([{ op: 'readPen', text: doc({}, []), fonts: 'bad' }])
  script([{ op: 'readPen', text: doc({}, []), fonts: { a: { family: 'Geist' } } }])

  // Imported documents (`imports` option): createLibraryRoots, markLibraryRoots, importedComponentIds.
  const importedLib = doc(
    {
      themes: { Mode: ['Light', 'Dark'] },
      variables: {
        accent: {
          type: 'color',
          value: [
            { value: '#0066ff' },
            { value: '#66aaff', theme: { Mode: 'Dark' } }
          ]
        },
        shared: { type: 'number', value: 12 }
      }
    },
    [
      {
        id: 'wrapper',
        type: 'frame',
        theme: { Mode: 'Dark' },
        children: [
          {
            id: 'btn',
            type: 'frame',
            reusable: true,
            name: 'Button',
            fill: '$accent',
            children: [
              { id: 'lbl', type: 'text', content: 'Click' },
              { id: 'inner', type: 'frame', reusable: true, name: 'Inner' }
            ]
          }
        ]
      },
      {
        id: 'badge',
        type: 'frame',
        reusable: true,
        name: 'Badge',
        children: [{ id: 'bRef', type: 'ref', ref: 'btn' }]
      },
      { id: 'unused', type: 'frame', reusable: true, name: 'Unused' }
    ]
  )
  const hostDoc = doc(
    {
      imports: { ui: './ui.pen' },
      variables: { shared: { type: 'number', value: 99 } }
    },
    [
      { id: 'useBadge', type: 'ref', ref: 'ui:badge', x: 10, y: 20 },
      { id: 'useBtn', type: 'ref', ref: 'ui:btn', x: 100, descendants: { 'ui:lbl': { content: 'Go' } } },
      {
        id: 'hostComp',
        type: 'frame',
        reusable: true,
        children: [{ id: 's', type: 'frame', slot: ['ui:btn'] }]
      },
      { id: 'box', type: 'rectangle', fill: '$ui:accent', width: '$shared', height: '$ui:shared' }
    ]
  )
  script([
    ...quiet,
    {
      op: 'readPen',
      text: hostDoc,
      imports: { ui: { path: './ui.pen', text: importedLib } }
    },
    { op: 'variablesState' },
    { op: 'writePen' }
  ])
  script([
    ...quiet,
    {
      op: 'readPen',
      text: doc({ imports: { ui: './ui.pen' } }, [{ id: 'plain', type: 'rectangle' }]),
      imports: { ui: { path: './ui.pen', text: importedLib } }
    },
    { op: 'writePen' }
  ])
  script([{ op: 'readPen', text: doc({}, []), imports: 'bad' }])
  script([{ op: 'readPen', text: doc({}, []), imports: { ui: { path: './ui.pen' } } }])
  script([{ op: 'readPen', text: doc({}, []), imports: { ui: { path: './ui.pen', text: '{bad' } } }])
}
process.stdout.write(rows.map((row) => `${row}\n`).join(''))
