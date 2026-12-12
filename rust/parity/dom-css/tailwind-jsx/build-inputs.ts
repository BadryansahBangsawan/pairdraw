/**
 * Writes the recording inputs of `dom-css-tailwind-jsx-rs`
 * (`rust/parity/dom-css/tailwind-jsx-export.ts`) as JSON lines on stdout: hand-written documents
 * per branch, then documents the real projector builds (`sceneNodesToDesignDocument`), reduced to
 * the fields `designDocumentToTailwindJSX` reads.
 *
 *     bun rust/parity/dom-css/tailwind-jsx/build-inputs.ts > rust/parity/dom-css/tailwind-jsx/inputs.jsonl
 */
import { sceneNodesToDesignDocument } from '../../../../packages/dom-css/src/export/projection.ts'
import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'

const rows: string[] = []
const row = (document: unknown) =>
  rows.push(JSON.stringify({ fn: 'runTailwindJsxScript', args: [JSON.stringify({ document })] }))

const text = (value: string) => ({ type: 'text', text: value })
const source = (type: string, name?: string) => ({ type, ...(name === undefined ? {} : { name }) })
const element = (
  tagName: string,
  children: unknown[] = [],
  attrs: Record<string, string> = {},
  inlineStyle?: Record<string, string>,
  extra: Record<string, unknown> = {}
) => ({
  type: 'element',
  tagName,
  attrs,
  children,
  ...(inlineStyle === undefined ? {} : { inlineStyle }),
  ...extra
})
const document = (children: unknown[], tokens?: unknown) => ({
  type: 'document',
  children,
  ...(tokens === undefined ? {} : { tokens })
})

// ---- hand cases: every branch of tailwind-jsx.ts --------------------------------------------
row(document([element('div')]))
row(document([element('div', [], {}, { width: '16px', height: '37px' })]))
row(document([element('div', [text('hello')], {}, { width: '16px' })]))
row(document([element('div', [text('one'), text('two')], {}, { width: '16px' })]))
row(document([element('div', [element('span', [text('a')]), element('span', [text('b')])])]))
row(document([element('div', [], { class: 'mine', id: 'x' }, { width: '16px' })]))
row(document([element('div', [], { class: '', 'data-x': '1', 'aria-label': 'a', for: 'f', 'xlink:href': '#g' })]))
row(document([element('div', [], { 'fill-rule': 'evenodd', 'stroke-width': '2', 'data-name': 'mine' })]))
row(document([element('div', [], { class: 'a  b' }, { 'background-color': '#ff0000', width: '16px' })]))
row(document([element('div', [], {}, { 'font-size': '40px', width: '4px' })]))
row(document([element('div', [], {}, { 'scroll-behavior': 'smooth' })]))
row(document([element('div', [], {}, { width: '16px' })], { themeVariables: ['--color-mint-500'] }))
// The object literal reads attrs, inlineStyle, then children: a bad inline style on the parent
// is the error, not the child whose `type` was renamed away.
row(document([element('span', [{ type: null, text: 'Hello <world>' } as never], {}, { 'font-size': null })]))
// `shader: null` reaches `member()`, which refuses it.
row(document([element('div', [], {}, undefined, { shader: null })]))
// Nodes are read before the tokens getter, which throws only when the export asks for it.
row(document([element('div', [], {}, { 'font-size': null } as never)], { 'themeV-riables': [] }))
row(document([element('div', [], {}, { 'background-color': 'var(--color-mint-500)' })], { themeVariables: ['--color-mint-500'] }))
row(document([element('span', [text('body')], { 'data-name': 'Text' }, { width: '100px' }, { sourceSceneNode: source('TEXT', 'Text') })]))
row(document([element('span', [text('body')], {}, {}, { sourceSceneNode: source('TEXT', 'TEXT') })]))
row(document([element('span', [text('body')], {}, {}, { sourceSceneNode: source('TEXT', '') })]))
row(document([element('div', [], {}, {}, { sourceSceneNode: source('FRAME', '') })]))
row(document([element('span', [text('body')], { 'data-name': 'x' }, {}, { sourceSceneNode: source('FRAME', 'Card') })]))
row(document([element('div', [], {}, {}, { sourceSceneNode: source('RECTANGLE', 'Box') })]))
row(document([element('div', [], {}, {}, { sourceSceneNode: source('RECTANGLE') })]))
row(
  document([
    element('div', [text('with shader')], {}, { width: '16px' }, {
      shader: {
        preset: {
          components: [
            { type: 'Aurora', props: { speed: 1.5, color: '#ff0000', enabled: true }, children: [] },
            { type: 'Plasma', props: {}, children: [{ type: 'Sparkles', props: { count: 3 }, children: [] }] }
          ]
        }
      }
    })
  ])
)
row(
  document([
    element('div', [], {}, {}, {
      shader: { preset: { components: [] } }
    })
  ])
)
row(document([element('p', [text('a')]), element('p', [text('b')])]))
row(document([]))
row(document([text('top-level text')]))
row(document([element('custom-el', [element('span', [text('deep')])])]))
// errors
for (const script of ['[]', '"x"', 'null', '{}', '{"document":4}', '{"document":{}}', '{"document":{"type":"document"}}', '{"document":{"type":"document","children":4}}', '{"document":{"type":"document","children":[]},"options":4}', '{"document":{"type":"document","children":[{"type":"element"}]}}', '{"document":{"type":"document","children":[{"type":"element","tagName":"div"}]}}', '{"document":{"type":"document","children":[{"type":"element","tagName":"div","children":[],"sourceSceneNode":4}]}}', '{"document":{"type":"document","children":[{"type":"element","tagName":"div","children":[],"shader":{"preset":{}}}]}}']) {
  rows.push(JSON.stringify({ fn: 'runTailwindJsxScript', args: [script] }))
}

