/**
 * Writes the recording inputs of `dom-css-html-rs` (`rust/parity/dom-css/html-export.ts`) as JSON
 * lines on stdout: hand-written documents per branch, then documents built by the real projector
 * (`sceneNodesToDesignDocument`) over small scene graphs. Both are reduced to the fields
 * `serializeHTML` reads.
 *
 *     bun rust/parity/dom-css/html-export/build-inputs.ts > rust/parity/dom-css/html-export/inputs.jsonl
 */
import { sceneNodesToDesignDocument } from '../../../../packages/dom-css/src/export/projection.ts'
import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'

const rows: string[] = []
const row = (document: unknown, options?: unknown) =>
  rows.push(
    JSON.stringify({
      fn: 'runHtmlExportScript',
      args: [JSON.stringify(options === undefined ? { document } : { document, options })]
    })
  )

const text = (value: string) => ({ type: 'text', text: value })
const element = (
  tagName: string,
  children: unknown[] = [],
  attrs: Record<string, string> = {},
  inlineStyle?: Record<string, string>,
  shader?: unknown
) => ({
  type: 'element',
  tagName,
  attrs,
  children,
  ...(inlineStyle === undefined ? {} : { inlineStyle }),
  ...(shader === undefined ? {} : { shader })
})
const document = (children: unknown[], tokens?: unknown) => ({
  type: 'document',
  children,
  ...(tokens === undefined ? {} : { tokens })
})

// ---- hand cases: every branch of html.ts ----------------------------------------------------
row(document([]))
row(document([text('hello <&> there')]))
row(document([text('a\u00a0b')]))
row(document([element('div')]))
row(document([element('div', [], { id: 'x', class: 'a b' }, { width: '16px', height: '37px' })]))
row(document([element('div', [], {}, { width: '16px', height: '37px' })]), { style: 'tailwind' })
row(
  document([element('div', [], { style: 'width: 4px', class: 'mine' }, { width: '16px', 'background-color': '#ff0000' })]),
  { style: 'tailwind' }
)
row(document([element('div', [], { class: 'a' }, { width: '16px' })], { themeVariables: ['--color-mint-500'] }), {
  style: 'tailwind'
})
row(document([element('div', [], { class: 'a' }, { 'background-color': 'var(--color-mint-500)' })], { themeVariables: ['--color-mint-500'] }), {
  style: 'tailwind'
})
row(document([element('div', [], { class: 'a' }, { 'background-color': 'var(--color-mint-500)' })], { themeVariables: ['--color-mint-500'] }), {
  style: 'tailwind',
  themeVariables: ['--color-other-500']
})
row(document([element('div', [], { class: 'a' }, { width: '4px' })], { themeVariables: ['--color-mint-500'] }), {
  style: 'tailwind',
  themeVariables: []
})
// A renamed tokens key is never read when the options carry the list (the getter is lazy), and
// without the options it is the getter's own error.
row(document([element('div', [], { class: 'a' }, { width: '4px' })], { 'themeV-riables': ['--color-mint-500'] }), {
  style: 'tailwind',
  themeVariables: []
})
row(document([element('div', [], { class: 'a' }, { width: '4px' })], { 'themeV-riables': ['--color-mint-500'] }), {
  style: 'tailwind'
})
row(document([element('div', [], { class: '' }, {})]))
row(document([element('div', [], { class: '' }, { width: '' })]))
row(document([element('div', [], { 'data-x': 'a"b&c\u00a0d' })]))
row(document([element('div', [], { 'bad name': 'x', 'bad"name': 'y', 'ok:name': 'z' })]))
row(document([element('IMG', [], { src: 'a.png' })]))
row(document([element('br')]))
row(document([element('custom-element:thing', [text('x')])]))
row(document([element('bad tag', [text('x')])]))
row(document([element('div', [], {}, undefined, { preset: {}, frame: 'data:image/png;base64,AAA=' })]))
row(document([element('div', [text('inner')], {}, { width: '16px' }, { preset: {}, frame: 'f.png' })]))
row(document([element('div', [], {}, { width: '16px' }, { preset: {} })]))
row(document([element('div', [element('span', [text('a')]), element('span', [text('b')])])]), { indent: true })
row(document([element('div', [element('span'), text('mixed')])]), { indent: true })
row(document([element('div', [text('one'), text('two')])]), { indent: true })
row(document([element('div', [element('span', [], {}, undefined, { preset: {}, frame: 'f.png' })])]), { indent: true })
row(document([element('div', [element('span')]), element('p', [text('x')])]), { indent: true })
row(document([element('div', [], {}, { 'font-size': '40px' })]), { style: 'tailwind' })
row(document([element('div', [], {}, { 'font-size': '17px' })]), { style: 'tailwind' })
row(document([element('div', [], {}, { 'font-size': '16px', padding: '12px' })]), { style: 'tailwind' })
row(document([element('svg', [element('linearGradient', [], { id: 'g' })] as unknown[], { viewBox: '0 0 4 4' })]))
row(document([element('div', [], {}, { 'scroll-behavior': 'smooth' })]), { style: 'tailwind' })
row(document([element('div', [], {}, { 'scroll-behavior': 'smooth' })]), { style: 'tailwind', themeVariables: ['--color-x-1'] })
row(document([element('div', [], { class: 'a  b' }, { width: '16px' })]), { style: 'tailwind' })
row(document([element('div', [], { class: '\uFEFFbom a \u00A0' }, { width: '16px' })]), { style: 'tailwind' })
row(document([element('div', [], { class: 'a' }, { width: '16px' })], { themeVariables: ['--color-x-1'] }), {
  style: 'inline'
})
// errors
for (const script of ['[]', '"x"', 'null', '{}', '{"document":4}', '{"document":{}}', '{"document":{"type":"document"}}', '{"document":{"type":"document","children":4}}', '{"document":{"type":"document","children":[]},"options":4}', '{"document":{"type":"document","children":[]},"options":{"style":"other"}}', '{"document":{"type":"document","children":[]},"options":{"indent":"yes"}}', '{"document":{"type":"document","children":[]},"options":{"themeVariables":"x"}}']) {
  rows.push(JSON.stringify({ fn: 'runHtmlExportScript', args: [script] }))
}

