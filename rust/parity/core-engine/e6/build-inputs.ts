/**
 * Writes `e6/inputs.jsonl` for the E6 driver (`../e6.ts`): one
 * `{"fn":"runEditorE6Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: the driver's argument errors, then scripts per branch of the text
 *    editing actions (`editor/text.ts`, `editor/text/{session,selection-style,hyperlink,name}.ts`),
 *    text auto-resize (`layout/text-auto-resize.ts`, `layout/text-measurement.ts` estimate path),
 *    path text clearing (`editor/text/path-edit.ts`), character styles (`text/character-style.ts`)
 *    and links (`text/hyperlink.ts`);
 * 2. generated scripts (mulberry32, seed `SEED`): a page of text layers with random text (emoji,
 *    RTL, combining marks, lone surrogates), style runs and sizes, then random E6 operations,
 *    undo and redo.
 *
 * No script sets `derivedLayout` or reads `editorView`. Auto layout parents are plain hugging
 * stacks, clear of the Yoga/taffy list in
 * `rust/research/layout-diffs-e2.md`. The output is a pure function of this file.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/e6/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { prng } from '../../scene-graph/core/generate.ts'

const SEED = 20261216
const GENERATED = 260
const GENERATED_LENGTH = 16

type Op = Record<string, unknown>

const P = '0:2'
const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const fill = (r: number, g: number, b: number): Op => ({
  type: 'SOLID',
  color: { r, g, b, a: 1 },
  opacity: 1,
  visible: true
})
const textNode = (content: string, extra: Op = {}, parent = P): Op =>
  node('TEXT', parent, { text: content, width: 100, height: 20, ...extra })
const END: Op[] = [{ op: 'editingTextId' }, { op: 'editorState' }, { op: 'editorEvents' }]
const T = '0:3'

const RED = fill(1, 0, 0)
const BLUE = fill(0, 0, 1)

/** Style runs over `Hello world` (11 units). */
const RUNS = [
  { start: 0, length: 5, style: { fontWeight: 700, fills: [RED] } },
  { start: 6, length: 5, style: { fontSize: 20, italic: true } }
]

const TEXTS = [
  'Hello',
  '',
  'Hello world',
  'One\ntwo\nthree',
  'Emoji 👩‍👩‍👧 and 🇮🇩 ok',
  'مرحبا بالعالم',
  'שלום עולם',
  'é ä combining',
  'lone \ud800 high and \udc00 low',
  '   ',
  'a much longer line of text that will wrap at a narrow width for sure'
]