// ---- real projector output -------------------------------------------------------------------
function plain(node: Record<string, unknown>): Record<string, unknown> {
  if (node.type === 'text') return { type: 'text', text: node.text }
  const scene = node.sourceSceneNode as { type?: string; name?: string } | undefined
  return {
    type: 'element',
    tagName: node.tagName,
    attrs: node.attrs ?? {},
    children: ((node.children ?? []) as Record<string, unknown>[]).map(plain),
    ...(node.inlineStyle === undefined ? {} : { inlineStyle: node.inlineStyle }),
    ...(scene === undefined ? {} : { sourceSceneNode: source(scene.type ?? '', scene.name) })
  }
}
function page() {
  const graph = new SceneGraph()
  graph.createNode('CANVAS', graph.rootId, { name: 'Page 1' })
  return graph
}
function projected(graph: SceneGraph, id: string): unknown {
  const design = sceneNodesToDesignDocument(graph, [id]) as unknown as Record<string, unknown>
  return { type: 'document', children: (design.children as Record<string, unknown>[]).map(plain) }
}

const INK = { r: 0.07, g: 0.09, b: 0.15, a: 1 }
const RED = { r: 1, g: 0, b: 0, a: 1 }
{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const textNode = graph.createNode('TEXT', canvas, { width: 200, height: 24, text: 'Hello <world>' })
  row(projected(graph, textNode.id))
}
{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', canvas, {
    name: 'Card',
    width: 300,
    height: 120,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 8,
    paddingTop: 16,
    paddingRight: 16,
    paddingBottom: 16,
    paddingLeft: 16,
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: INK }],
    strokes: [{ type: 'SOLID', visible: true, opacity: 1, color: INK, weight: 1, align: 'INSIDE' }]
  })
  graph.createNode('TEXT', frame.id, { width: 120, height: 20, text: 'Title' })
  graph.createNode('RECTANGLE', frame.id, { width: 20, height: 20, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] })
  row(projected(graph, frame.id))
}
{
  const graph = page()
  const canvas = graph.getPages()[0].id
  const box = graph.createNode('RECTANGLE', canvas, {
    name: 'Box',
    width: 16,
    height: 37,
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }]
  })
  row(projected(graph, box.id))
}

for (const row of rows) console.log(row)