// ---- real projector output -------------------------------------------------------------------
/** Only the fields `serializeHTML` reads, so the script stays plain JSON. */
function plain(node: Record<string, unknown>): Record<string, unknown> {
  if (node.type === 'text') return { type: 'text', text: node.text }
  const shader = node.shader as { frame?: string } | undefined
  return {
    type: 'element',
    tagName: node.tagName,
    attrs: node.attrs ?? {},
    children: ((node.children ?? []) as Record<string, unknown>[]).map(plain),
    ...(node.inlineStyle === undefined ? {} : { inlineStyle: node.inlineStyle }),
    ...(shader?.frame === undefined ? {} : { shader: { frame: shader.frame } })
  }
}

const PAGE = 'Page 1'
const INK = { r: 0.07, g: 0.09, b: 0.15, a: 1 }
const RED = { r: 1, g: 0, b: 0, a: 1 }
function page() {
  const graph = new SceneGraph()
  graph.createNode('CANVAS', graph.rootId, { name: PAGE })
  return graph
}
function projected(graph: SceneGraph, id: string): unknown {
  const document = sceneNodesToDesignDocument(graph, [id]) as unknown as Record<string, unknown>
  return { type: 'document', children: (document.children as Record<string, unknown>[]).map(plain) }
}

{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const box = graph.createNode('RECTANGLE', canvas, { width: 16, height: 37, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] })
  row(projected(graph, box.id))
  row(projected(graph, box.id), { style: 'tailwind' })
}
{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', canvas, {
    name: 'Row',
    width: 400,
    height: 100,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 16,
    paddingTop: 12,
    paddingRight: 12,
    paddingBottom: 12,
    paddingLeft: 12,
    primaryAxisSizing: 'FIXED',
    counterAxisSizing: 'HUG',
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: INK }],
    strokes: [{ type: 'SOLID', visible: true, opacity: 1, color: INK, weight: 1, align: 'INSIDE' }]
  })
  graph.createNode('RECTANGLE', frame.id, { width: 20, height: 20, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] })
  row(projected(graph, frame.id))
  row(projected(graph, frame.id), { style: 'tailwind' })
  row(projected(graph, frame.id), { style: 'tailwind', indent: true })
  row(projected(graph, frame.id), { indent: true })
}
{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const textNode = graph.createNode('TEXT', canvas, { width: 200, height: 24, text: 'Hello <world> & co' })
  row(projected(graph, textNode.id))
  row(projected(graph, textNode.id), { style: 'tailwind' })
}
{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const gradient = graph.createNode('RECTANGLE', canvas, {
    width: 100,
    height: 50,
    fills: [
      {
        type: 'GRADIENT_LINEAR',
        visible: true,
        opacity: 1,
        transform: { m00: 1, m10: 0, m01: 0, m11: 1, m02: 0, m12: 0 },
        stops: [
          { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ]
      }
    ],
    effects: [{ type: 'DROP_SHADOW', visible: true, color: INK, offset: { x: 0, y: 4 }, radius: 8, spread: 0 }]
  })
  row(projected(graph, gradient.id))
  row(projected(graph, gradient.id), { style: 'tailwind' })
}

for (const row of rows) console.log(row)