const pathData = {
  network: {
    vertices: [
      { x: 0, y: 0 },
      { x: 100, y: 0 }
    ],
    segments: [{ start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
    regions: []
  },
  normalizedSize: { x: 100, y: 1 },
  tValue: 0,
  forward: true
}

const HAND: Op[][] = [
  // A list indented past the driver's limit, read as the limit.
  [{ op: 'editorCreate' }, textNode('a'), { op: 'updateNode', id: T, changes: { textParagraphs: [{ listType: 'ORDERED', indentation: 100001 }] } }, { op: 'textListItems', id: T }],
  // no editor, then argument errors
  [
    { op: 'startTextEditing', id: T },
    { op: 'commitTextEdit' },
    { op: 'editingTextId' },
    { op: 'undoInEdit' },
    { op: 'getTextHyperlink', id: T },
    { op: 'editorUpdateNode', id: T, changes: {} },
    { op: 'editorCreate' },
    { op: 'startTextEditing' },
    { op: 'startTextEditing', id: 4 },
    { op: 'editorUpdateNode', changes: {} },
    { op: 'editorUpdateNode', id: T, changes: 3 },
    { op: 'editorUpdateNode', id: T, changes: { width: 'x' } },
    { op: 'editorUpdateNode', id: T, changes: { nope: 1 } },
    { op: 'editorUpdateNodeWithUndo', id: T, changes: {}, label: 5 },
    { op: 'editorUpdateNodeWithUndo', id: T, changes: [] },
    { op: 'updateTextEditNode', id: T },
    { op: 'updateTextEditNode', id: T, changes: { text: 1 } },
    { op: 'captureInEditSnapshot', cursor: 0, selectionAnchor: null },
    { op: 'captureInEditSnapshot', text: 'a', selectionAnchor: null },
    { op: 'captureInEditSnapshot', text: 'a', cursor: 'x', selectionAnchor: null },
    { op: 'captureInEditSnapshot', text: 'a', cursor: 0 },
    { op: 'captureInEditSnapshot', text: 'a', cursor: 0, selectionAnchor: 'b' },
    { op: 'getTextSelectionStyle' },
    { op: 'isTextStyleMixed', id: T },
    { op: 'isTextStyleMixed', key: 'fills' },
    { op: 'layerChanges', id: T, changes: 'x' },
    { op: 'getTextHyperlink', id: null },
    { op: 'setTextHyperlink', id: T, url: 4 },
    { op: 'setTextHyperlink', id: T },
    { op: 'setTextHyperlink', id: T, url: null, range: [1] },
    { op: 'setTextHyperlink', id: T, url: null, range: 'x' },
    { op: 'setTextHyperlink', id: T, url: null, range: [1, 'a'] },
    { op: 'setTextHyperlink', id: T, url: null, range: [1, 2, 3] },
    { op: 'hyperlinkAtPoint', x: 1 },
    { op: 'hyperlinkAtPoint', y: 1, x: 'a' },
    { op: 'startTextEditing', id: 'missing' },
    { op: 'updateTextEditNode', id: 'missing', changes: { text: 'x' } },
    { op: 'editorUpdateNode', id: 'missing', changes: { text: 'x' } },
    { op: 'editorUpdateNodeWithUndo', id: 'missing', changes: { text: 'x' } },
    { op: 'getTextSelectionStyle', id: 'missing' },
    { op: 'isTextStyleMixed', id: 'missing', key: 'fills' },
    { op: 'layerChanges', id: 'missing', changes: { fontSize: 3 } },
    { op: 'getTextHyperlink', id: 'missing' },
    { op: 'setTextHyperlink', id: 'missing', url: 'a.com' },
    { op: 'hyperlinkAtPoint', x: 1, y: 2 },
    { op: 'undoInEdit' },
    { op: 'redoInEdit' },
    { op: 'clearInEditHistory' },
    ...END
  ]
]

// Text auto-resize through the editor's updateNode, per mode and change.
for (const textAutoResize of ['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE']) {
  for (const content of TEXTS) {
    HAND.push([
      { op: 'editorCreate' },
      textNode('Hi', { textAutoResize }),
      { op: 'editorUpdateNode', id: T, changes: { text: content } },
      { op: 'editorUpdateNode', id: T, changes: { fontSize: 24 } },
      { op: 'editorUpdateNode', id: T, changes: { width: 30 } },
      { op: 'editorUpdateNode', id: T, changes: { name: 'renamed' } },
      { op: 'editorUpdateNode', id: T, changes: { lineHeight: { value: 150, unit: 'PERCENT' } } },
      { op: 'editorUpdateNode', id: T, changes: { lineHeight: { value: 31, unit: 'PIXELS' } } },
      { op: 'editorUpdateNode', id: T, changes: { maxWidth: 40, minWidth: 60 } },
      { op: 'editorUpdateNode', id: T, changes: { maxWidth: null } },
      { op: 'editorUpdateNode', id: T, changes: { textCase: 'UPPER', textAutoResize } },
      { op: 'getNode', id: T },
      ...END
    ])
  }
}
// Font size fallbacks, line heights, width limits.
HAND.push([
  { op: 'editorCreate' },
  textNode('abc', { textAutoResize: 'WIDTH_AND_HEIGHT', fontSize: 0 }),
  textNode('abcdefghij', { textAutoResize: 'WIDTH_AND_HEIGHT', maxWidth: 30 }),
  textNode('abc', { textAutoResize: 'WIDTH_AND_HEIGHT', maxWidth: 300, minWidth: 10 }),
  textNode('abc', { textAutoResize: 'HEIGHT', width: 0 }),
  textNode('abc', { textAutoResize: 'NONE', lineHeight: { value: 0, unit: 'PIXELS' } }),
  textNode('', { textAutoResize: 'NONE', lineHeight: null }),
  { op: 'editorUpdateNode', id: '0:3', changes: { text: 'abcd' } },
  { op: 'editorUpdateNode', id: '0:3', changes: { fontSize: { $num: 'NaN' } } },
  { op: 'editorUpdateNode', id: '0:3', changes: { fontSize: -10 } },
  { op: 'editorUpdateNode', id: '0:4', changes: { text: 'abcdefghijk' } },
  { op: 'editorUpdateNode', id: '0:4', changes: { maxWidth: 5 } },
  { op: 'editorUpdateNode', id: '0:5', changes: { text: 'abcdefghijk' } },
  { op: 'editorUpdateNode', id: '0:5', changes: { minWidth: 500 } },
  { op: 'editorUpdateNode', id: '0:6', changes: { text: 'abcdefghijk' } },
  { op: 'editorUpdateNode', id: '0:7', changes: { text: 'x' } },
  { op: 'editorUpdateNode', id: '0:8', changes: { text: 'y', fontSize: 0.5 } },
  { op: 'editorUpdateNode', id: '0:8', changes: { textAutoResize: 'HEIGHT', width: { $num: '-0' } } },
  { op: 'editorUpdateNode', id: '0:8', changes: { textAutoResize: 'HEIGHT', width: 1e-9 } },
  { op: 'editorUpdateNode', id: '0:8', changes: { styleRuns: RUNS } },
  { op: 'editorUpdateNode', id: '0:8', changes: { textParagraphs: [] } },
  { op: 'editorUpdateNode', id: '0:8', changes: { visible: false } },
  { op: 'editorUpdateNode', id: '0:8', changes: { textDirection: 'RTL' } },
  { op: 'getAllNodes' },
  ...END
])
// Shared styles and named faces the edit leaves; groups and auto layout around the text.
HAND.push([
  { op: 'editorCreate' },
  textNode('Styled', { textStyleId: 'S:1', fillStyleId: 'S:2', fontStyle: 'Bold', textAutoResize: 'WIDTH_AND_HEIGHT' }),
  { op: 'editorUpdateNode', id: T, changes: { fontSize: 30 } },
  { op: 'editorUpdateNode', id: T, changes: { fills: [BLUE] } },
  { op: 'editorUpdateNode', id: T, changes: { fontWeight: 300 } },
  { op: 'getNode', id: T },
  textNode('Face', { fontStyle: 'Light', fontWeight: 300 }),
  { op: 'editorUpdateNode', id: '0:4', changes: { fontWeight: 300 } },
  { op: 'editorUpdateNode', id: '0:4', changes: { italic: true, fontStyle: 'Light Italic' } },
  { op: 'editorUpdateNode', id: '0:4', changes: { italic: { $undefined: true } } },
  { op: 'getNode', id: '0:4' },
  ...END
])
HAND.push([
  { op: 'editorCreate' },
  node('FRAME', P, { x: 0, y: 0, width: 300, height: 300 }),
  node('GROUP', '0:3', { x: 10, y: 10, width: 50, height: 20 }),
  textNode('Grouped', { x: 10, y: 10, textAutoResize: 'WIDTH_AND_HEIGHT' }, '0:4'),
  node('RECTANGLE', '0:4', { x: 10, y: 40, width: 10, height: 10 }),
  { op: 'editorUpdateNode', id: '0:5', changes: { text: 'Grouped and longer' } },
  { op: 'editorUpdateNode', id: '0:5', changes: { visible: false } },
  { op: 'editorUpdateNode', id: '0:5', changes: { visible: true } },
  { op: 'editorUpdateNodeWithUndo', id: '0:5', changes: { text: 'Grouped, undoable and long' } },
  { op: 'editorUpdateNodeWithUndo', id: '0:5', changes: { visible: false }, label: 'Hide' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'redoAction' },
  { op: 'getAllNodes' },
  ...END
])
HAND.push([
  { op: 'editorCreate' },
  node('FRAME', P, {
    x: 0,
    y: 0,
    width: 100,
    height: 50,
    layoutMode: 'HORIZONTAL',
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG',
    itemSpacing: 4
  }),
  textNode('Auto', { textAutoResize: 'WIDTH_AND_HEIGHT' }, T),
  node('RECTANGLE', T, { width: 10, height: 10 }),
  { op: 'editorUpdateNode', id: '0:4', changes: { text: 'Automatic layout' } },
  { op: 'editorUpdateNodeWithUndo', id: '0:4', changes: { fontSize: 30 } },
  { op: 'editorUpdateNodeWithUndo', id: T, changes: { primaryAxisSizing: 'FIXED' } },
  { op: 'editorUpdateNodeWithUndo', id: T, changes: { itemSpacing: 10, counterAxisSizing: 'FIXED' } },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'startTextEditing', id: '0:4' },
  { op: 'updateTextEditNode', id: '0:4', changes: { text: 'A' } },
  { op: 'updateTextEditNode', id: '0:4', changes: { text: 'A' } },
  { op: 'updateTextEditNode', id: '0:4', changes: { text: 'Typing grows the hug frame', width: 7 } },
  { op: 'commitTextEdit' },
  { op: 'getAllNodes' },
  ...END
])
// Path text: blank text clears the baked glyphs; text on a path skips auto-resize and editing.
HAND.push([
  { op: 'editorCreate' },
  textNode('Path', { textPathBox: { x: 0, y: 0, width: 100, height: 10 }, textAutoResize: 'HEIGHT' }),
  textNode('On path', { textPathData: pathData, textAutoResize: 'WIDTH_AND_HEIGHT' }),
  { op: 'editorUpdateNode', id: '0:3', changes: { text: '  \n ' } },
  { op: 'editorUpdateNode', id: '0:3', changes: { name: 'x', fontSize: 12 } },
  { op: 'editorUpdateNode', id: '0:3', changes: { text: 'back' } },
  { op: 'editorUpdateNodeWithUndo', id: '0:3', changes: { textAlignHorizontal: 'CENTER' } },
  { op: 'editorUpdateNode', id: '0:4', changes: { text: '' } },
  { op: 'editorUpdateNode', id: '0:4', changes: { text: 'More on path' } },
  { op: 'updateTextEditNode', id: '0:3', changes: { text: '\t' } },
  { op: 'startTextEditing', id: '0:4' },
  { op: 'editingTextId' },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'getAllNodes' },
  ...END
])
// The in-edit history.
HAND.push([
  { op: 'editorCreate' },
  textNode('Edit me', { textAutoResize: 'WIDTH_AND_HEIGHT', styleRuns: [{ start: 0, length: 4, style: { fontSize: 30 } }] }),
  textNode('Other'),
  node('RECTANGLE', P, { width: 5, height: 5 }),
  { op: 'captureInEditSnapshot', text: 'no session', cursor: 0, selectionAnchor: null },
  { op: 'undoInEdit' },
  { op: 'startTextEditing', id: '0:5' },
  { op: 'editingTextId' },
  { op: 'startTextEditing', id: T },
  { op: 'editingTextId' },
  { op: 'captureInEditSnapshot', text: 'ignored', cursor: 3, selectionAnchor: null },
  { op: 'updateTextEditNode', id: T, changes: { text: 'Edit me more' } },
  { op: 'captureInEditSnapshot', text: 'x', cursor: 99, selectionAnchor: 2 },
  { op: 'updateTextEditNode', id: T, changes: { text: 'Edit', styleRuns: [], textParagraphs: [] } },
  { op: 'captureInEditSnapshot', text: 'x', cursor: 4, selectionAnchor: { $num: '-0' } },
  { op: 'undoInEdit' },
  { op: 'getNode', id: T },
  { op: 'undoInEdit' },
  { op: 'getNode', id: T },
  { op: 'undoInEdit' },
  { op: 'redoInEdit' },
  { op: 'redoInEdit' },
  { op: 'redoInEdit' },
  { op: 'undoInEdit' },
  { op: 'captureInEditSnapshot', text: 'branch', cursor: 1, selectionAnchor: null },
  { op: 'redoInEdit' },
  { op: 'undoInEdit' },
  { op: 'getNode', id: T },
  { op: 'deleteNode', id: T },
  { op: 'undoInEdit' },
  { op: 'redoInEdit' },
  { op: 'captureInEditSnapshot', text: 'gone', cursor: 0, selectionAnchor: null },
  { op: 'clearInEditHistory' },
  { op: 'redoInEdit' },
  { op: 'commitTextEdit' },
  { op: 'commitTextEdit' },
  { op: 'startTextEditing', id: '0:4' },
  { op: 'captureInEditSnapshot', text: 'o', cursor: 0, selectionAnchor: null },
  { op: 'startTextEditing', id: '0:4' },
  { op: 'undoInEdit' },
  { op: 'captureInEditSnapshot', text: 'o', cursor: 0, selectionAnchor: null },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'getAllNodes' },
  ...END
])
// More than 200 in-edit snapshots: the oldest go.
{
  const ops: Op[] = [
    { op: 'editorCreate' },
    textNode('0', { textAutoResize: 'WIDTH_AND_HEIGHT' }),
    { op: 'startTextEditing', id: T }
  ]
  for (let i = 1; i <= 205; i++) {
    ops.push({ op: 'updateTextEditNode', id: T, changes: { text: 'x'.repeat(i % 37) } })
    ops.push({ op: 'captureInEditSnapshot', text: '', cursor: i, selectionAnchor: null })
  }
  for (let i = 0; i < 203; i++) ops.push({ op: 'undoInEdit' })
  ops.push({ op: 'getNode', id: T })
  for (let i = 0; i < 3; i++) ops.push({ op: 'redoInEdit' })
  ops.push({ op: 'getNode', id: T }, ...END)
  HAND.push(ops)
}
// Read-only refuses the edits and allows the reads.
HAND.push([
  { op: 'editorCreate' },
  textNode('Hello world', { styleRuns: RUNS }),
  { op: 'setReadOnly', readOnly: true },
  { op: 'startTextEditing', id: T },
  { op: 'commitTextEdit' },
  { op: 'updateTextEditNode', id: T, changes: { text: 'x' } },
  { op: 'captureInEditSnapshot', text: 'x', cursor: 0, selectionAnchor: null },
  { op: 'undoInEdit' },
  { op: 'redoInEdit' },
  { op: 'clearInEditHistory' },
  { op: 'editorUpdateNode', id: T, changes: { text: 'x' } },
  { op: 'editorUpdateNodeWithUndo', id: T, changes: { text: 'x' } },
  { op: 'getTextSelectionStyle', id: T },
  { op: 'isTextStyleMixed', id: T, key: 'fontSize' },
  { op: 'layerChanges', id: T, changes: { fontSize: 3 } },
  { op: 'getTextHyperlink', id: T },
  { op: 'setTextHyperlink', id: T, url: 'example.com' },
  { op: 'hyperlinkAtPoint', x: 1, y: 1 },
  { op: 'setReadOnly', readOnly: false },
  { op: 'setTextHyperlink', id: T, url: 'example.com' },
  ...END
])
// Character styles: what the panel shows, which keys are mixed, and layer-wide changes.
const STYLE_KEYS = [
  'fontFamily',
  'fontWeight',
  'italic',
  'fontStyle',
  'fontSize',
  'letterSpacing',
  'lineHeight',
  'fills',
  'textDecoration',
  'textCase',
  'fontFeatures',
  'opticalSizeFromFontSize',
  'name',
  'nope'
]
const RUN_SETS: unknown[] = [
  [],
  RUNS,
  [{ start: 0, length: 11, style: { fontSize: 20 } }],
  [{ start: 0, length: 3, style: { fontSize: 12 } }],
  [
    { start: 2, length: 3, style: { letterSpacing: { value: 2, unit: 'PIXELS' }, textDecoration: 'UNDERLINE' } },
    { start: 5, length: 6, style: { lineHeight: { value: 120, unit: 'PERCENT' }, fontFamily: 'Roboto' } }
  ],
  [{ start: 4, length: 2, style: { fontStyle: 'Bold Italic', hyperlink: { type: 'URL', value: 'https://a.b' } } }],
  [{ start: 0, length: 20, style: { fills: [BLUE], fillStyleId: 'S:9', textStyleId: 'S:8' } }],
  [{ start: 0, length: 11, style: { boundVariables: { fontSize: 'V:1' }, fontSize: 18 } }]
]
for (const runs of RUN_SETS) {
  const ops: Op[] = [
    { op: 'editorCreate' },
    textNode('Hello world', { styleRuns: runs, textStyleId: 'S:1', fontStyle: 'Regular' }),
    node('RECTANGLE', P, { width: 5, height: 5 }),
    textNode('', { styleRuns: runs }),
    { op: 'getTextSelectionStyle', id: T },
    { op: 'getTextSelectionStyle', id: '0:4' },
    { op: 'getTextSelectionStyle', id: '0:5' }
  ]
  for (const key of STYLE_KEYS) ops.push({ op: 'isTextStyleMixed', id: T, key })
  ops.push(
    { op: 'isTextStyleMixed', id: '0:4', key: 'fills' },
    { op: 'isTextStyleMixed', id: '0:5', key: 'fontSize' },
    { op: 'layerChanges', id: T, changes: { fontSize: 15 } },
    { op: 'layerChanges', id: T, changes: { name: 'n', fills: [RED], fontWeight: 400 } },
    { op: 'layerChanges', id: T, changes: { italic: false, textDecoration: 'NONE', letterSpacing: { value: 0, unit: 'PERCENT' } } },
    { op: 'layerChanges', id: T, changes: { fontFamily: 'Roboto' } },
    { op: 'layerChanges', id: T, changes: { fontStyle: 'Bold', name: 'x' } },
    { op: 'layerChanges', id: T, changes: { name: 'only' } },
    { op: 'layerChanges', id: T, changes: {} },
    { op: 'layerChanges', id: '0:4', changes: { fontSize: 15 } },
    { op: 'layerChanges', id: '0:5', changes: { fontSize: 15 } },
    { op: 'startTextEditing', id: T },
    { op: 'layerChanges', id: T, changes: { fontSize: 15 } },
    { op: 'getTextSelectionStyle', id: T },
    { op: 'isTextStyleMixed', id: T, key: 'fontSize' },
    { op: 'commitTextEdit' },
    ...END
  )
  HAND.push(ops)
}
// Links: addresses as typed, ranges, removal, mixed, and the undo steps.
const URLS: (string | null)[] = [
  'example.com',
  'https://example.com/a?b=1#c',
  'HTTP://Example.COM',
  '//cdn.example.com/x',
  'mailto:someone@example.com',
  'someone@example.com',
  'mailto:',
  'http://',
  'https://',
  'javascript:alert(1)',
  'ftp://example.com',
  'localhost:3000',
  'example.com:8080/path',
  'tel:+123',
  '  padded.com  ',
  'has space.com',
  '',
  '   ',
  'http://[::1]/',
  'http://exa mple.com',
  'https://例え.jp',
  'a@b',
  'data:text/plain,hi',
  'http://%zz',
  null
]
for (const url of URLS) {
  HAND.push([
    { op: 'editorCreate' },
    textNode('Hello world', { styleRuns: RUNS }),
    { op: 'setTextHyperlink', id: T, url },
    { op: 'getTextHyperlink', id: T },
    { op: 'getNode', id: T },
    ...END
  ])
}
HAND.push([
  { op: 'editorCreate' },
  textNode('Hello world', { styleRuns: RUNS, textAutoResize: 'WIDTH_AND_HEIGHT' }),
  node('RECTANGLE', P, { width: 5, height: 5 }),
  { op: 'getTextHyperlink', id: '0:4' },
  { op: 'setTextHyperlink', id: '0:4', url: 'a.com' },
  { op: 'getTextHyperlink', id: T },
  { op: 'setTextHyperlink', id: T, url: 'a.com', range: [0, 5] },
  { op: 'getTextHyperlink', id: T },
  { op: 'setTextHyperlink', id: T, url: 'b.com', range: [3, 8] },
  { op: 'getTextHyperlink', id: T },
  { op: 'setTextHyperlink', id: T, url: 'b.com', range: [5, 5] },
  { op: 'setTextHyperlink', id: T, url: 'b.com', range: [6, 2] },
  { op: 'setTextHyperlink', id: T, url: 'c.com', range: [-5, 3] },
  { op: 'setTextHyperlink', id: T, url: 'c.com', range: [9, 400] },
  { op: 'setTextHyperlink', id: T, url: 'd.com', range: [1.5, 2.5] },
  { op: 'getNode', id: T },
  { op: 'setTextHyperlink', id: T, url: null, range: [0, 4] },
  { op: 'setTextHyperlink', id: T, url: null },
  { op: 'getTextHyperlink', id: T },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'getTextHyperlink', id: T },
  { op: 'redoAction' },
  { op: 'startTextEditing', id: T },
  { op: 'setTextHyperlink', id: T, url: 'e.com', range: [0, 2] },
  { op: 'commitTextEdit' },
  { op: 'hyperlinkAtPoint', x: 5, y: 5 },
  { op: 'getAllNodes' },
  ...END
])
HAND.push([
  { op: 'editorCreate' },
  textNode('', { styleRuns: [] }),
  { op: 'setTextHyperlink', id: T, url: 'a.com' },
  { op: 'getTextHyperlink', id: T },
  textNode('ab\ncd\n', {
    styleRuns: [{ start: 0, length: 6, style: { hyperlink: { value: 'x', type: 'NODE' }, textDecoration: 'STRIKETHROUGH' } }]
  }),
  { op: 'getTextHyperlink', id: '0:4' },
  { op: 'setTextHyperlink', id: '0:4', url: 'a.com', range: [1, 4] },
  { op: 'getTextHyperlink', id: '0:4' },
  { op: 'setTextHyperlink', id: '0:4', url: 'a.com', range: [0, 6] },
  { op: 'getTextHyperlink', id: '0:4' },
  { op: 'getNode', id: '0:4' },
  textNode('Styled link', { textStyleId: 'S:1', styleRuns: [{ start: 0, length: 3, style: { textStyleId: 'S:2' } }] }),
  { op: 'setTextHyperlink', id: '0:5', url: 'a.com', range: [1, 8] },
  { op: 'getNode', id: '0:5' },
  ...END
])

