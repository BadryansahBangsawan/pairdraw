/**
 * Writes `rust/core-editor-e9-rs/inputs.jsonl` (70 MB, so `recordings.sh pack` gzips it) for the E9a driver (`../e9.ts`): one
 * `{"fn":"runEditorE9Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts, one or more per operation, reaching every branch of the registry, the
 *    `.fig` helpers and every argument error the driver throws;
 * 2. generated scripts (mulberry32, seed `SEED`): file names and mime types for the registry's
 *    finders over random orders of the built-in adapters.
 *
 * The output is a pure function of this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/e9/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { documentLines, openLines } from './build-document-inputs.ts'
import { figLines } from './build-fig-inputs.ts'
import { svgLines, vectorizeLines } from './build-svg-inputs.ts'
import { htmlLines } from './build-html-inputs.ts'
import { codeLines } from './build-code-inputs.ts'
import { drawioLines } from './build-drawio-inputs.ts'
import { drawioWriteLines } from './build-drawio-write-inputs.ts'
import { patchLines } from './build-patch-inputs.ts'
import { writeLines } from './build-write-inputs.ts'
import { readDesignTokens } from '../../../../packages/core/src/io/formats/design-tokens/read.ts'

const SEED = 20261215

type Op = Record<string, unknown>

const script = (...ops: Op[]): string => JSON.stringify([{ op: 'editorCreate' }, ...ops])
const lines: string[] = []
const add = (...ops: Op[]) => lines.push(script(...ops))

// --- registry: data ----------------------------------------------------------------------------
add({ op: 'ioFormats' })
for (const id of ['fig', 'pen', 'drawio', 'mermaid', 'png', 'jpg', 'webp', 'svg', 'pdf', 'pptx', 'jsx', 'tailwind-jsx', 'html', 'nope'])
  add({ op: 'ioGetFormat', id })
add({ op: 'ioFormats', ids: ['html', 'pen', 'fig'] })
add({ op: 'ioFormats', ids: [] })
add({ op: 'ioFormats', ids: ['pen', 'pen'] })
add({ op: 'ioFormats', ids: ['bad'] })
add({ op: 'ioFormats', ids: 'fig' })
add({ op: 'ioFormats', ids: [1] })
add({ op: 'ioFormats', ids: null })
add({ op: 'ioGetFormat', id: 'pen', ids: ['fig'] })
add({ op: 'ioGetFormat', id: 3 })
add({ op: 'ioGetFormat' })

// --- registry: finders -------------------------------------------------------------------------
const names = [
  'a.fig', 'A.FIG', 'x.Jam', 'x.jam', 'noext', '', '.', 'a.', '.fig', 'a.b.fig', 'a.fig.png',
  'doc.pen', 'DOC.PEN', 'doc.pen.json', 'x.drawio', 'x.DIO', 'flow.drawio.png', 'flow.DRAWIO.SVG', 'flow.png', 'flow.svg',
  'g.mmd', 'g.MERMAID', 'g.txt', 'a.jsx', 'a.html', 'a.pdf', 'a.pptx', 'a.webp', 'a.jpg', 'a.png',
  'dir.fig/file', 'a.fig ', ' a.fig', 'a\n.fig', 'a.fig\n', 'ÄÖ.FIG', 'İ.pen', 'ǅ.mmd'
]
const mimes = [undefined, 'application/json', 'application/vnd.jgraph.mxfile', 'text/vnd.mermaid', 'text/plain', 'application/octet-stream', '']
for (const name of names) {
  add({ op: 'ioFind', kind: 'reader', name })
  add({ op: 'ioFind', kind: 'writer', name })
}
for (const mime of mimes) {
  add({ op: 'ioFind', kind: 'reader', name: 'unknown.bin', mime })
  add({ op: 'ioFind', kind: 'reader', name: 'a.fig', mime })
  add({ op: 'ioFind', kind: 'reader', name: 'a.pen', mime })
}
add({ op: 'ioFind', kind: 'readable' })
add({ op: 'ioFind', kind: 'writable' })
for (const scope of ['document', 'page', 'selection', 'node']) add({ op: 'ioFind', kind: 'export', scope })
add({ op: 'ioFind', kind: 'export', scope: 'bad' })
add({ op: 'ioFind', kind: 'export' })
add({ op: 'ioFind', kind: 'bad' })
add({ op: 'ioFind' })
add({ op: 'ioFind', kind: 'reader' })
add({ op: 'ioFind', kind: 'reader', name: 'a.pen', mime: 3 })
add({ op: 'ioFind', kind: 'writer', name: 'a.pen', ids: ['fig'] })
add({ op: 'ioFind', kind: 'reader', name: 'a.jsx', ids: ['tailwind-jsx', 'jsx'] })
add({ op: 'ioFind', kind: 'readable', ids: ['png', 'mermaid', 'pen'] })
add({ op: 'ioFind', kind: 'export', scope: 'page', ids: ['pen', 'svg'] })

// --- fig helpers -------------------------------------------------------------------------------
const pg = (id: string, name: string) => ({ id, name })
const pageSets: Op[][] = [
  [],
  [pg('a', 'Page 1')],
  [pg('a', 'Page 1'), pg('b', 'Cover')],
  [pg('a', 'Page 1'), pg('b', '  COVER  '), pg('c', 'Cover')],
  [pg('a', 'Page 1'), pg('b', 'Cover page'), pg('c', 'Icons')],
  [pg('a', 'Page 1'), pg('b', 'my cover art'), pg('c', 'cover')],
  [pg('a', ' Cover '), pg('b', 'x')],
  [pg('a', '﻿cover'), pg('b', 'x')],
  [pg('a', '\u0085cover'), pg('b', 'x')],
  [pg('a', 'COVER '), pg('b', 'x')],
  [pg('a', 'ΑΣ'), pg('b', 'cover')],
  [pg('a', 'İcover'), pg('b', 'x')],
  [pg('a', ''), pg('b', 'x')]
]
for (const pages of pageSets) add({ op: 'figThumbnailPageId', pages })
add({ op: 'figThumbnailPageId' })
add({ op: 'figThumbnailPageId', pages: 'x' })
add({ op: 'figThumbnailPageId', pages: [null] })
add({ op: 'figThumbnailPageId', pages: [{ id: 'a' }] })
add({ op: 'figThumbnailPageId', pages: [{ id: 1, name: 'a' }] })

const ROOT = '0:1'
const compression = (value: string) => ({
  op: 'updateNode',
  id: ROOT,
  changes: { pluginData: [{ pluginId: 'pairdraw', key: 'figCompression', value }] }
})
add({ op: 'figCompression' }, { op: 'figCompressionLevel' })
for (const value of ['fast', 'smaller', 'smallest', 'bad', '', 'FAST'])
  add(compression(value), { op: 'figCompression' }, { op: 'figCompressionLevel' })
add(
  {
    op: 'updateNode',
    id: ROOT,
    changes: { pluginData: [{ pluginId: 'open-pencil', key: 'figCompression', value: 'smaller' }] }
  },
  { op: 'figCompressionLevel' }
)
add(
  {
    op: 'updateNode',
    id: ROOT,
    changes: { pluginData: [{ pluginId: 'other', key: 'figCompression', value: 'smallest' }] }
  },
  { op: 'figCompressionLevel' }
)

const binding = (libraryId: string, revisionId: string, enabled = true) => ({ libraryId, revisionId, enabled })
add({ op: 'figApplyDocumentPluginData' })
add({ op: 'updateEnabledLibraries', set: [binding('l1', 'r1')] }, { op: 'figApplyDocumentPluginData' })
add({ op: 'updateEnabledLibraries', set: [binding('l1', 'r1'), binding('l2', 'r2', false)] }, { op: 'figApplyDocumentPluginData' })
const libEntry = { pluginId: 'pairdraw', key: 'enabledLibraries', value: '[{"libraryId":"old","revisionId":"x","enabled":true}]' }
add({ op: 'updateNode', id: ROOT, changes: { pluginData: [libEntry, { pluginId: 'pairdraw', key: 'documentId', value: '"zzz"' }, { pluginId: 'p', key: 'k', value: 'v' }] } }, { op: 'figApplyDocumentPluginData' })
add({ op: 'updateNode', id: ROOT, changes: { pluginData: [libEntry, { pluginId: 'open-pencil', key: 'enabledLibraries', value: '[]' }] } }, { op: 'updateEnabledLibraries', set: [binding('l1', 'r1')] }, { op: 'figApplyDocumentPluginData' })
add({ op: 'updateNode', id: ROOT, changes: { pluginData: [libEntry] } }, { op: 'updateEnabledLibraries', set: [binding('l1', 'r1')] }, { op: 'updateEnabledLibraries', delete: ['l1'] }, { op: 'figApplyDocumentPluginData' })

// --- page lookup (`io/subgraph.ts`) ------------------------------------------------------------
add({ op: 'ioFindPageId', id: '0:2' }, { op: 'ioFindPageId', id: '0:1' }, { op: 'ioFindPageId', id: 'nope' }, { op: 'ioFindPageChildId', id: '0:2' }, { op: 'ioFindPageChildId', id: '0:1' })
add({ op: 'createNode', type: 'FRAME', parent: '0:2' }, { op: 'createNode', type: 'RECTANGLE', parent: '0:3' }, { op: 'createNode', type: 'ELLIPSE', parent: '0:4' },
  { op: 'ioFindPageId', id: '0:5' }, { op: 'ioFindPageChildId', id: '0:5' }, { op: 'ioFindPageChildId', id: '0:3' }, { op: 'ioFindPageId', id: '0:3' }, { op: 'ioFindPageChildId', id: '0:4' })
add({ op: 'createPage', name: 'Two' }, { op: 'ioFindPageId', id: '0:6' }, { op: 'ioFindPageChildId', id: '0:6' })
add({ op: 'ioFindPageId' })
add({ op: 'ioFindPageChildId', id: 7 })

add({ op: 'ioFind', kind: 'bogus' })

// --- generated: registry finders ---------------------------------------------------------------
function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(SEED)
const pick = <T>(items: readonly T[]): T => items[Math.floor(rand() * items.length)]
const IDS = ['fig', 'pen', 'drawio', 'mermaid', 'png', 'jpg', 'webp', 'svg', 'pdf', 'pptx', 'jsx', 'tailwind-jsx', 'html']
const STEMS = ['a', 'Doc', 'x.y', 'flow', 'file name', '日本', '']
const EXTS = ['fig', 'jam', 'pen', 'drawio', 'dio', 'mmd', 'mermaid', 'png', 'svg', 'jsx', 'html', 'json', 'bin', 'FIG', 'Pen', 'DrawIO', 'drawio.png', 'DRAWIO.SVG', '']
for (let i = 0; i < 300; i++) {
  const count = Math.floor(rand() * 6)
  const ids = Array.from({ length: count }, () => pick(IDS))
  const name = `${pick(STEMS)}${rand() < 0.1 ? '' : '.'}${pick(EXTS)}`
  const mime = pick(mimes)
  const withIds = rand() < 0.6 ? { ids } : {}
  add({ op: 'ioFind', kind: 'reader', name, mime, ...withIds })
  add({ op: 'ioFind', kind: 'writer', name, ...withIds })
}

// --- `.pen` documents ----------------------------------------------------------------------------
// The documents of the `.pen` driver's recording (`rust/pen-graph-rs/inputs.jsonl`: hand-made and
// generated, one per branch of the reader), read through the adapter, and written back.
interface PenReadOp {
  op: string
  text?: string
  images?: Record<string, string>
  fonts?: unknown
  imports?: unknown
}
const penDocs = new Map<string, Record<string, string> | undefined>()
for (const line of readFileSync(join(import.meta.dirname, '../../../pen-graph-rs/inputs.jsonl'), 'utf8').split('\n')) {
  if (!line) continue
  const ops: PenReadOp[] = JSON.parse(JSON.parse(line).args[0])
  for (const op of ops) {
    if (op.op !== 'readPen' || typeof op.text !== 'string' || op.imports !== undefined) continue
    if (!penDocs.has(op.text)) penDocs.set(op.text, op.images)
  }
}
const END_STATE: Op[] = [{ op: 'editorState' }]
const penFile = (name: string, data: string, extra: Op = {}) => ({ op: 'ioReadDocument', name, data, ...extra })
const writePen: Op = { op: 'ioWriteDocument', format: 'pen' }
let docIndex = 0
for (const [data, images] of penDocs) {
  docIndex++
  // Every other document goes with a layout-free end state, the rest are written back as well.
  const files = images ? { files: images } : {}
  add(penFile('doc.pen', data, files), ...(docIndex % 2 === 0 ? [writePen] : END_STATE))
}

// The repo's own `.pen` fixtures (copies under `rust/parity/fixtures`), alone and written back;
// `pen-imports.pen` also with the library it imports, which the host opens for it.
const FIXTURES = join(import.meta.dirname, '../../fixtures')
for (const fixture of ['pen-layout-defaults', 'pen-variables', 'pencil_button', 'pencil_simple', 'pen-imports']) {
  const data = readFileSync(join(FIXTURES, `${fixture}.pen`), 'utf8')
  add(penFile(`${fixture}.pen`, data), writePen, { op: 'editorState' })
}
{
  const data = readFileSync(join(FIXTURES, 'pen-imports.pen'), 'utf8')
  const library = JSON.stringify({ version: '2.21', children: [{ type: 'frame', id: 'button', reusable: true, width: 120, height: 40, fill: '#336699' }] })
  add(penFile('pen-imports.pen', data, { imports: { './library/ui.lib.pen': { data: library } } }), writePen, { op: 'editorState' })
  add(penFile('pen-imports.pen', data, { imports: {} }), writePen)
}

// Hand-built documents: the host's files and imports, every warning, every error.
const b64 = (bytes: number[]) => Buffer.from(bytes).toString('base64')
// A 3x2 PNG header (signature, IHDR) is all the image store reads.
const PNG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 3, 0, 0, 0, 2, 8, 6, 0, 0, 0, 0, 0, 0, 0]
const JPEG = [0xff, 0xd8, 0xff, 0xe0, 0, 16, 0x4a, 0x46, 0x49, 0x46, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0]
const pen = (children: unknown[], extra: Record<string, unknown> = {}) => JSON.stringify({ version: '2.10', children, ...extra })
const frame = (id: string, extra: Record<string, unknown> = {}) => ({ type: 'frame', id, width: 100, height: 50, ...extra })
const image = (id: string, url: string) => frame(id, { fill: { type: 'image', url, mode: 'fill' } })
const dataURL = (bytes: number[]) => `data:image/png;base64,${b64(bytes)}`

// errors of the registry dispatch and of the host input
add({ op: 'ioReadDocument', name: 'a.png', data: '' })
add({ op: 'ioReadDocument', data: '' })
add({ op: 'ioReadDocument', name: 'a.fig', data: '' })
add({ op: 'ioReadDocument', name: 'a.drawio', data: '' })
add({ op: 'ioReadDocument', name: 'noext', mime: 'application/json', data: pen([]) })
add({ op: 'ioReadDocument', name: 'a.pen', mime: 7, data: pen([]) })
add({ op: 'ioReadDocument', name: 5, data: pen([]) })
add({ op: 'ioReadDocument', name: 'a.pen' })
add({ op: 'ioReadDocument', name: 'a.pen', data: 5 })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), files: [] })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), files: { 'x.png': 5 } })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), imports: 5 })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), imports: { 'b.pen': 5 } })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), imports: { 'b.pen': { name: 5, data: '' } } })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), imports: { 'b.pen': { data: pen([]), files: 1 } } })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), ids: ['fig'] })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([]), ids: ['pen'] })
add({ op: 'ioReadDocument', name: 'a.pen', data: '{not json' })
add({ op: 'ioReadDocument', name: 'a.pen', data: '[]' })
add({ op: 'ioReadDocument', name: 'a.pen', data: '﻿' + pen([frame('a')]) }, { op: 'editorState' })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([{ type: 'wat', id: 'q' }, { type: 'wat2', id: 'q2' }, frame('k')]) })
add({ op: 'ioWriteDocument', format: 'fig' })
add({ op: 'ioWriteDocument', format: 'png' })
add({ op: 'ioWriteDocument', format: 'nope' })
add({ op: 'ioWriteDocument', format: 'drawio' })
add({ op: 'ioWriteDocument', format: 'pen', ids: ['fig'] })
add({ op: 'ioWriteDocument' })
add({ op: 'ioExportContent', format: 'png' })
add({ op: 'ioExportContent', format: 'pen' })
add({ op: 'ioExportContent', format: 'svg' })
add({ op: 'ioWriteDocument', format: 'pen' })

// images: files, data URLs, percent-escaped paths, missing ones
const imgDoc = pen([image('a', 'img/a.png'), image('b', 'img/b%20c.png'), image('c', 'missing.png'), image('d', dataURL(PNG)), image('e', 'data:image/png;base64,@@@'), image('f', 'data:text/plain,hello'), image('g', 'img/a.png')])
add({ op: 'ioReadDocument', name: 'a.pen', data: imgDoc, files: { 'img/a.png': b64(PNG), 'img/b c.png': b64(JPEG) } }, { op: 'ioWriteDocument', format: 'pen' })
add({ op: 'ioReadDocument', name: 'a.pen', data: imgDoc })
add({ op: 'ioReadDocument', name: 'a.pen', data: imgDoc, files: { 'img/a.png': null, 'img/b c.png': '!!' } })
add({ op: 'ioReadDocument', name: 'a.pen', data: pen([image('a', 'img%2Fa.png'), image('b', 'a%E0%A4%A.png'), image('c', 'a/../b.png'), image('d', 'a%5Cb.png')]), files: { 'img%2Fa.png': b64(PNG), 'a%E0%A4%A.png': b64(PNG), 'a/../b.png': b64(JPEG), 'a%5Cb.png': b64(PNG), 'img/a.png': b64(PNG) } })
for (const url of ['data:image/png;base64,', `data:;base64,${b64(PNG)}`, `data:image/png;base64,${b64(PNG).replace(/=+$/, '')}`, `data:image/png;BASE64,${b64(PNG)}`, `data:image/png;base64,${b64(PNG).slice(0, 8)}%0A${b64(PNG).slice(8)}`, `data:image/png,%89PNG%0D%0A%1A%0A`, 'data:image/png;base64,QQ=', 'data:image/png;base64,Q', 'data:image/png;base64 ,QUJD', 'data:image/png;base64,QUJD#frag', 'data:image/png;base64,QU JD', 'data:image/png;base64,QUJ=D', 'data:image/pngé;base64,QUJD', 'DATA:image/png;base64,QUJD', 'data:image/png;base64'])
  add({ op: 'ioReadDocument', name: 'a.pen', data: pen([image('a', url)]) })

// imports: no host access, unreadable, nested, cycles, depth, shared, image through an import
const lib = (children: unknown[], extra: Record<string, unknown> = {}) => pen(children, extra)
const libDoc = lib([frame('btn', { reusable: true, fill: '$accent' }), image('pic', 'logo.png')], { variables: { accent: { type: 'color', value: '#ff0000' } } })
const useLib = pen([{ type: 'ref', id: 'u', ref: 'lib:btn' }, { type: 'ref', id: 'u2', ref: 'lib:pic' }, frame('v', { fill: '$lib:accent' }), frame('w', { fill: '$lib:nope' })], { imports: { lib: 'lib.pen' } })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib, imports: {} })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib, imports: { 'lib.pen': null } })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib, imports: { 'lib.pen': { data: '{bad' } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib, imports: { 'lib.pen': { data: libDoc, files: { 'logo.png': b64(PNG) } } } }, { op: 'ioWriteDocument', format: 'pen' })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib, imports: { 'lib.pen': { data: libDoc } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: useLib, imports: { 'lib.pen': { name: 'custom.pen', data: libDoc, files: { 'logo.png': b64(PNG) } } } })
const deep = (name: string, next: string[]) => pen([frame(`${name}-f`, { reusable: true })], { imports: Object.fromEntries(next.map((n, i) => [`i${i}`, `${n}.pen`])) })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { data: deep('a', ['b']), imports: { 'b.pen': { data: deep('b', ['c']), imports: { 'c.pen': { data: deep('c', []) } } } } } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { name: 'a.pen', data: deep('a', ['a']), imports: { 'a.pen': { name: 'a.pen', data: deep('a', ['a']) } } } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { name: 'a.pen', data: deep('a', ['b']), imports: { 'b.pen': { name: 'main.pen', data: deep('b', ['a']), imports: { 'a.pen': { name: 'a.pen', data: deep('a', []) } } } } } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { data: deep('a', ['b']), imports: {} } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { data: deep('a', ['b']), imports: { 'b.pen': null } } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }, { type: 'ref', id: 'u2', ref: 'b:b-f' }], { imports: { a: 'a.pen', b: 'b.pen' } }), imports: { 'a.pen': { data: deep('a', ['c']), imports: { 'c.pen': { data: deep('c', []) } } }, 'b.pen': { data: deep('b', ['c']), imports: { 'c.pen': { data: deep('c', []) } } } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'sub/dir/a.pen' } }), imports: { 'sub/dir/a.pen': { data: deep('a', ['b']), imports: { 'b.pen': { data: deep('b', []) } } } } })
// the same document two ways (alias path, two aliases to one file)
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }, { type: 'ref', id: 'u2', ref: 'z:a-f' }], { imports: { a: 'a.pen', z: './a.pen' } }), imports: { 'a.pen': { data: deep('a', []) }, './a.pen': { data: deep('a', []) } } })
// a long chain, past the depth limit
const chain: Record<string, unknown> = {}
let tail: unknown = { data: deep('n19', []) }
for (let i = 18; i >= 0; i--) tail = { name: `n${i}.pen`, data: deep(`n${i}`, [`n${i + 1}`]), imports: { [`n${i + 1}.pen`]: tail } }
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:n0-f' }], { imports: { a: 'n0.pen' } }), imports: { 'n0.pen': tail, ...chain } })
// imported images in an import's own file table and through nested imports
const imgLib = (name: string) => pen([frame(`${name}-f`, { reusable: true, fill: { type: 'image', url: 'p.png', mode: 'fill' } })])
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:a-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { data: imgLib('a'), files: { 'p.png': b64(PNG) } } } })
add({ op: 'ioReadDocument', name: 'main.pen', data: pen([{ type: 'ref', id: 'u', ref: 'a:b:b-f' }], { imports: { a: 'a.pen' } }), imports: { 'a.pen': { data: pen([], { imports: { b: 'b.pen' } }), imports: { 'b.pen': { data: imgLib('b'), files: { 'p.png': b64(JPEG) } } } } } })

// hand layout cases: auto layout, hugging, fixed text, wrapping text
const lay = (extra: Record<string, unknown>, children: unknown[]) => frame('root', { layout: 'horizontal', gap: 8, padding: 4, ...extra, children })
const txt = (id: string, content: string, extra: Record<string, unknown> = {}) => ({ type: 'text', id, content, fontSize: 14, ...extra })
add({ op: 'ioReadDocument', name: 'l.pen', data: pen([lay({ width: 'fit_content', height: 'fit_content' }, [frame('c1', { width: 30, height: 20 }), txt('t1', 'Hello there')])]) }, { op: 'editorState' })
add({ op: 'ioReadDocument', name: 'l.pen', data: pen([lay({ layout: 'vertical', width: 120 }, [txt('t1', 'one two three four five six seven eight', { textGrowth: 'fixed-width', width: 'fill_container' }), txt('t2', 'x', { textGrowth: 'auto' })])]) }, { op: 'editorState' })
add({ op: 'ioReadDocument', name: 'l.pen', data: pen([frame('o', { layout: 'none', children: [txt('t', 'free', { x: 5, y: 7 })] })]) }, { op: 'editorState' })
add({ op: 'ioReadDocument', name: 'l.pen', data: pen([lay({ width: 200, height: 60, justifyContent: 'center', alignItems: 'center' }, [txt('t', 'mid')])]) }, { op: 'editorState' })

// seeded generator: random small auto-layout trees, with images and imports
const randomTree = (depth: number, n: { v: number }): Record<string, unknown> => {
  const id = `g${n.v++}`
  const roll = rand()
  if (depth === 0 || roll < 0.3) {
    if (rand() < 0.4) return txt(id, pick(['a', 'Hello', 'wrap me please now', '', '日本語']), rand() < 0.5 ? { textGrowth: 'fixed-width', width: pick([40, 80, 'fill_container']) } : {})
    return image(id, pick(['p.png', 'q.png', 'gone.png', dataURL(PNG)]))
  }
  const kids = Array.from({ length: 1 + Math.floor(rand() * 3) }, () => randomTree(depth - 1, n))
  return frame(id, {
    layout: pick(['horizontal', 'vertical', 'none']),
    gap: pick([0, 4, 10]),
    padding: pick([0, 6, [2, 4], [1, 2, 3, 4]]),
    ...(rand() < 0.5 ? { width: 'fit_content' } : { width: pick([60, 160]) }),
    ...(rand() < 0.5 ? { height: 'fit_content' } : { height: pick([40, 90]) }),
    justifyContent: pick(['start', 'center', 'end', 'space_between']),
    alignItems: pick(['start', 'center', 'end']),
    children: kids
  })
}
for (let i = 0; i < 80; i++) {
  const n = { v: 0 }
  const roots = Array.from({ length: 1 + Math.floor(rand() * 2) }, () => randomTree(1 + Math.floor(rand() * 3), n))
  add({ op: 'ioReadDocument', name: 'gen.pen', data: pen(roots), files: { 'p.png': b64(PNG), 'q.png': b64(JPEG) } }, { op: 'editorState' }, writePen)
}

// --- extractExportGraph and extractPageContext (`io/subgraph.ts`) ------------------------------
// Source graphs are built with explicit ids (`createNodeWithId`), so scripts name them.
const SOLID = { type: 'SOLID', color: { r: 0.2, g: 0.4, b: 0.6, a: 1 }, opacity: 1, visible: true }
const imageFill = (hash: string) => ({ ...SOLID, type: 'IMAGE', imageHash: hash, imageScaleMode: 'FILL' })
const collection = (id: string, modes: string[]) => ({
  op: 'addCollection',
  collection: { id, name: id, modes: modes.map((m) => ({ modeId: m, name: m })), defaultModeId: modes[0], variableIds: [] }
})
const variable = (id: string, type: string, collectionId: string, valuesByMode: Record<string, unknown>, extra: Record<string, unknown> = {}) => ({
  op: 'addVariable',
  variable: { id, name: id, type, collectionId, valuesByMode, description: '', hiddenFromPublishing: false, ...extra }
})
const node = (id: string, type: string, parent: string | null, overrides: Record<string, unknown> = {}) => ({
  op: 'createNodeWithId', id, type, parent, overrides
})
const ROOT_ID = '0:1'
const FIG = { rawSize: null, rawTransform: null, rawNodeFields: {}, layout: null, symbolOverrides: [], componentPropAssignments: [], derivedSymbolData: [], derivedSymbolDataLayoutVersion: null, uniformScaleFactor: null }
const tables: Op[] = [
  collection('c1', ['m1', 'm2']),
  collection('c2', ['n1']),
  variable('vc', 'COLOR', 'c1', { m1: { r: 1, g: 0, b: 0, a: 1 }, m2: { aliasId: 'vd' } }),
  variable('vd', 'COLOR', 'c2', { n1: { r: 0, g: 1, b: 0, a: 1 } }),
  variable('vf', 'FLOAT', 'c1', { m1: 10, m2: 20 }),
  variable('vx', 'FLOAT', 'c2', { n1: 3 }, { deleted: true }),
  variable('vo', 'FLOAT', 'nowhere', { n1: 1 }),
  { op: 'ioSetImage', hash: 'h1', bytes: [1, 2, 3] },
  { op: 'ioSetImage', hash: 'h2', bytes: [255, 0, 7] },
  { op: 'ioSetImage', hash: 'unused', bytes: [9] },
  { op: 'ioSetDocumentFields', figKiwiVersion: 70, figSchemaDeflated: [5, 6], documentColorSpace: 'display-p3', documentKind: 'design' }
]
const scene: Op[] = [
  node('p2', 'CANVAS', ROOT_ID, { name: 'P2' }),
  node('f1', 'FRAME', '0:2', { name: 'F1', fills: [imageFill('h1')], variableModes: { c1: 'm2' } }),
  node('r1', 'RECTANGLE', 'f1', { fills: [SOLID] }),
  node('g1', 'GROUP', 'f1'),
  node('t1', 'TEXT', 'g1', { text: 'hi' }),
  node('comp', 'COMPONENT', '0:2', { name: 'Comp' }),
  node('comp-r', 'RECTANGLE', 'comp', { fills: [imageFill('h2')] }),
  node('set', 'COMPONENT_SET', 'p2'),
  node('v-a', 'COMPONENT', 'set'),
  node('v-b', 'COMPONENT', 'set'),
  node('inst', 'INSTANCE', 'p2', { componentId: 'v-a' }),
  node('inst2', 'INSTANCE', 'f1', { componentId: 'inst' }),
  node('inst-gone', 'INSTANCE', 'f1', { componentId: 'missing' }),
  node('cyc-a', 'INSTANCE', 'p2', { componentId: 'cyc-b' }),
  node('cyc-b', 'INSTANCE', 'p2', { componentId: 'cyc-a' }),
  node('conn', 'CONNECTOR', 'p2'),
  node('p3', 'CANVAS', ROOT_ID, { name: 'P3' }),
  node('lone', 'ELLIPSE', 'p3'),
  { op: 'bindVariable', nodeId: 'r1', field: 'fills/0/color', variableId: 'vc' },
  { op: 'bindVariable', nodeId: 'f1', field: 'width', variableId: 'vf' }
]
const styled: Op[] = [
  node('sty', 'RECTANGLE', 'p3', { sharedStyleType: 'FILL', source: { format: null, id: 'S1', orderKey: null, editedFields: [], fig: FIG } }),
  node('sty2', 'RECTANGLE', 'p3', { sharedStyleType: 'TEXT', source: { format: 'fig', id: 'S2', orderKey: null, editedFields: [], fig: FIG } }),
  node('users', 'RECTANGLE', 'p2', { fillStyleId: 'S1' }),
  node('textuser', 'TEXT', 'p2', { textStyleId: 'S2', text: 'x' })
]
const targets: Record<string, unknown>[] = [
  { scope: 'document' },
  { scope: 'page', pageId: 'p2' },
  { scope: 'page', pageId: '0:2' },
  { scope: 'page', pageId: 'p3' },
  { scope: 'page', pageId: 'nope' },
  { scope: 'selection', nodeIds: [] },
  { scope: 'selection', nodeIds: ['r1'] },
  { scope: 'selection', nodeIds: ['inst2'] },
  { scope: 'selection', nodeIds: ['inst2', 't1', 'lone'] },
  { scope: 'selection', nodeIds: ['nope', 'comp'] },
  { scope: 'selection', nodeIds: ['cyc-a'] },
  { scope: 'selection', nodeIds: ['inst-gone'] },
  { scope: 'selection', nodeIds: ['users', 'textuser'] },
  { scope: 'selection', nodeIds: ['p2'] },
  { scope: 'selection', nodeIds: [ROOT_ID] },
  { scope: 'node', nodeId: 'g1' },
  { scope: 'node', nodeId: 'conn' },
  { scope: 'node', nodeId: 'unknown' },
  { scope: 'node', nodeId: 'v-b' },
  { scope: 'galaxy' }
]
for (const target of targets) add(...tables, ...scene, ...styled, { op: 'ioExtractExportGraph', target })
for (const target of [{ scope: 'document' }, { scope: 'node', nodeId: 'inst2' }])
  add(...tables, ...scene, { op: 'ioExtractExportGraph', target }, { op: 'editorState' })
for (const [pageId, nodeIds, extra] of [
  ['p2', ['inst'], {}],
  ['p2', ['inst'], { componentSets: true }],
  ['p2', ['inst'], { shareTables: true }],
  [['p2', 'p3'], ['lone', 'r1'], {}],
  ['p3', [], { shareTables: true }],
  ['0:2', ['inst2'], { componentSets: true, shareTables: true }],
  ['nope', ['nope'], {}]
] as const)
  add(...tables, ...scene, ...styled, { op: 'ioExtractPageContext', pageId, nodeIds, ...extra })
// a document with no fig fields set keeps the defaults (null)
add(...scene, { op: 'ioExtractExportGraph', target: { scope: 'document' } })
add(...scene, { op: 'ioExtractPageContext', pageId: 'p2', nodeIds: ['inst'] })
// argument errors
add({ op: 'ioExtractExportGraph' })
add({ op: 'ioExtractExportGraph', target: 5 })
add({ op: 'ioExtractExportGraph', target: {} })
add({ op: 'ioExtractExportGraph', target: { scope: 3 } })
add({ op: 'ioExtractExportGraph', target: { scope: 'page' } })
add({ op: 'ioExtractExportGraph', target: { scope: 'page', pageId: 4 } })
add({ op: 'ioExtractExportGraph', target: { scope: 'selection' } })
add({ op: 'ioExtractExportGraph', target: { scope: 'selection', nodeIds: [1] } })
add({ op: 'ioExtractExportGraph', target: { scope: 'node' } })
add({ op: 'ioExtractPageContext', nodeIds: [] })
add({ op: 'ioExtractPageContext', pageId: '0:2' })
add({ op: 'ioExtractPageContext', pageId: [1], nodeIds: [] })
add({ op: 'ioExtractPageContext', pageId: '0:2', nodeIds: 'x' })
add({ op: 'ioSetImage', hash: 'h' })
add({ op: 'ioSetImage', hash: 'h', bytes: ['a'] })
add({ op: 'ioSetImage', bytes: [1] })
// seeded: random trees with random bindings, images, instances and styles
for (let i = 0; i < 120; i++) {
  const ops: Op[] = [...tables]
  const pages = ['p2', 'p3']
  ops.push(node('p2', 'CANVAS', ROOT_ID), node('p3', 'CANVAS', ROOT_ID))
  const made: string[] = []
  const components: string[] = []
  const count = 4 + Math.floor(rand() * 12)
  for (let n = 0; n < count; n++) {
    const id = `n${n}`
    const container = [...pages, ...made.filter((m) => m.startsWith('F'))]
    const parent = pick(container)
    const roll = rand()
    if (roll < 0.25) {
      ops.push(node(`F${n}`, pick(['FRAME', 'GROUP']), parent, rand() < 0.4 ? { fills: [imageFill(pick(['h1', 'h2', 'gone']))] } : {}))
      made.push(`F${n}`)
    } else if (roll < 0.4) {
      ops.push(node(`C${n}`, 'COMPONENT', parent))
      components.push(`C${n}`)
      made.push(`C${n}`)
    } else if (roll < 0.6 && (components.length > 0 || made.length > 0)) {
      const target = pick([...components, ...made, 'ghost'])
      ops.push(node(`I${n}`, 'INSTANCE', parent, { componentId: target }))
      made.push(`I${n}`)
      components.push(`I${n}`)
    } else {
      const painted = rand() < 0.5
      ops.push(node(id, pick(['RECTANGLE', 'ELLIPSE', 'TEXT']), parent, painted ? { fills: [SOLID] } : {}))
      made.push(id)
      if (painted && rand() < 0.6) ops.push({ op: 'bindVariable', nodeId: id, field: 'fills/0/color', variableId: pick(['vc', 'vd']) })
    }
  }
  const everything = [...pages, ...made, 'zzz']
  const target = pick<Record<string, unknown>>([
    { scope: 'document' },
    { scope: 'page', pageId: pick(pages) },
    { scope: 'selection', nodeIds: Array.from({ length: Math.floor(rand() * 4) }, () => pick(everything)) },
    { scope: 'node', nodeId: pick(everything) }
  ])
  ops.push({ op: 'ioExtractExportGraph', target })
  if (rand() < 0.5)
    ops.push({ op: 'ioExtractPageContext', pageId: pick(pages), nodeIds: [pick(everything)], componentSets: rand() < 0.5, shareTables: rand() < 0.5 })
  add(...ops)
}

// --- design tokens: decodeVariableToken and the import plan ------------------------------------
const tok = (type: string | undefined, value: unknown, extra: Record<string, unknown> = {}) => ({
  path: ['t'],
  name: 't',
  ...(type === undefined ? {} : { type }),
  value,
  extensions: {},
  ...extra
})
const decodeCases: Array<[Record<string, unknown>, string]> = []
const colors: unknown[] = [
  '#ff0000', '#f00', '#12345678', 'rgb(255 0 0 / 50%)', 'oklch(0.7 0.1 200)', 'hsl(120 50% 50%)', 'red', 'nope', '',
  'color(display-p3 1 0 0)',
  { colorSpace: 'srgb', components: [1, 0.5, 0], alpha: 0.5 },
  { colorSpace: 'srgb', components: [1, 0.5, 0] },
  { colorSpace: 'display-p3', components: [1, 0, 0] },
  { colorSpace: 'hsl', components: [120, 50, 50], alpha: 0.2 },
  { colorSpace: 'oklch', components: [0.7, 0.1, 200] },
  { colorSpace: 'lab', components: [50, 40, 30] },
  { colorSpace: 'srgb', components: ['none', 0, 1] },
  { colorSpace: 'weird', components: [1, 2, 3], hex: '#00ff00' },
  { colorSpace: 'weird', components: [1, 2, 3] },
  { colorSpace: 'srgb', components: [1, 2] },
  { colorSpace: 'toString', components: [1, 2, 3] },
  5, null, [], {}
]
for (const value of colors) for (const profile of ['srgb', 'display-p3']) decodeCases.push([tok('color', value), profile])
const dimensions: unknown[] = [
  { value: 16, unit: 'px' }, { value: 1.5, unit: 'rem' }, { value: 3, unit: 'em' }, '16px', '1.5rem', ' 2rem ', '10', '1e3', 'abc', '', 12, null, { value: 'x', unit: 'px' }, '0.1rem', '12 px'
]
for (const value of dimensions) decodeCases.push([tok('dimension', value), 'srgb'])
const durations: unknown[] = [{ value: 0.2, unit: 's' }, { value: 200, unit: 'ms' }, { value: 1, unit: 'h' }, '200ms', 3, { value: 0.3, unit: 's' }, { value: 1.005, unit: 'ms' }]
for (const value of durations) {
  decodeCases.push([tok('duration', value), 'srgb'])
  for (const unit of ['ms', 's', 'none'])
    decodeCases.push([tok('duration', value, { extensions: { 'dev.pairdraw': { unit } } }), 'srgb'])
}
for (const value of ['bold', 'BOLD', 'Semi-Bold', 'nope', 700, 0, 1, 1000, 1001, 450.5, null, true, 'extra-black'])
  decodeCases.push([tok('fontWeight', value), 'srgb'])
for (const value of ['Inter', ['Inter', 'sans-serif'], '  Roboto  ', ' ', '', [], [' '], 4, null, [4], ['Fira Code']])
  decodeCases.push([tok('fontFamily', value), 'srgb'])
for (const value of [1, 0, -2.5, 1e21, '3', true, null, 0.1])
  decodeCases.push([tok('number', value), 'srgb'], [tok('number', value, { extensions: { 'com.figma.type': 'boolean' } }), 'srgb'])
for (const value of [true, false, 1, 'true', null]) decodeCases.push([tok('boolean', value), 'srgb'])
for (const value of ['hello', '', 5, null, ['a']]) decodeCases.push([tok('string', value), 'srgb'])
for (const type of ['typography', 'shadow', 'border', 'gradient', 'cubicBezier', 'weird', '', 5])
  decodeCases.push([tok(type as string, { fontFamily: 'x' }), 'srgb'])
for (const value of ['{a.b}', '{a}', '{}', '{a.{b}}', '{a.b', 'a.b}', '{ a . b }', '{a..b}', 5]) {
  decodeCases.push([tok(undefined, value), 'srgb'], [tok('color', value), 'srgb'], [tok('weird', value), 'srgb'])
}
decodeCases.push([tok('dimension', '{size.base}', { extensions: { 'com.figma.aliasData': { targetVariableName: 'base', targetVariableSetName: 'Size' } } }), 'srgb'])
decodeCases.push([tok(undefined, '{size.base}', { extensions: { 'com.figma.aliasData': { targetVariableName: 3 } } }), 'srgb'])
decodeCases.push([tok(undefined, '{size.base}', { extensions: { 'com.figma.aliasData': 'x' } }), 'srgb'])
const ownExtensions: unknown[] = [
  { unit: 'rem', scopes: ['WIDTH_HEIGHT', 'GAP'], codeSyntax: { WEB: 'var(--a)', iOS: 'a' }, expression: 'clamp(1rem, 4vw, 2rem)', hiddenFromPublishing: true },
  { unit: 'px' }, { unit: 'none' }, { unit: '%' }, { unit: 'nope' }, { scopes: ['BAD'] }, { scopes: [] }, { codeSyntax: { WEB: 1 } },
  { codeSyntax: { BAD: 'x' } }, { codeSyntax: {} }, { expression: 4 }, { hiddenFromPublishing: 'yes' }, { hiddenFromPublishing: false },
  {}, 'str', null, [], { extra: 1, unit: 'deg' }
]
for (const own of ownExtensions)
  for (const [type, value] of [['dimension', { value: 2, unit: 'rem' }], ['number', 3], ['color', '#fff'], ['fontFamily', 'Inter'], ['fontWeight', 600], ['string', 'x']] as const)
    decodeCases.push([tok(type, value, { description: 'd', extensions: { 'dev.pairdraw': own } }), 'srgb'])
decodeCases.push([tok('color', '#fff', { description: 4 }), 'srgb'])
decodeCases.push([tok('color', '#fff', { extensions: { 'dev.pairdraw': { unit: 'rem' }, 'com.figma.type': 'boolean' } }), 'srgb'])
for (const [token, profile] of decodeCases) add({ op: 'ioDecodeVariableToken', token, profile })
add({ op: 'ioDecodeVariableToken', token: { type: 'color', value: '#fff' }, profile: 'srgb' })
add({ op: 'ioDecodeVariableToken', token: null, profile: 'srgb' })

// import plans: bundles are read from token files, documents are set up with variables to match
const tokenDoc = (tree: Record<string, unknown>): string => JSON.stringify(tree)
const readBundle = (files: Record<string, Record<string, unknown>>) =>
  JSON.parse(JSON.stringify(readDesignTokens(Object.entries(files).map(([path, tree]) => ({ path, text: tokenDoc(tree) })))))
const handBundle = readBundle({
  'core/base.json': {
    color: { $type: 'color', white: { $value: '#ffffff' }, black: { $value: '#000000' }, brand: { $value: { colorSpace: 'display-p3', components: [0.2, 0.4, 0.9] } } },
    size: { $type: 'dimension', base: { $value: { value: 16, unit: 'px' } }, wide: { $value: '2rem' } }
  },
  'brand/light.json': {
    color: { $type: 'color', primary: { $value: '{color.brand}' }, bg: { $value: '{color.white}' }, text: { $value: '#111111' } },
    size: { pad: { $type: 'dimension', $value: '{size.base}' }, gap: { $type: 'dimension', $value: '4px', $extensions: { 'dev.pairdraw': { unit: 'px', scopes: ['GAP'] } } } },
    flag: { $type: 'boolean', $value: true },
    label: { $type: 'string', $value: 'hi' },
    weird: { $type: 'cubicBezier', $value: [0, 0, 1, 1] },
    bad: { $type: 'color', $value: 'not a color' },
    dangling: { $value: '{nope.nothing}' }
  },
  'brand/dark.json': {
    color: { $type: 'color', primary: { $value: '#ff00aa' }, bg: { $value: '{color.black}' }, extra: { $value: '#abcdef' } },
    size: { pad: { $type: 'dimension', $value: '12px' } },
    flag: { $type: 'boolean', $value: false },
    label: { $type: 'number', $value: 4 }
  },
  'motion/tokens.json': {
    time: { $type: 'duration', fast: { $value: { value: 0.1, unit: 's' } }, slow: { $value: { value: 400, unit: 'ms' } } },
    font: { $type: 'fontFamily', body: { $value: ['Inter', 'sans-serif'] } },
    weight: { $type: 'fontWeight', bold: { $value: 'bold' } },
    type: { $type: 'typography', body: { $value: { fontFamily: '{font.body}', fontSize: '16px', lineHeight: 1.5 } } },
    shadow: { $type: 'shadow', card: { $value: { color: '#00000033', offsetX: '0px', offsetY: '2px', blur: '4px', spread: '0px' } } }
  }
})
const docSetup: Op[] = [
  { op: 'ioSetDocumentFields', documentColorSpace: 'display-p3' },
  collection('k1', ['a', 'b']),
  variable('e1', 'COLOR', 'k1', { a: { r: 1, g: 0, b: 0, a: 1 }, b: { r: 0, g: 0, b: 0, a: 1 } }),
  variable('e2', 'FLOAT', 'k1', { a: 12, b: 12 }, { unit: 'px', scopes: ['GAP'] }),
  variable('e3', 'STRING', 'k1', { a: 'x', b: 'y' }, { deleted: true }),
  variable('e4', 'BOOLEAN', 'k1', { a: true, b: false }),
  collection('k2', ['only']),
  variable('e5', 'COLOR', 'k2', { only: { r: 1, g: 1, b: 1, a: 1 } }),
  variable('e6', 'FLOAT', 'k2', { only: 16 }),
  { op: 'addCollection', collection: { id: 'lib', name: 'core', modes: [{ modeId: 'l', name: 'l' }], defaultModeId: 'l', variableIds: [], key: 'abc' } },
  variable('e7', 'FLOAT', 'lib', { l: 16 }),
  { op: 'addCollection', collection: { id: 'gone', name: 'brand', modes: [{ modeId: 'g', name: 'g' }], defaultModeId: 'g', variableIds: [], deleted: true } }
]
// matching names by hand: set the variables' names after creation is not possible, so create them named
const named = (id: string, name: string, type: string, collectionId: string, values: Record<string, unknown>, extra: Record<string, unknown> = {}) => {
  const op = variable(id, type, collectionId, values, extra)
  ;(op.variable as Record<string, unknown>).name = name
  return op
}
const matchingSetup: Op[] = [
  { op: 'ioSetDocumentFields', documentColorSpace: 'srgb' },
  { op: 'addCollection', collection: { id: 'b1', name: 'brand', modes: [{ modeId: 'light', name: 'light' }, { modeId: 'dark', name: 'dark' }], defaultModeId: 'light', variableIds: [] } },
  named('b-primary', 'color/primary', 'COLOR', 'b1', { light: { r: 0.2, g: 0.4, b: 0.9, a: 1 }, dark: { r: 1, g: 0, b: 0.6667, a: 1 } }),
  named('b-bg', 'color/bg', 'COLOR', 'b1', { light: { aliasId: 'x-white' }, dark: { r: 0, g: 0, b: 0, a: 1 } }),
  named('b-pad', 'size/pad', 'FLOAT', 'b1', { light: 16, dark: 12 }, { unit: 'rem', scopes: ['WIDTH_HEIGHT'], expressions: { light: { css: 'var(--x)', resolved: 16 } } }),
  named('b-flag', 'flag', 'STRING', 'b1', { light: 'yes', dark: 'no' }),
  named('b-label', 'label', 'STRING', 'b1', { light: 'hi', dark: '4' }, { codeSyntax: { WEB: 'x' }, hiddenFromPublishing: true }),
  { op: 'addCollection', collection: { id: 'x1', name: 'core', modes: [{ modeId: 'v', name: 'Value' }], defaultModeId: 'v', variableIds: [] } },
  named('x-white', 'color/white', 'COLOR', 'x1', { v: { r: 1, g: 1, b: 1, a: 1 } }),
  named('x-base', 'size/base', 'FLOAT', 'x1', { v: 16 })
]
const planOps = (bundle: unknown, options: unknown): Op[] => [
  { op: 'ioPlanTokenImport', bundle, options },
  { op: 'ioCountTokenImportChanges', bundle, options }
]
for (const setup of [[], docSetup, matchingSetup]) {
  add(...setup, { op: 'ioDefaultTokenImportOptions', bundle: handBundle })
}
const sameModes = (n: number, target: Record<string, unknown>) => Array.from({ length: n }, () => target)
for (const setup of [[], docSetup, matchingSetup]) {
  for (const addMissing of [true, false]) {
    const options = {
      collections: handBundle.collections.map((c: { name: string; modes: unknown[] }) => ({
        target: { kind: 'new', name: c.name },
        modes: c.modes.map((m: unknown, i: number) => ({ kind: 'new', name: `m${i}` }))
      })),
      addMissing,
      styles: true
    }
    add(...setup, ...planOps(handBundle, options))
  }
}
// existing targets, skipped collections and modes, too few or too many choices
const bundleCollections = handBundle.collections as Array<{ name: string; modes: unknown[] }>
const existingChoice = (collectionId: string, modeIds: string[]) => ({
  target: { kind: 'existing', collectionId },
  modes: modeIds.map((modeId) => ({ kind: 'existing', modeId }))
})
const variants: Array<Record<string, unknown>[]> = [
  bundleCollections.map((c, i) => (i === 1 ? existingChoice('b1', ['light', 'dark']) : { target: { kind: 'new', name: c.name }, modes: sameModes(c.modes.length, { kind: 'new', name: 'x' }) })),
  bundleCollections.map((c, i) => (i === 1 ? existingChoice('b1', ['dark', 'light']) : { target: { kind: 'skip' }, modes: [] })),
  bundleCollections.map((c, i) => (i === 1 ? { target: { kind: 'existing', collectionId: 'b1' }, modes: [{ kind: 'skip' }, { kind: 'existing', modeId: 'dark' }] } : { target: { kind: 'new', name: c.name }, modes: [] })),
  bundleCollections.map((c, i) => (i === 1 ? { target: { kind: 'existing', collectionId: 'b1' }, modes: [{ kind: 'new', name: 'extra' }] } : { target: { kind: 'new', name: c.name }, modes: sameModes(c.modes.length, { kind: 'skip' }) })),
  bundleCollections.slice(0, 2).map((c) => ({ target: { kind: 'new', name: `${c.name}!` }, modes: sameModes(c.modes.length, { kind: 'new', name: 'only' }) })),
  bundleCollections.map((c, i) => (i === 1 ? existingChoice('b1', ['light', 'dark']) : existingChoice('x1', ['v', 'v']))),
  bundleCollections.map((c) => existingChoice('nope', ['m'])),
  bundleCollections.map((c, i) => ({ target: { kind: 'existing', collectionId: i === 0 ? 'x1' : 'b1' }, modes: c.modes.map(() => ({ kind: 'existing', modeId: 'v' })) }))
]
for (const choices of variants)
  for (const addMissing of [true, false])
    add(...matchingSetup, ...planOps(handBundle, { collections: choices, addMissing, styles: false }))
// argument errors
add({ op: 'ioPlanTokenImport', options: {} })
add({ op: 'ioPlanTokenImport', bundle: {} })
add({ op: 'ioDefaultTokenImportOptions' })
add({ op: 'ioCountTokenImportChanges', bundle: 5, options: {} })

// seeded: random token files, planned against a document with random variables
const TYPES = ['color', 'dimension', 'number', 'string', 'boolean', 'duration', 'fontWeight', 'fontFamily', 'weird']
const valueFor = (type: string): unknown => {
  switch (type) {
    case 'color': return pick(['#ff0000', '#00ff00', { colorSpace: 'srgb', components: [0.1, 0.2, 0.3] }, 'oops'])
    case 'dimension': return pick(['4px', '1rem', { value: 8, unit: 'px' }, 'wide'])
    case 'number': return pick([1, 2.5, 'x'])
    case 'string': return pick(['a', 'b', 4])
    case 'boolean': return pick([true, false, 1])
    case 'duration': return pick([{ value: 0.5, unit: 's' }, { value: 100, unit: 'ms' }])
    case 'fontWeight': return pick([400, 'bold', 'heavy'])
    case 'fontFamily': return pick(['Inter', ['A', 'B']])
    default: return [1, 2]
  }
}
const GROUPS = ['g1', 'g2']
const LEAVES = ['a', 'b', 'c', 'd', 'e']
for (let i = 0; i < 150; i++) {
  const files: Record<string, Record<string, unknown>> = {}
  const collections = 1 + Math.floor(rand() * 3)
  const paths = GROUPS.flatMap((g) => LEAVES.map((l) => `${g}.${l}`))
  for (let c = 0; c < collections; c++) {
    const modes = 1 + Math.floor(rand() * 3)
    for (let m = 0; m < modes; m++) {
      const tree: Record<string, Record<string, unknown>> = {}
      for (const group of GROUPS) {
        for (const leaf of LEAVES) {
          if (rand() < 0.35) continue
          const target = rand() < 0.2 ? { $value: `{${pick(paths)}}` } : { $type: pick(TYPES), $value: undefined as unknown }
          if ('$type' in target) target.$value = valueFor(target.$type as string)
          if (rand() < 0.1) (target as Record<string, unknown>).$extensions = { 'dev.pairdraw': pick([{ unit: 'rem' }, { scopes: ['GAP'] }, { codeSyntax: { WEB: 'x' } }]) }
          ;(tree[group] ??= {})[leaf] = target
        }
      }
      files[`c${c}/m${m}.json`] = tree
    }
  }
  const bundle = readBundle(files)
  const setup: Op[] = [{ op: 'ioSetDocumentFields', documentColorSpace: pick(['srgb', 'display-p3']) }]
  const exCollections = Math.floor(rand() * 3)
  const modeIds: string[][] = []
  for (let c = 0; c < exCollections; c++) {
    const ms = 1 + Math.floor(rand() * 3)
    const ids = Array.from({ length: ms }, (_, k) => `m${c}${k}`)
    modeIds.push(ids)
    setup.push({ op: 'addCollection', collection: { id: `k${c}`, name: `c${Math.floor(rand() * 3)}`, modes: ids.map((id, k) => ({ modeId: id, name: `m${k}` })), defaultModeId: ids[0], variableIds: [] } })
    for (const group of GROUPS)
      for (const leaf of LEAVES)
        if (rand() < 0.4) {
          const type = pick(['COLOR', 'FLOAT', 'STRING', 'BOOLEAN'])
          const sample: Record<string, unknown> = { COLOR: { r: 0, g: 0, b: 0, a: 1 }, FLOAT: 3, STRING: 's', BOOLEAN: true }
          setup.push(named(`v${c}${group}${leaf}`, `${group}/${leaf}`, type, `k${c}`, Object.fromEntries(ids.map((id) => [id, sample[type]])), rand() < 0.3 ? { unit: 'px' } : {}))
        }
  }
  const options = {
    collections: bundle.collections.map((col: { modes: unknown[]; name: string }) => {
      const roll = rand()
      if (roll < 0.15) return { target: { kind: 'skip' }, modes: [] }
      const exIndex = Math.floor(rand() * Math.max(exCollections, 1))
      const useExisting = roll > 0.5 && exCollections > 0
      return {
        target: useExisting ? { kind: 'existing', collectionId: `k${exIndex}` } : { kind: 'new', name: col.name },
        modes: col.modes.map((_: unknown, k: number) => {
          const r = rand()
          if (r < 0.15) return { kind: 'skip' }
          if (useExisting && r < 0.7) return { kind: 'existing', modeId: modeIds[exIndex][k % modeIds[exIndex].length] }
          return { kind: 'new', name: `n${k}` }
        })
      }
    }),
    addMissing: rand() < 0.7,
    styles: true
  }
  add(...setup, { op: 'ioDefaultTokenImportOptions', bundle }, ...planOps(bundle, options), ...planOps(bundle, { ...options, addMissing: true }))
}

// --- `.pen` read on a new graph (`ioReadPenFresh`): the ids the app's read draws -------------------
// `buildPenGraph` makes its own `SceneGraph`, so the root, the first page and every id the read
// mints come from one counter; the driver's `ioReadDocument` reads onto the editor's graph instead.
for (const fixture of ['pen-variables', 'pen-imports', 'pen-layout-defaults', 'pencil_button', 'pencil_simple']) {
  const data = readFileSync(join(import.meta.dirname, `../../fixtures/${fixture}.pen`), 'utf8')
  add({ op: 'ioReadPenFresh', name: `${fixture}.pen`, data })
  add({ op: 'ioReadPenFresh', name: `${fixture}.pen`, data, files: {}, imports: {} })
}
const penText = (doc: unknown) => JSON.stringify(doc)
add({ op: 'ioReadPenFresh', data: penText({ version: '2.9', children: [] }) })
add({ op: 'ioReadPenFresh', name: 'v.pen', data: penText({ version: '2.9', name: 'Named', variables: { a: { type: 'color', value: '#fff' }, b: { type: 'number', value: 4 } }, children: [{ type: 'frame', id: 'f', width: 20, height: 20, fill: '$a' }, { type: 'frame', id: 'g', width: 5, height: 5, fill: '$missing' }] }) })
add({ op: 'ioReadPenFresh', name: 'i.pen', data: penText({ version: '2.9', imports: { lib: 'lib.pen' }, children: [{ type: 'frame', id: 'f', width: 20, height: 20 }] }), imports: { 'lib.pen': { name: 'lib.pen', data: penText({ version: '2.9', variables: { k: { type: 'color', value: '#000' } }, children: [{ type: 'frame', id: 'c', reusable: true, width: 4, height: 4 }] }) } } })
add({ op: 'ioReadPenFresh', data: '{' })
add({ op: 'ioReadPenFresh' })

lines.push(...figLines)
lines.push(...documentLines)
lines.push(...openLines)
lines.push(...writeLines)
lines.push(...svgLines)
lines.push(...htmlLines)
lines.push(...codeLines)
lines.push(...drawioLines)
lines.push(...drawioWriteLines)
// FIX1: the `file` shape is checked at the seam (ADR-029) before the writer reads it, so a
// missing or wrong `unreadable` is refused with the paths both sides report.
add({ op: 'drawioWrite', file: { pages: [] } })
add({ op: 'drawioWrite', file: { pages: [], unreadable: [1] } })
add({ op: 'drawioWrite', file: { pages: [], unreadable: [] } })
add({ op: 'drawioWrite', file: null })
add({
  op: 'drawioWrite',
  file: {
    pages: [
      {
        id: 'p',
        name: 'Page',
        attributes: {},
        rootId: '0',
        layers: [{ id: '1', name: '', visible: true, locked: false }],
        cells: [
          {
            id: 'c0',
            parent: '1',
            kind: 'ellipse',
            value: '',
            style: { names: [], values: {} },
            geometry: {
              x: 0,
              y: 0,
              width: 1,
              height: 1,
              relative: false,
              points: [],
              sourcePoint: null,
              targetPoint: null,
              offset: null
            },
            visible: true,
            attributes: {},
            source: null,
            target: null
          }
        ]
      }
    ],
    unreadable: []
  }
})
lines.push(...patchLines)


// applyTokenImport: plan the same bundles, then apply the plan to the graph (styles: false).
const applyNew = handBundle.collections.map((c: { name: string; modes: unknown[] }) => ({
  target: { kind: 'new', name: c.name },
  modes: c.modes.map((_: unknown, index: number) => ({ kind: 'new', name: `m${index}` }))
}))
const applyMixed = handBundle.collections.map((c: { name: string; modes: unknown[] }, index: number) =>
  index === 1
    ? { target: { kind: 'existing', collectionId: 'b1' }, modes: [{ kind: 'new', name: 'extra' }] }
    : { target: { kind: 'new', name: c.name }, modes: c.modes.map((_: unknown, i: number) => ({ kind: 'new', name: `m${i}` })) }
)
for (const setup of [[], docSetup, matchingSetup]) {
  for (const addMissing of [true, false]) {
    for (const choices of [applyNew, applyMixed]) {
      add(...setup, {
        op: 'ioApplyTokenImport',
        bundle: handBundle,
        options: { collections: choices, addMissing, styles: false }
      })
    }
  }
}
add(...matchingSetup, { op: 'ioApplyTokenImport', bundle: handBundle, options: {} })
add({ op: 'ioApplyTokenImport', bundle: {}, options: {} })

// designSystemStylesheets and readDesignSystemStylesheet (project.ts)
const folderOf = (files: { path: string; text: string }[], extra: Record<string, unknown> = {}) => ({
  files,
  issues: [],
  ...extra
})
const shadcn = `:root { --background: #fff; --foreground: #111 }
.dark { --background: #000; --foreground: #fff }`
for (const folder of [
  folderOf([]),
  folderOf([{ path: 'app.css', text: shadcn }], { issues: [{ kind: 'unreadable', path: 'x' }] }),
  folderOf([
    { path: 'components.json', text: JSON.stringify({ tailwind: { css: 'styles/app.css' } }) },
    { path: 'styles/app.css', text: shadcn },
    { path: 'styles/other.css', text: ':root { --a: 1px }' },
    { path: 'tailwind.config.ts', text: 'export default {}' }
  ]),
  folderOf([
    { path: 'components.json', text: JSON.stringify({ tailwind: { css: '../outside.css' } }) },
    { path: '../outside.css', text: shadcn }
  ]),
  folderOf([{ path: 'components.json', text: '{ nope' }]),
  folderOf([{ path: 'components.json', text: JSON.stringify({ tailwind: { css: 'missing.css' } }) }]),
  folderOf([{ path: 'components.json', text: JSON.stringify({ tailwind: { config: 'tailwind.config.js' } }) }, { path: 'app.css', text: shadcn }]),
  folderOf([{ path: '/abs/app.css', text: shadcn }]),
  folderOf([{ path: 'tokens/tokens.json', text: '{}' }], { componentsPath: 'src/components' })
])
  add({ op: 'ioDesignSystemStylesheets', folder })
add({ op: 'ioDesignSystemStylesheets', folder: null })
for (const file of [
  { path: 'app.css', text: shadcn },
  { path: 'app.css', text: ':root { --background: #fff }' },
  { path: 'app.css', text: ':root { --a: var(--missing) }' },
  { path: 'app.css', text: '.dark { --a: 1px }' },
  { path: 'app.css', text: shadcn + '\n@media (prefers-color-scheme: dark) { :root { --x: #111 } }' }
]) {
  add({ op: 'ioReadDesignSystemStylesheet', file, issues: [] })
  add({ op: 'ioReadDesignSystemStylesheet', file, issues: [{ kind: 'unreadable', path: 'x' }, { kind: 'unreadable', path: 'x' }] })
}
add({ op: 'ioReadDesignSystemStylesheet', file: null })

// importTokensIntoGraph: the apply cases through the reconciling wrapper, plus bound layers
for (const setup of [[], docSetup, matchingSetup]) {
  for (const addMissing of [true, false]) {
    for (const choices of [applyNew, applyMixed]) {
      add(...setup, {
        op: 'ioImportTokensIntoGraph',
        bundle: handBundle,
        options: { collections: choices, addMissing, styles: false }
      })
    }
  }
}
add({ op: 'ioImportTokensIntoGraph', bundle: {}, options: {} })
const layoutSetup = [
  {
    op: 'addCollection',
    collection: { id: 'c-lay', name: 'Layout', modes: [{ modeId: 'm-pad', name: 'Default' }], defaultModeId: 'm-pad', variableIds: ['v-pad'] }
  },
  {
    op: 'addVariable',
    variable: {
      id: 'v-pad',
      name: 'Space/pad',
      collectionId: 'c-lay',
      type: 'FLOAT',
      valuesByMode: { 'm-pad': 8 },
      description: '',
      hiddenFromPublishing: false,
      unit: 'px',
      codeSyntax: { WEB: 'var(--space-pad)' }
    }
  },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { layoutMode: 'VERTICAL', width: 100, height: 100, paddingLeft: 8 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { width: 10, height: 10 } },
  { op: 'bindVariable', nodeId: '0:3', field: 'paddingLeft', variableId: 'v-pad' }
]
const layoutBundle = {
  collections: [
    {
      name: 'Layout',
      modes: [
        {
          name: 'Default',
          isDefault: true,
          tokens: [{ path: ['Space', 'pad'], name: 'Space/pad', type: 'dimension', value: { value: 24, unit: 'px' }, extensions: {} }]
        }
      ]
    }
  ],
  composites: []
}
for (const padding of [8, 24, 40]) {
  const bundle = structuredClone(layoutBundle)
  const token = (bundle.collections[0]!.modes[0]!.tokens[0] as { value: { value: number } })
  token.value.value = padding
  add(...layoutSetup, {
    op: 'ioImportTokensIntoGraph',
    bundle,
    options: { collections: [{ target: { kind: 'existing', collectionId: 'c-lay' }, modes: [{ kind: 'existing', modeId: 'm-pad' }] }], addMissing: true, styles: false }
  })
}

// importDesignSystemFiles: a folder read, planned and applied with the editor reconcile
const layoutFolder = (css: string) => ({
  files: [{ path: 'app.css', text: css }],
  issues: []
})
for (const css of [
  ':root { --space-pad: 24px }',
  ':root { --background: #fff }\n.dark { --background: #000 }',
  ':root { --space-pad: 1.5rem; --background: #123456 }',
  '@theme { --color-brand: #ff0000; --space-pad: 32px }'
]) {
  add(...layoutSetup, { op: 'ioImportDesignSystemFiles', folder: layoutFolder(css) })
}
add({ op: 'ioImportDesignSystemFiles', folder: { files: [], issues: [], componentsPath: 'src/components' } })
add({ op: 'ioImportDesignSystemFiles', folder: null })
// Deferred fresh reads: the reader runs at the script's end (`deferHtml`/`codeRead`), so the
// ids a later synchronous read draws come first in both languages.
const PEN_EMPTY = '{"version":"1.0","children":[]}'
add(
  { op: 'htmlRead', html: '<div style="width: 10px; height: 10px">x</div>' },
  { op: 'ioReadPenFresh', name: 'x.pen', data: PEN_EMPTY }
)
add(
  { op: 'codeRead', code: 'export default function App(){return <div className="w-4">x</div>}' },
  { op: 'ioReadPenFresh', name: 'x.pen', data: PEN_EMPTY }
)
// A design-system folder imports without an editor (TS's `importDesignSystemFiles` takes the
// graph alone).
add({ op: 'ioImportDesignSystemFiles', folder: layoutFolder(':root { --space-pad: 24px }') })
// A Display P3 document's `.pen` write notes that its colors are written as sRGB hex.
add(
  { op: 'editorCreate' },
  { op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' },
  { op: 'ioWriteDocument', format: 'pen' }
)

lines.push(...vectorizeLines)

// Text and effect styles from token composites (`planStyles`, `applyStyles`, style count).
const styleBundle = {
  collections: [
    {
      name: 'style',
      modes: [
        {
          name: 'base',
          isDefault: true,
          tokens: [
            { path: ['font', 'body'], name: 'font/body', type: 'string', value: 'Inter', extensions: {} },
            { path: ['weight', 'bold'], name: 'weight/bold', type: 'string', value: 'bold', extensions: {} },
            { path: ['size', 'body'], name: 'size/body', type: 'dimension', value: { value: 16, unit: 'px' }, extensions: {} },
            { path: ['lh', 'body'], name: 'lh/body', type: 'number', value: 1.5, extensions: {} },
            { path: ['ls', 'body'], name: 'ls/body', type: 'dimension', value: { value: 0.5, unit: 'px' }, extensions: {} },
            {
              path: ['shadow', 'base'],
              name: 'shadow/base',
              type: 'shadow',
              value: { color: '#00000033', offsetX: '0px', offsetY: '2px', blur: '4px', spread: '0px' },
              extensions: {}
            }
          ]
        }
      ]
    }
  ],
  composites: [
    {
      path: ['type', 'body'],
      name: 'type/body',
      type: 'typography',
      value: {
        fontFamily: '{font.body}',
        fontSize: '{size.body}',
        fontWeight: '{weight.bold}',
        lineHeight: '{lh.body}',
        letterSpacing: '{ls.body}'
      },
      extensions: {}
    },
    {
      path: ['type', 'own'],
      name: 'type/own',
      type: 'typography',
      value: { fontFamily: 'Inter', fontSize: { value: 16, unit: 'px' }, fontWeight: 700, lineHeight: 1.5, letterSpacing: { value: 0, unit: 'px' } },
      extensions: {
        'dev.pairdraw': {
          text: {
            fontFamily: 'Inter',
            fontWeight: 700,
            italic: true,
            fontSize: 16,
            lineHeight: { value: 150, unit: 'PERCENT' },
            letterSpacing: { value: 0, unit: 'PIXELS' },
            textDecoration: 'UNDERLINE',
            textCase: 'UPPER'
          },
          bindings: { fontFamily: '{font.body}' },
          aliasData: { fontFamily: { targetVariableSetName: 'style', targetVariableName: 'font.body' } }
        }
      }
    },
    {
      path: ['type', 'stale'],
      name: 'type/stale',
      type: 'typography',
      value: { fontFamily: 'Roboto', fontSize: 14, fontWeight: 'medium', lineHeight: 24, letterSpacing: 1 },
      extensions: {
        'dev.pairdraw': {
          text: {
            fontFamily: 'Inter',
            fontWeight: 700,
            italic: true,
            fontSize: 16,
            lineHeight: null,
            letterSpacing: { value: 0, unit: 'PIXELS' },
            textDecoration: 'NONE',
            textCase: 'ORIGINAL'
          }
        }
      }
    },
    {
      path: ['shadow', 'own'],
      name: 'shadow/own',
      type: 'shadow',
      value: { color: '#11223344', offsetX: 0, offsetY: 4, blur: 8, spread: 1 },
      extensions: {
        'dev.pairdraw': {
          effects: [
            { type: 'DROP_SHADOW', color: { r: 0.1, g: 0.2, b: 0.3, a: 0.4 }, offset: { x: 0, y: 4 }, radius: 8, spread: 1, visible: true, blendMode: 'NORMAL' }
          ]
        }
      }
    },
    {
      path: ['shadow', 'array'],
      name: 'shadow/array',
      type: 'shadow',
      value: [
        { color: '#000000', offsetX: 0, offsetY: 1, blur: 2, spread: 0, inset: true },
        { color: '#ffffff80', offsetX: 1, offsetY: 2, blur: 3, spread: 4 }
      ],
      extensions: {}
    },
    { path: ['shadow', 'ref'], name: 'shadow/ref', type: 'shadow', value: '{shadow.base}', extensions: {} },
    {
      path: ['shadow', 'stale'],
      name: 'shadow/stale',
      type: 'shadow',
      value: { color: '#ff0000', offsetX: 0, offsetY: 1, blur: 2, spread: 0 },
      extensions: {
        'dev.pairdraw': {
          effects: [
            { type: 'LAYER_BLUR', radius: 5, visible: true },
            { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 9 }, radius: 2, spread: 0, visible: true, blendMode: 'NORMAL' }
          ]
        }
      }
    },
    { path: ['type', 'bad'], name: 'type/bad', type: 'typography', value: 5, extensions: {} },
    {
      path: ['type', 'badExt'],
      name: 'type/badExt',
      type: 'typography',
      value: { fontFamily: 'Inter', fontSize: 12 },
      extensions: { 'dev.pairdraw': { text: { fontFamily: 'Inter' } } }
    }
  ]
}
const styleOptions = {
  collections: [{ target: { kind: 'new', name: 'style' }, modes: [{ kind: 'new', name: 'base' }] }],
  addMissing: true,
  styles: true
}
const styleSource = (id: string) => ({ format: null, id, orderKey: null, editedFields: [], fig: FIG })
const styleSetup = [
  {
    op: 'createNodeWithId',
    id: 'st-existing',
    type: 'TEXT',
    parent: '0:2',
    overrides: {
      name: 'type/body',
      sharedStyleType: 'TEXT',
      internalOnly: true,
      source: styleSource('S1'),
      fontFamily: 'Old',
      fontWeight: 400,
      fontSize: 12,
      lineHeight: null,
      letterSpacing: { unit: 'PIXELS', value: 0 },
      textDecoration: 'NONE',
      textCase: 'ORIGINAL'
    }
  },
  {
    op: 'createNodeWithId',
    id: 'tx-user',
    type: 'TEXT',
    parent: '0:2',
    overrides: {
      text: 'hi',
      fontFamily: 'Old',
      fontWeight: 400,
      fontSize: 12,
      lineHeight: null,
      letterSpacing: { unit: 'PIXELS', value: 0 },
      textDecoration: 'NONE',
      textCase: 'ORIGINAL',
      textStyleId: 'S1'
    }
  },
  {
    op: 'createNodeWithId',
    id: 'ef-existing',
    type: 'RECTANGLE',
    parent: '0:2',
    overrides: { name: 'shadow/own', sharedStyleType: 'EFFECT', internalOnly: true, source: styleSource('S2'), effects: [] }
  },
  {
    op: 'createNodeWithId',
    id: 'ef-user',
    type: 'RECTANGLE',
    parent: '0:2',
    overrides: { effects: [], effectStyleId: 'S2' }
  }
]
add({ op: 'ioPlanTokenImport', bundle: styleBundle, options: styleOptions, styles: true })
add({ op: 'ioCountTokenImportChanges', bundle: styleBundle, options: styleOptions, styles: true })
add(...styleSetup, { op: 'ioApplyTokenImport', bundle: styleBundle, options: styleOptions, styles: true })
add({ op: 'ioImportTokensIntoGraph', bundle: styleBundle, options: styleOptions, styles: true })
add(
  { op: 'ioSetDocumentFields', documentColorSpace: 'display-p3' },
  ...styleSetup,
  { op: 'ioApplyTokenImport', bundle: styleBundle, options: styleOptions, styles: true }
)
add(
  { op: 'createNodeWithId', id: 'web-user', type: 'TEXT', parent: '0:2', overrides: { text: 'x', textStyleId: null } },
  { op: 'ioApplyTokenImport', bundle: styleBundle, options: { ...styleOptions, styles: false }, styles: true }
)


// Malformed PNG with a draw.io tEXt chunk: `readDrawIOBytes` throws the generic Error.
add({ op: 'drawioRead', bytes: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAAAAAAAAAA12lUWHRteGZpbGUAAQAAAHjajVHLDoIwEPyavQNVE44K6MmPqOkKTVpKalX4ewu7CDEh8dCkM7OzTxCF7e/aIIgKRKG0rL20kCVagSghy/r4ImylRSIqe0OlUEUSqgzyA Ixxkx+21+87JqrU2iI8c6FWSvQmFXqZEp93lBTKtxJj234xyDJ8AiD4Va9e7Zjp6JMQZxIfknzZPnIDPqA/WbRdD0cOovBDzGEDTsyDIT2hN5ahYbdCTWdNKjrhlMemJMPwvU37TJe/PCEM1w2OWm/i47kfL0liC/7AQAAAAAAAAAASUVORAAAAAA=" })

writeFileSync(join(import.meta.dirname, '../../../core-editor-e9-rs/inputs.jsonl'), lines.map((script) => JSON.stringify({ fn: 'runEditorE9Script', args: [script] })).join('\n') + '\n')
console.log(`wrote ${lines.length} inputs`)