// The text engine's own functions on a text layer.
const ENGINE_PATCHES: unknown[] = [
  {},
  { fontSize: 22 },
  { fills: [BLUE] },
  { textDecoration: 'UNDERLINE', hyperlink: { type: 'URL', value: 'https://p.q' } },
  { fontWeight: 800, fontStyle: null },
  { textStyleId: 'S:7' },
  { fontSize: { $undefined: true } },
  { hyperlink: null },
  { boundVariables: { fontSize: 'V:2' }, variableBindingScales: { fontSize: 2, lineHeight: 3 } }
]
for (const runs of RUN_SETS) {
  const ops: Op[] = [
    { op: 'editorCreate' },
    textNode('Hello\nworld', { styleRuns: runs, textStyleId: 'S:1', fillStyleId: 'S:2', fontStyle: 'Regular' }),
    { op: 'characterStyles', id: T, start: 0, end: 11 },
    { op: 'characterStyles', id: T, start: 4, end: 7 },
    { op: 'characterStyles', id: T, start: 3, end: 3 },
    { op: 'mixedTextStyleKeys', id: T },
    { op: 'mixedTextStyleKeys', id: T, start: 0, end: 5 },
    { op: 'mixedTextStyleKeys', id: T, start: 6, end: 6 },
    { op: 'mixedTextStyleKeys', id: T, start: 2.5, end: 8.5 },
    { op: 'hyperlinkSpans', id: T },
    { op: 'hyperlinkSpanAt', id: T, index: 4 },
    { op: 'hyperlinkSpanAt', id: T, index: 6 },
    { op: 'hyperlinkInRange', id: T, start: 4, end: 6 },
    { op: 'hyperlinkInRange', id: T, start: 0, end: 11 },
    { op: 'textStyleChanges', id: T, changes: { fontSize: 15 } },
    { op: 'textStyleChanges', id: T, changes: { fills: [RED], textStyleId: null } },
    { op: 'textStyleChanges', id: T, changes: { italic: true, fontWeight: 400 } },
    { op: 'textStyleChanges', id: T, changes: { fillStyleId: 'S:3', letterSpacing: { value: 1, unit: 'PIXELS' } } }
  ]
  for (const patch of ENGINE_PATCHES) {
    ops.push({ op: 'styleRunsWithPatch', id: T, start: 2, end: 8, patch })
    ops.push({ op: 'styleRunsWithPatch', id: T, start: 0, end: 11, patch })
  }
  for (const link of [null, { type: 'URL', value: 'https://l.m' }, { type: 'NODE', value: '0:3' }]) {
    for (const [start, end] of [[0, 4], [3, 9], [-2, 50], [7, 7], [1.5, 5]]) {
      ops.push({ op: 'styleRunsWithHyperlink', id: T, start, end, link, underline: true })
      ops.push({ op: 'styleRunsWithHyperlink', id: T, start, end, link })
    }
  }
  ops.push(...END)
  HAND.push(ops)
}
HAND.push([
  { op: 'characterStyles', id: T, start: 0, end: 1 },
  { op: 'editorCreate' },
  textNode('abc'),
  { op: 'characterStyles', id: 'missing', start: 0, end: 1 },
  { op: 'characterStyles', start: 0, end: 1 },
  { op: 'characterStyles', id: T, start: 2, end: 1 },
  { op: 'characterStyles', id: T, start: 0.5, end: 1 },
  { op: 'characterStyles', id: T, start: 0, end: 4 },
  { op: 'characterStyles', id: T, start: -1, end: 1 },
  { op: 'characterStyles', id: T, start: 'a', end: 1 },
  { op: 'mixedTextStyleKeys', id: T, start: null },
  { op: 'textStyleChanges', id: T, changes: { name: 'x' } },
  { op: 'textStyleChanges', id: T, changes: { fontSize: 'x' } },
  { op: 'styleRunsWithPatch', id: T, start: 2, end: 1, patch: {} },
  { op: 'styleRunsWithPatch', id: T, start: 0, end: 9, patch: {} },
  { op: 'styleRunsWithPatch', id: T, start: 0, end: 1, patch: { fontSize: 'x' } },
  { op: 'styleRunsWithPatch', id: T, start: 0, end: 1, patch: 4 },
  { op: 'styleRunsWithPatch', id: T, start: 0, end: 1, patch: { nope: 1 } },
  { op: 'styleRunsWithPatch', id: T, start: 0, end: 1, patch: null },
  { op: 'styleRunsWithHyperlink', id: T, start: 0, end: 1, link: { type: 'X', value: 'a' } },
  { op: 'styleRunsWithHyperlink', id: T, start: 0, end: 1, link: 'a' },
  { op: 'styleRunsWithHyperlink', id: T, start: { $num: 'NaN' }, end: 1, link: null },
  { op: 'hyperlinkSpanAt', id: T },
  { op: 'hyperlinkInRange', id: T, start: 1 },
  ...END
])

// List numbering (scene-graph text/lists.ts) on a text's paragraphs.
const para = (listType: string, indentation: unknown): Op => ({ listType, indentation })
const LIST_TEXTS = ['a\nb\nc\nd\ne\nf', 'one\n\nthree\n😀\nمرحبا\n\ud83d', 'x', '']
const LIST_SETS: unknown[][] = [
  [],
  [para('NONE', 0), para('NONE', 3)],
  [para('ORDERED', 1), para('ORDERED', 1), para('ORDERED', 2), para('ORDERED', 2), para('ORDERED', 1), para('ORDERED', 3)],
  [para('UNORDERED', 1), para('ORDERED', 1), para('ORDERED', 1), para('NONE', 1), para('ORDERED', 1)],
  [para('ORDERED', 2), para('ORDERED', 1), para('ORDERED', 3), para('UNORDERED', 3), para('ORDERED', 3)],
  [para('ORDERED', 0), para('ORDERED', -4), para('ORDERED', 5), para('ORDERED', 6), para('ORDERED', 7)],
  [para('ORDERED', 1.5), para('ORDERED', 1), para('ORDERED', 2.5)],
  [para('ORDERED', 2), para('ORDERED', 1.5)],
  [para('ORDERED', 2.5), para('NONE', 0), para('ORDERED', 2.5), para('ORDERED', 3), para('ORDERED', 2.5)],
  [para('ORDERED', { $num: 'NaN' })],
  [para('NONE', { $num: 'NaN' }), para('ORDERED', 1)],
  [para('ORDERED', 50000), para('ORDERED', 3), para('ORDERED', 50000)],
  [para('ORDERED', 100000)],
  [para('ORDERED', 100001)],
  [para('NONE', 1e300), para('UNORDERED', { $num: 'Infinity' })],
  [para('ORDERED', 1), para('ORDERED', 1), para('ORDERED', 1), para('ORDERED', 1), para('ORDERED', 1), para('ORDERED', 1), para('ORDERED', 1)]
]
for (const content of LIST_TEXTS) {
  const ops: Op[] = [{ op: 'editorCreate' }, textNode(content)]
  for (const textParagraphs of LIST_SETS) {
    ops.push(
      { op: 'updateNode', id: T, changes: { textParagraphs } },
      { op: 'textListItems', id: T }
    )
  }
  ops.push(...END)
  HAND.push(ops)
}
for (const textParagraphs of LIST_SETS) {
  HAND.push([{ op: 'editorCreate' }, textNode('a\nb\nc'), { op: 'updateNode', id: T, changes: { textParagraphs } }, { op: 'textListItems', id: T }, ...END])
}
{
  const many = 'x\n'.repeat(29) + 'x'
  const ordered = Array.from({ length: 30 }, (_, i) => para('ORDERED', i < 2 ? 1 : i % 2 === 0 ? 2 : 3))
  const deep = Array.from({ length: 30 }, () => para('ORDERED', 2))
  const top = Array.from({ length: 30 }, () => para('ORDERED', 1))
  HAND.push([
    { op: 'editorCreate' },
    textNode(many),
    { op: 'updateNode', id: T, changes: { textParagraphs: ordered } },
    { op: 'textListItems', id: T },
    { op: 'updateNode', id: T, changes: { textParagraphs: deep } },
    { op: 'textListItems', id: T },
    { op: 'updateNode', id: T, changes: { textParagraphs: top } },
    { op: 'textListItems', id: T },
    ...END
  ])
}
HAND.push([{ op: 'editorCreate' }, textNode('a\nb'), { op: 'updateNode', id: T, changes: { textParagraphs: { $undefined: true } } }, { op: 'textListItems', id: T }, ...END])
HAND.push([{ op: 'editorCreate' }, textNode('a\nb'), { op: 'updateNode', id: T, changes: { text: { $undefined: true }, textParagraphs: [para('NONE', 1)] } }, { op: 'textListItems', id: T }, { op: 'updateNode', id: T, changes: { textParagraphs: [para('ORDERED', 1)] } }, { op: 'textListItems', id: T }, ...END])
HAND.push([{ op: 'editorCreate' }, { op: 'textListItems', id: '0:9' }, { op: 'textListItems' }, ...END])
{
  const ops: Op[] = [{ op: 'editorCreate' }]
  const ordinals: unknown[] = [0, 1, 2, 9, 26, 27, 28, 52, 53, 702, 703, 1994, 3999, 4000, 99999, 100000, -1, -26, 0.5, 1.5, 26.5, 27.25, { $num: 'NaN' }, { $num: '-Infinity' }, { $num: '-0' }, 1e-7, -1e21]
  for (const ordinal of ordinals) {
    for (const format of ['DECIMAL', 'LOWER_ALPHA', 'LOWER_ROMAN', 'lower_roman', '']) ops.push({ op: 'formatListNumber', ordinal, format })
  }
  HAND.push(ops)
}
HAND.push([{ op: 'formatListNumber', ordinal: 100001, format: 'DECIMAL' }])
HAND.push([{ op: 'formatListNumber', ordinal: { $num: 'Infinity' }, format: 'LOWER_ROMAN' }])
HAND.push([{ op: 'formatListNumber', ordinal: '1', format: 'DECIMAL' }])
HAND.push([{ op: 'formatListNumber', ordinal: 1 }])

// Font bookkeeping (text/requirements/collect.ts).
const FACE_NODES: Op[] = [
  {},
  { fontFamily: '', fontWeight: 0 },
  { fontFamily: 'Roboto', fontWeight: 650, italic: true },
  { fontWeight: { $num: 'NaN' }, fontStyle: 'Semi Bold' },
  { fontWeight: 600, fontStyle: 'SemiBold' },
  { fontWeight: 700, fontStyle: 'Condensed Bold' },
  { fontWeight: 400, italic: true, fontStyle: 'Italic' },
  { fontWeight: 400, fontStyle: '' },
  { fontWeight: -50, fontStyle: 'Retina' },
  { fontWeight: 1e9, fontStyle: 'BOLD  ITALIC', italic: true },
  { fontFamily: 'a\u0000b', fontStyle: 'x\u0000y' },
  { fontFamily: '\ud83d', fontStyle: '\udc00Book' }
]
const FACE_RUNS: unknown[][] = [
  [],
  [{ start: 0, length: 2, style: { fontWeight: 700 } }, { start: 2, length: 1, style: { fontWeight: 700 } }],
  [{ start: 0, length: 1, style: { fontFamily: 'Roboto' } }, { start: 1, length: 1, style: { italic: true, fontStyle: 'Light Italic' } }],
  [{ start: 0, length: 1, style: { fontStyle: null } }, { start: 1, length: 1, style: { fontFamily: 'Inter', fontWeight: 0 } }],
  [{ start: 0, length: 1, style: { fontFamily: 'a', fontStyle: 'b\u0000Regular' } }, { start: 1, length: 1, style: { fontFamily: 'a\u0000b', fontWeight: 400 } }],
  [{ start: 0, length: 3, style: { fontWeight: 450, fontStyle: 'Book' } }, { start: 0, length: 1, style: { fontFamily: 'Mono', fontStyle: 'Medium' } }]
]
for (const extra of FACE_NODES) {
  const ops: Op[] = [{ op: 'editorCreate' }]
  FACE_RUNS.forEach((styleRuns, i) => {
    ops.push(textNode('abc', { ...extra, styleRuns }), { op: 'collectNodeFontFaces', id: `0:${3 + i}` })
  })
  ops.push(
    { op: 'createNode', type: 'FRAME', parent: P, overrides: { width: 10, height: 10 } },
    { op: 'createNode', type: 'TEXT', parent: '0:9', overrides: { text: 'in', fontFamily: 'Nested', ...extra } },
    { op: 'collectNodeFontFaces', id: '0:9' },
    { op: 'collectGraphFontKeys', ids: [P] },
    { op: 'collectGraphFontKeys', ids: ['0:9', '0:4', '0:3', 'nope', '0:4'] },
    { op: 'collectGraphFontKeys', ids: [] },
    { op: 'collectGraphFontKeys' },
    ...END
  )
  HAND.push(ops)
}
HAND.push([{ op: 'editorCreate' }, { op: 'collectGraphFontKeys', ids: 'x' }, ...END])
HAND.push([{ op: 'editorCreate' }, { op: 'collectGraphFontKeys', ids: [1] }, ...END])
HAND.push([{ op: 'editorCreate' }, { op: 'collectNodeFontFaces', id: 'nope' }, ...END])

// --- generated ------------------------------------------------------------------------------

const GEN_TEXTS = [...TEXTS, '😀😀', '\ud83d', 'x‍y', 'ab', 'Ünïcödé', 'a\nb']
const GEN_STYLES: Op[] = [
  { fontSize: 18 },
  { fontWeight: 700 },
  { italic: true },
  { fills: [RED] },
  { fills: [BLUE], fillStyleId: 'S:3' },
  { textDecoration: 'UNDERLINE' },
  { letterSpacing: { value: 5, unit: 'PERCENT' } },
  { fontFamily: 'Roboto', fontStyle: 'Medium' },
  { hyperlink: { type: 'URL', value: 'https://x.y' } },
  { textCase: 'LOWER' },
  { lineHeight: { value: 20, unit: 'PIXELS' } },
  { textStyleId: 'S:4' }
]
const MODES = ['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE']

function generated(index: number): Op[] {
  const rand = prng(SEED + index)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(rand() * list.length)]
  const int = (n: number) => Math.floor(rand() * n)
  const runsFor = (length: number): Op[] => {
    const runs: Op[] = []
    let at = 0
    while (at < length && rand() < 0.7) {
      const start = at + int(3)
      const len = 1 + int(5)
      runs.push({ start, length: len, style: { ...pick(GEN_STYLES), ...(rand() < 0.3 ? pick(GEN_STYLES) : {}) } })
      at = start + len
    }
    return runs
  }
  const ops: Op[] = [{ op: 'editorCreate' }]
  const ids: string[] = []
  const count = 2 + int(3)
  for (let i = 0; i < count; i++) {
    const content = pick(GEN_TEXTS)
    const extra: Op = {
      textAutoResize: pick(MODES),
      width: 20 + int(200),
      fontSize: pick([8, 12, 14, 16, 0, 33.5]),
      styleRuns: runsFor(content.length),
      ...(rand() < 0.3 ? { textStyleId: 'S:1' } : {}),
      ...(rand() < 0.2 ? { maxWidth: 40 + int(80) } : {}),
      ...(rand() < 0.2 ? { lineHeight: { value: 10 + int(40), unit: pick(['PIXELS', 'PERCENT']) } } : {})
    }
    ops.push(textNode(content, extra))
    ids.push(`0:${3 + i}`)
  }
  ids.push('0:99')
  for (let step = 0; step < GENERATED_LENGTH; step++) {
    const id = pick(ids)
    switch (int(18)) {
      case 0:
        ops.push({ op: 'editorUpdateNode', id, changes: { text: pick(GEN_TEXTS) } })
        break
      case 1:
        ops.push({ op: 'editorUpdateNodeWithUndo', id, changes: pick<Op>([{ fontSize: 10 + int(30) }, { textAutoResize: pick(MODES) }, { width: int(150) }, { text: pick(GEN_TEXTS) }]) })
        break
      case 2:
        ops.push({ op: 'startTextEditing', id })
        break
      case 3:
        ops.push({ op: 'commitTextEdit' })
        break
      case 4:
        ops.push({ op: 'updateTextEditNode', id, changes: { text: pick(GEN_TEXTS) } })
        break
      case 5:
        ops.push({ op: 'captureInEditSnapshot', text: 'g', cursor: int(9), selectionAnchor: rand() < 0.5 ? null : int(4) })
        break
      case 6:
        ops.push({ op: pick(['undoInEdit', 'redoInEdit', 'clearInEditHistory']) })
        break
      case 7:
        ops.push({ op: 'getTextSelectionStyle', id })
        break
      case 8:
        ops.push({ op: 'isTextStyleMixed', id, key: pick(STYLE_KEYS) })
        break
      case 9:
        ops.push({ op: 'layerChanges', id, changes: pick<Op>([{ fontSize: 9 }, { fills: [RED] }, { fontWeight: 500, name: 'n' }, { fontFamily: 'Inter' }, { textCase: 'TITLE' }]) })
        break
      case 10:
        ops.push({ op: 'getTextHyperlink', id })
        break
      case 11: {
        const from = int(8)
        ops.push({
          op: 'setTextHyperlink',
          id,
          url: pick([null, 'a.com', 'https://b.org/x', 'mail@x.io', 'javascript:x']),
          ...(rand() < 0.6 ? { range: [from, from + int(8)] } : {})
        })
        break
      }
      case 12:
        ops.push({ op: pick(['undoAction', 'redoAction']) })
        break
      case 13:
        ops.push({ op: 'editingTextId' })
        break
      case 14: {
        const textParagraphs = Array.from({ length: int(6) }, () =>
          para(pick(['NONE', 'ORDERED', 'UNORDERED', 'ORDERED']), pick([0, 1, 1, 2, 3, 4, 1.5]))
        )
        ops.push({ op: 'updateNode', id, changes: { textParagraphs } }, { op: 'textListItems', id })
        break
      }
      case 15: {
        const start = int(6)
        ops.push({ op: 'styleRunsWithPatch', id, start, end: start + int(4), patch: pick(GEN_STYLES) })
        break
      }
      case 16: {
        const start = int(6)
        ops.push(pick<Op>([
          { op: 'characterStyles', id, start, end: start + int(4) },
          { op: 'mixedTextStyleKeys', id, start, end: start + int(6) },
          { op: 'hyperlinkSpans', id },
          { op: 'collectNodeFontFaces', id },
          { op: 'collectGraphFontKeys', ids: [P, id] },
          { op: 'styleRunsWithHyperlink', id, start, end: start + int(6), link: rand() < 0.5 ? null : { type: 'URL', value: 'https://g.h' }, underline: rand() < 0.5 }
        ]))
        break
      }
      default:
        ops.push({ op: 'getNode', id })
    }
  }
  ops.push({ op: 'getAllNodes' }, ...END)
  return ops
}

// --- Lane W: the editor's updateNode and updateNodeWithUndo on every layer (nodes.ts:86-:170) --
// Instance overrides (:94-:98, :140-:141), stroke lines (strokes.ts:63), leaving a shared style
// (shared-styles.ts), a visibility a boolean property drives (:113-:118), claiming a slot (:136,
// :163), layer modes that reconcile variable layouts with bound fonts (:69-:70), and
// `setReadOnly(true)` ending a text edit (create.ts:346).
const W_GET = (...ids: string[]): Op[] => ids.map((id) => ({ op: 'editorGetNode', id }))
const W_PROPS = [{ id: 'p1', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }]
/** `0:3` component (`0:4` driven by `p1`, `0:5` plain), instance `0:6` (`0:7`, `0:8`). */
const W_CARD: Op[] = [
  { op: 'editorCreate' },
  node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 60, componentPropertyDefinitions: W_PROPS }),
  node('RECTANGLE', '0:3', { x: 5, y: 5, width: 20, height: 10, componentPropertyReferences: [{ propertyId: 'p1', field: 'VISIBLE' }] }),
  node('RECTANGLE', '0:3', { x: 40, y: 5, width: 20, height: 10 }),
  { op: 'createInstance', componentId: '0:3', parent: P }
]
const W_STROKE = { type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true, weight: 4, align: 'INSIDE', cap: 'ROUND', join: 'BEVEL', dashPattern: [2, 2] }
const W_HAND: Op[][] = [
  // An edit inside an instance records an override; the same value again records none.
  [
    ...W_CARD,
    { op: 'editorUpdateNode', id: '0:8', changes: { opacity: 0.5 } },
    { op: 'editorUpdateNode', id: '0:7', changes: { opacity: 1 } },
    { op: 'editorUpdateNode', id: '0:8', changes: { name: 'Renamed', x: 50 } },
    ...W_GET('0:6', '0:8'),
    { op: 'editorUpdateNodeWithUndo', id: '0:7', changes: { fills: [RED], x: 3 }, label: 'Edit' },
    ...W_GET('0:6', '0:7'),
    { op: 'undoAction' },
    ...W_GET('0:6', '0:7'),
    { op: 'redoAction' },
    ...W_GET('0:6', '0:7'),
    { op: 'editorUpdateNodeWithUndo', id: '0:6', changes: { opacity: 0.25 } },
    { op: 'undoAction' },
    ...W_GET('0:6'),
    ...END
  ],
  // A visibility the boolean property drives sets the property too, in one step.
  [
    ...W_CARD,
    { op: 'editorUpdateNodeWithUndo', id: '0:7', changes: { visible: false } },
    ...W_GET('0:6', '0:7'),
    { op: 'undoAction' },
    ...W_GET('0:6', '0:7'),
    { op: 'redoAction' },
    ...W_GET('0:6', '0:7'),
    { op: 'editorUpdateNodeWithUndo', id: '0:4', changes: { visible: false }, label: 'Hide' },
    ...W_GET('0:3', '0:4', '0:7'),
    { op: 'editorUpdateNode', id: '0:8', changes: { visible: false } },
    ...W_GET('0:6', '0:8'),
    ...END
  ],
  // Strokes: new strokes rewrite the line fields; the line fields alone pass as given.
  [
    { op: 'editorCreate' },
    node('RECTANGLE', P, { x: 0, y: 0, width: 40, height: 40 }),
    { op: 'editorUpdateNode', id: T, changes: { strokes: [W_STROKE] } },
    ...W_GET(T),
    { op: 'editorUpdateNodeWithUndo', id: T, changes: { strokes: [{ ...W_STROKE, weight: 1, align: 'CENTER', dashPattern: [] }], strokeWeight: 9 } },
    ...W_GET(T),
    { op: 'undoAction' },
    ...W_GET(T),
    { op: 'editorUpdateNode', id: T, changes: { strokeWeight: 2, dashPattern: [1] } },
    { op: 'editorUpdateNode', id: T, changes: { strokes: [] } },
    ...W_GET(T),
    ...END
  ],
  // A stroke edit inside an instance overrides only the line fields it changes.
  [
    ...W_CARD,
    { op: 'updateNode', id: '0:5', changes: { strokes: [W_STROKE], strokeWeight: 4 } },
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'editorUpdateNode', id: '0:8', changes: { strokes: [{ ...W_STROKE, weight: 2 }] } },
    ...W_GET('0:6', '0:8'),
    ...END
  ],
  // Leaving a shared style: a styled fill and a named face.
  [
    { op: 'editorCreate' },
    node('RECTANGLE', P, { x: 0, y: 0, width: 40, height: 40, fillStyleId: 'S:fill', strokeStyleId: 'S:stroke', effectStyleId: 'S:fx' }),
    textNode('Styled', { textStyleId: 'S:text', fontStyle: 'Semibold', fontWeight: 600 }),
    { op: 'editorUpdateNodeWithUndo', id: T, changes: { fills: [BLUE] } },
    { op: 'editorUpdateNode', id: T, changes: { effects: [] } },
    ...W_GET(T),
    { op: 'undoAction' },
    ...W_GET(T),
    { op: 'editorUpdateNode', id: '0:4', changes: { fontWeight: 700 } },
    ...W_GET('0:4'),
    { op: 'editorUpdateNodeWithUndo', id: '0:4', changes: { fontSize: 30 } },
    ...W_GET('0:4'),
    { op: 'undoAction' },
    ...W_GET('0:4'),
    ...END
  ],
  // Claiming a slot: an edit inside an instance's slot claims it, and undo releases it.
  [
    { op: 'editorCreate' },
    node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 60 }),
    node('FRAME', '0:3', { x: 0, y: 0, width: 80, height: 40 }),
    node('RECTANGLE', '0:4', { x: 2, y: 2, width: 10, height: 10 }),
    { op: 'createSlotProperty', id: '0:4', propertyId: 'slot1' },
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'editorGetChildren', id: '0:6' },
    { op: 'editorGetChildren', id: '0:7' },
    { op: 'editorUpdateNodeWithUndo', id: '0:8', changes: { x: 20 } },
    ...W_GET('0:6', '0:7', '0:8'),
    { op: 'undoAction' },
    ...W_GET('0:6', '0:7', '0:8'),
    { op: 'redoAction' },
    ...W_GET('0:6', '0:8'),
    { op: 'editorUpdateNode', id: '0:8', changes: { y: 9 } },
    ...W_GET('0:6', '0:8'),
    ...END
  ],
  // Layer modes reconcile the variable layouts below the layer; a bound font family loads
  // after the command returns.
  [
    { op: 'editorCreate' },
    { op: 'addCollection', collection: { id: 'c1', name: 'Theme', modes: [{ modeId: 'm1', name: 'A' }, { modeId: 'm2', name: 'B' }], defaultModeId: 'm1', variableIds: [] } },
    { op: 'addVariable', variable: { id: 'v1', name: 'size', type: 'FLOAT', collectionId: 'c1', valuesByMode: { m1: 10, m2: 30 }, description: '', hiddenFromPublishing: false } },
    { op: 'addVariable', variable: { id: 'v2', name: 'family', type: 'STRING', collectionId: 'c1', valuesByMode: { m1: 'Inter', m2: 'Roboto' }, description: '', hiddenFromPublishing: false } },
    node('FRAME', P, { x: 0, y: 0, width: 200, height: 100 }),
    node('RECTANGLE', '0:3', { x: 0, y: 0, width: 10, height: 10 }),
    textNode('Bound', {}, '0:3'),
    { op: 'bindVariable', nodeId: '0:4', field: 'width', variableId: 'v1' },
    { op: 'bindVariable', nodeId: '0:5', field: 'fontFamily', variableId: 'v2' },
    { op: 'editorUpdateNode', id: '0:3', changes: { variableModes: { c1: 'm2' } } },
    ...W_GET('0:3', '0:4', '0:5'),
    { op: 'editorUpdateNodeWithUndo', id: '0:3', changes: { variableModes: { c1: 'm1' } } },
    ...W_GET('0:4', '0:5'),
    { op: 'undoAction' },
    ...W_GET('0:4', '0:5'),
    { op: 'redoAction' },
    ...W_GET('0:4', '0:5'),
    { op: 'editorUpdateNode', id: '0:4', changes: { variableModes: {} } },
    ...END
  ],
  // Going read-only commits the text being edited; going back does not start it again.
  [
    { op: 'editorCreate' },
    textNode('Hello'),
    { op: 'startTextEditing', id: T },
    { op: 'editingTextId' },
    { op: 'setReadOnly', readOnly: true },
    { op: 'editingTextId' },
    { op: 'undoInEdit' },
    { op: 'setReadOnly', readOnly: false },
    { op: 'editingTextId' },
    { op: 'startTextEditing', id: T },
    { op: 'setReadOnly', readOnly: false, comments: true },
    { op: 'editingTextId' },
    { op: 'setReadOnly', readOnly: true, comments: true },
    { op: 'editingTextId' },
    ...END
  ]
]
HAND.push(...W_HAND)

/**
 * Range styles (`text/style-runs.ts`) and the text editor's ⌘B, ⌘I and ⌘U
 * (`canvas/text-edit/formatting.ts`), appended after the generated scripts so earlier lines keep
 * their place.
 */
const RANGE_STYLE: Op[][] = []
{
  const HW = 'Hello world'
  const layers: Op[] = [
    textNode(HW),
    textNode(HW, { styleRuns: RUNS }),
    textNode(HW, { fontWeight: 700 }),
    textNode(HW, { italic: true, textDecoration: 'UNDERLINE' }),
    textNode(HW, {
      fontWeight: 700,
      styleRuns: [{ start: 2, length: 4, style: { fontWeight: 400, italic: true } }]
    }),
    textNode(HW, { textDecoration: 'STRIKETHROUGH', styleRuns: [{ start: 0, length: 3, style: { textDecoration: 'UNDERLINE' } }] }),
    textNode('Emoji 👩‍👩‍👧 ok'),
    textNode(''),
    // Runs past the end and empty styles.
    textNode('abc', {
      styleRuns: [
        { start: 0, length: 9, style: { fontSize: 30 } },
        { start: 1, length: 1, style: {} }
      ]
    })
  ]
  const ranges: [number, number][] = [
    [0, 5],
    [0, 11],
    [3, 8],
    [6, 11],
    [4, 4],
    [5, 2],
    [0, 3],
    [10, 11]
  ]
  const ids = layers.map((_, i) => `0:${i + 3}`)
  for (let li = 0; li < layers.length; li++) {
    const id = ids[li]
    const ops: Op[] = [{ op: 'editorCreate' }]
    for (let i = 0; i <= li; i++) ops.push(layers[i])
    for (const [start, end] of ranges) {
      ops.push({ op: 'toggleBoldInRange', id, start, end })
      ops.push({ op: 'toggleItalicInRange', id, start, end })
      ops.push({ op: 'toggleUnderlineInRange', id, start, end })
      ops.push({ op: 'applyStyleToRange', id, start, end, patch: { fontSize: 24, fills: [BLUE] } })
      ops.push({ op: 'applyStyleToRange', id, start, end, patch: { fontWeight: 400 } })
      ops.push({ op: 'removeStyleFromRange', id, start, end, keys: ['fontWeight', 'italic'] })
      ops.push({ op: 'removeStyleFromRange', id, start, end, keys: ['fills', 'fontSize', 'nope'] })
    }
    // ⌘B, ⌘I, ⌘U on a range and on the whole layer, repeated, with undo and redo.
    for (const range of [[0, 5], [3, 8], [0, 11], undefined, [6, 11], [2, 2]] as const) {
      for (const format of ['bold', 'italic', 'underline']) {
        ops.push(range === undefined ? { op: 'formatText', id, format } : { op: 'formatText', id, format, range })
        ops.push({ op: 'getNode', id })
      }
    }
    ops.push({ op: 'undoAction' }, { op: 'undoAction' }, { op: 'getNode', id }, { op: 'redoAction' }, { op: 'getNode', id })
    RANGE_STYLE.push([...ops, ...END])
  }
  // Argument errors, a missing layer and a read-only document.
  RANGE_STYLE.push([
    { op: 'editorCreate' },
    textNode(HW),
    { op: 'toggleBoldInRange', id: T, start: -1, end: 2 },
    { op: 'toggleBoldInRange', id: T, start: 0, end: 12 },
    { op: 'toggleBoldInRange', id: T, start: 0.5, end: 2 },
    { op: 'toggleBoldInRange', id: T, start: 0 },
    { op: 'toggleBoldInRange', id: '9:9', start: 0, end: 1 },
    { op: 'applyStyleToRange', id: T, start: 0, end: 2, patch: { fontWeight: 'bold' } },
    { op: 'applyStyleToRange', id: T, start: 0, end: 2 },
    { op: 'removeStyleFromRange', id: T, start: 0, end: 2, keys: 'fontWeight' },
    { op: 'formatText', id: T, format: 'strike' },
    { op: 'formatText', id: T, format: 'bold', range: [0] },
    { op: 'formatText', id: T, format: 'bold', range: [0, 12] },
    { op: 'formatText', id: T, format: 'bold', range: [0.5, 2] },
    { op: 'formatText', id: T, format: 'bold', range: 'all' },
    { op: 'formatText', id: '9:9', format: 'bold' },
    { op: 'formatText', format: 'bold' },
    { op: 'setReadOnly', readOnly: true },
    { op: 'formatText', id: T, format: 'bold', range: [0, 2] },
    { op: 'formatText', id: T, format: 'italic' },
    { op: 'getNode', id: T },
    ...END
  ])
}

/**
 * Typing over style runs (`runsAfterTyping` and its parts, `text/style-runs.ts`), appended after
 * the range styles so earlier lines keep their place.
 */
const TYPING: Op[][] = []
{
  const HW = 'Hello world'
  const BOLD = { fontWeight: 700 }
  const layers: Op[] = [
    textNode(HW),
    textNode(HW, { styleRuns: RUNS }),
    textNode(HW, { styleRuns: [{ start: 3, length: 4, style: BOLD }] }),
    textNode(HW, {
      styleRuns: [
        { start: 0, length: 3, style: BOLD },
        { start: 3, length: 3, style: BOLD },
        { start: 6, length: 2, style: {} },
        { start: 8, length: 3, style: { italic: true, fontWeight: 700 } }
      ]
    }),
    // Overlapping runs, a run past the end, and runs out of order.
    textNode(HW, {
      styleRuns: [
        { start: 6, length: 9, style: { fontSize: 30 } },
        { start: 0, length: 4, style: BOLD },
        { start: 2, length: 4, style: { italic: true } }
      ]
    }),
    textNode('Emoji 👩‍👩‍👧 ok', { styleRuns: [{ start: 6, length: 8, style: BOLD }] }),
    textNode(''),
    textNode('a', { styleRuns: [{ start: 0, length: 1, style: BOLD }] })
  ]
  const positions = [0, 1, 3, 5, 6, 7, 10, 11]
  for (let li = 0; li < layers.length; li++) {
    const id = `0:${li + 3}`
    const ops: Op[] = [{ op: 'editorCreate' }]
    for (let i = 0; i <= li; i++) ops.push(layers[i])
    for (const at of positions) {
      for (const useStyle of ['BEFORE', 'AFTER']) ops.push({ op: 'insertedStyleAt', id, start: at, useStyle })
      for (const length of [0, 1, 3]) {
        ops.push({ op: 'insertRunsWithStyle', id, pos: at, length, style: BOLD })
        ops.push({ op: 'insertRunsWithStyle', id, pos: at, length, style: {} })
        ops.push({ op: 'adjustRunsForDelete', id, start: at, length })
      }
      for (const end of [at, at + 1, at + 4, 11])
        for (const typedLength of [0, 1, 2]) ops.push({ op: 'runsAfterTyping', id, start: at, end, typedLength })
    }
    ops.push({ op: 'adjustRunsForDelete', id, start: 0, length: 1000000 })
    TYPING.push([...ops, ...END])
  }
  TYPING.push([
    { op: 'editorCreate' },
    textNode(HW),
    { op: 'insertedStyleAt', id: T, start: 0, useStyle: 'after' },
    { op: 'insertedStyleAt', id: T, start: 12, useStyle: 'AFTER' },
    { op: 'insertRunsWithStyle', id: T, pos: 1, length: -1, style: {} },
    { op: 'insertRunsWithStyle', id: T, pos: 1, length: 1, style: { fontWeight: 'bold' } },
    { op: 'adjustRunsForDelete', id: T, start: 1.5, length: 1 },
    { op: 'adjustRunsForDelete', id: T, start: 1, length: 1000001 },
    { op: 'runsAfterTyping', id: T, start: 0, end: 2 },
    { op: 'runsAfterTyping', id: '9:9', start: 0, end: 2, typedLength: 1 },
    ...END
  ])
}

const lines: string[] = []
for (const ops of HAND) lines.push(JSON.stringify({ fn: 'runEditorE6Script', args: [JSON.stringify(ops)] }))
for (let i = 0; i < GENERATED; i++)
  lines.push(JSON.stringify({ fn: 'runEditorE6Script', args: [JSON.stringify(generated(i))] }))
for (const ops of RANGE_STYLE)
  lines.push(JSON.stringify({ fn: 'runEditorE6Script', args: [JSON.stringify(ops)] }))
for (const ops of TYPING)
  lines.push(JSON.stringify({ fn: 'runEditorE6Script', args: [JSON.stringify(ops)] }))
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
