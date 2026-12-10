/**
 * Writes the recording inputs of `design-jsx-graph-rs` (the `graph.ts` driver) as JSON lines on
 * stdout, one `{"fn":"runDesignJSXScript","args":[script]}` per line:
 *
 *     bun rust/parity/design-jsx/build-inputs.ts > rust/design-jsx-graph-rs/inputs.jsonl
 *
 * 1. hand scripts: every error path, the plain-value formatters with colors, shadows and tracks;
 * 2. graphs built with the TS scene graph itself (stickies, shapes with text, connectors, icon
 *    frames, auto layout and grid parents, corner radii), each loaded as a `loadSnapshot` and
 *    probed on every node, then edited with fixed-seed field changes and probed again;
 * 3. the `.pen` and `.fig` fixture documents of `rust/parity/fixtures`, loaded as state and probed
 *    on their first nodes.
 *
 * The output is the same on every run: ids come from a fixed id session and the generator is
 * seeded.
 */
import { join } from 'node:path'

import { loadDocument } from '../../../packages/cli/src/headless.ts'
import { connectorExportScope } from '../../../packages/design-jsx/src/connectors.ts'
import { createConnector } from '../../../packages/scene-graph/src/connectors/create.ts'
import { boundEndpoint, freeEndpoint } from '../../../packages/scene-graph/src/connectors/sublayers.ts'
import { createSticky } from '../../../packages/scene-graph/src/generated/sticky.ts'
import { createShapeWithText } from '../../../packages/scene-graph/src/generated/shape-with-text.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { iconGlyph } from '../../../packages/scene-graph/src/icons/glyph.ts'
import { withIcon, withIconTint } from '../../../packages/scene-graph/src/icons/model.ts'
import { withShaderPaints } from '../../../packages/scene-graph/src/shaders/model.ts'
import { setIdSession } from '../../../packages/scene-graph/src/ids.ts'
import type { SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { canonicalNode } from '../scene-graph/types/check.ts'
import { encode as encodeValue } from '../scene-graph/core/codec.ts'
import { prng } from '../scene-graph/core/generate.ts'

const SEED = 20261211
const FIXTURES = [
  'circle-text.fig',
  'design-system.fig',
  'gold-preview.fig',
  'slots.fig',
  'pen-imports.pen',
  'pen-layout-defaults.pen',
  'pen-variables.pen',
  'pencil_button.pen',
  'pencil_simple.pen'
]
const PROBED = 70
const fixtureDir = join(import.meta.dirname, '../fixtures')

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runDesignJSXScript', args: [JSON.stringify(ops)] }))

/**
 * The node table of `graph` as the driver's JSON values, in canonical text (sorted keys): the
 * Rust nodes are typed, so a paint's fields keep no order but the sorted one (ADR-029), and a
 * snapshot in the order a `.fig` reader built them would make the two sides write a plain paint's
 * fields in different orders (see the result notes of lane J).
 */
function table(graph: SceneGraph): unknown[] {
  return [...graph.nodes.values()].map((node) => JSON.parse(canonicalNode(node)))
}

function load(graph: SceneGraph): unknown {
  return { op: 'loadSnapshot', rootId: graph.rootId, nodes: table(graph) }
}

/** Every read of the driver on `node`. */
function probe(graph: SceneGraph, node: SceneNode, withScopes = true): unknown[] {
  const id = node.id
  const ops: unknown[] = [
    { op: 'getNodeContext', id },
    { op: 'collectPadding', id },
    { op: 'collectCornerRadii', id },
    { op: 'iconProps', id },
    { op: 'figJamTextProps', id },
    { op: 'stickyProps', id },
    { op: 'stickyBody', id },
    { op: 'shapeWithTextLabelText', id },
    { op: 'connectorLabel', id },
    { op: 'connectorBindingTarget', id, field: 'strokes/0/color' },
    { op: 'connectorBindingTarget', id, field: 'strokeWeight' },
    { op: 'connectorBindingTarget', id, field: 'fills/0/color' },
    { op: 'layersUnder', rootIds: [id] },
    { op: 'shapeWithTextProps', id }
  ]
  for (const profile of [undefined, 'display-p3']) {
    const extra = profile ? { profile } : {}
    ops.push(
      { op: 'collectFillProps', id, ...extra },
      { op: 'collectStrokeProps', id, ...extra },
      { op: 'collectEffectProps', id, ...extra }
    )
    for (let index = 0; index < Math.min(node.fills.length + 1, 4); index++)
      ops.push({ op: 'paintPropValue', id, index, ...extra })
  }
  if (node.type === 'CONNECTOR' && withScopes) {
    ops.push({ op: 'connectorProps', id })
    for (const declare of [true, false]) {
      const scope = connectorExportScope(graph, [node.parentId ?? graph.rootId], declare)
      ops.push({ op: 'connectorProps', id, scope: JSON.parse(encodeValue(scope)) })
    }
    const alone = connectorExportScope(graph, [id], true)
    ops.push({ op: 'connectorProps', id, scope: JSON.parse(encodeValue(alone)) })
  }
  return ops
}

function probeAll(graph: SceneGraph, limit = Infinity): unknown[] {
  return [...graph.nodes.values()].slice(0, limit).flatMap((node) => probe(graph, node))
}

// ---- 1. hand scripts -------------------------------------------------------------------------
const RED = { r: 1, g: 0, b: 0, a: 1 }
const HALF = { r: 0.2, g: 0.4, b: 0.6, a: 0.5 }
const P3 = { r: 0.9, g: 0.1, b: 0.4, a: 1 }
script([{ op: 'getNodeContext', id: 'nope' }])
script([{ op: 'getNodeContext' }])
script([{ op: 'collectPadding', id: 5 }])
script([{ op: 'bogus' }])
script([{ op: 'formatColor' }])
script([{ op: 'formatColor', color: [1] }])
script([{ op: 'formatColor', color: RED, profile: 'cmyk' }])
script([{ op: 'formatColor', color: RED, profile: 7 }])
script([{ op: 'formatShadow', effect: 'x' }])
script([{ op: 'formatTracks', tracks: 'x' }])
script([{ op: 'layersUnder', rootIds: 'a' }])
script([{ op: 'layersUnder', rootIds: ['nope', '0:1'] }])
script([{ op: 'connectorBindingTarget', id: '0:1' }])
script([{ op: 'connectorProps', id: '0:1', scope: { roots: [] } }])
for (const color of [RED, HALF, P3, { r: 0, g: 0, b: 0, a: 0 }, { r: 1, g: 1, b: 1, a: 1 }]) {
  for (const profile of [undefined, 'srgb', 'display-p3']) {
    for (const opacity of [undefined, 1, 0.5, 0, 0.123, color.a]) {
      script([{ op: 'formatColor', color, ...(opacity === undefined ? {} : { opacity }), ...(profile ? { profile } : {}) }])
    }
  }
}
for (const type of ['DROP_SHADOW', 'INNER_SHADOW', 'LAYER_BLUR', 'BACKGROUND_BLUR', 'NOISE']) {
  for (const profile of [undefined, 'srgb', 'display-p3']) {
    for (const color of [RED, HALF, P3]) {
      const effect = { type, color, offset: { x: 2, y: -3.5 }, radius: 8, spread: 0, visible: true, blendMode: 'NORMAL' }
      script([{ op: 'formatShadow', effect, ...(profile ? { profile } : {}) }])
    }
  }
}
script([
  { op: 'formatTracks', tracks: [] },
  { op: 'formatTracks', tracks: [{ sizing: 'FR', value: 1 }] },
  { op: 'formatTracks', tracks: [{ sizing: 'FR', value: 1.5 }, { sizing: 'FIXED', value: 120 }, { sizing: 'AUTO', value: 0 }] },
  { op: 'formatTracks', tracks: [{ sizing: 'HUG', value: 2 }, { sizing: 'FIXED', value: 0.1 }] }
])

// ---- 2. graphs built with the TS scene graph -------------------------------------------------
function fresh(session: number): { graph: SceneGraph; page: SceneNode } {
  setIdSession(session)
  const graph = new SceneGraph()
  const page = graph.addPage('Page 1')
  return { graph, page }
}

const graphs: SceneGraph[] = []

function paddedFrames() {
  const { graph, page } = fresh(11)
  const frame = (name: string, fields: Partial<SceneNode>, parent = page.id) =>
    graph.createNode('FRAME', parent, { name, width: 200, height: 100, ...fields })
  const plain = frame('plain', {})
  frame('uniform padding', { paddingTop: 8, paddingRight: 8, paddingBottom: 8, paddingLeft: 8 })
  frame('one edge', { paddingLeft: 4 })
  const flex = frame('flex', { layoutMode: 'HORIZONTAL', paddingTop: 1.5, paddingBottom: 2.5 })
  frame('child of flex', { layoutMode: 'VERTICAL' }, flex.id)
  frame('child of none', { layoutMode: 'NONE' }, plain.id)
  const grid = frame('grid', { layoutMode: 'GRID' })
  frame('child of grid', { layoutMode: 'GRID' }, grid.id)
  frame('radius', { cornerRadius: 6 })
  frame('negative radius', { cornerRadius: -2 })
  frame('independent', { independentCorners: true, topLeftRadius: 4, topRightRadius: 0, bottomRightRadius: 2, bottomLeftRadius: 0 })
  frame('independent zero', { independentCorners: true, cornerRadius: 9 })
  graph.createNode('RECTANGLE', page.id, { name: 'rect', cornerRadius: 0.5 })
  graph.createNode('TEXT', page.id, { name: 'text', fontSize: 24, fontFamily: 'Inter' })
  graph.createNode('TEXT', page.id, { name: 'big', fontSize: 70, fontFamily: 'Merriweather' })
  graph.createNode('TEXT', page.id, { name: 'tech', fontSize: 40, fontFamily: 'Roboto Mono' })
  graph.createNode('TEXT', page.id, { name: 'hand', fontSize: 96, fontFamily: 'Figma Hand' })
  graph.createNode('TEXT', page.id, { name: 'other', fontSize: 15, fontFamily: 'Georgia' })
  return graph
}

function stickies() {
  const { graph, page } = fresh(21)
  const colors = [undefined, { r: 1, g: 1, b: 1, a: 1 }, { r: 1, g: 175 / 255, b: 163 / 255, a: 1 }, { r: 0.1, g: 0.2, b: 0.3, a: 1 }]
  for (const [i, color] of colors.entries()) {
    createSticky(graph, page.id, { text: `note ${i}`, color }, { name: `sticky ${i}` })
  }
  createSticky(graph, page.id, { text: 'by someone', author: 'Ana', authorVisible: true }, {})
  createSticky(graph, page.id, { text: 'hidden author', author: 'Budi', authorVisible: false }, {})
  createSticky(graph, page.id, { text: 'wide', wide: true }, {})
  createSticky(graph, page.id, { text: 'scaled', scale: 2, author: 'Cici' }, {})
  createSticky(graph, page.id, { text: 'wide scaled', wide: true, scale: 0.5 }, {})
  createSticky(graph, page.id, { text: '', author: '' }, {})
  const odd = createSticky(graph, page.id, { text: 'resized' }, {})
  graph.updateNode(odd.id, { width: 300 })
  const bare = createSticky(graph, page.id, { text: 'no sublayers' }, {})
  for (const child of [...graph.getChildren(bare.id)].slice(1)) graph.deleteNode(child.id)
  return graph
}

function shapes() {
  const { graph, page } = fresh(31)
  const kinds = ['SQUARE', 'ELLIPSE', 'ROUNDED_RECTANGLE', 'DIAMOND', 'TRIANGLE_UP', 'TRIANGLE_DOWN', 'PARALLELOGRAM_RIGHT', 'PARALLELOGRAM_LEFT', 'ENG_DATABASE', 'ENG_QUEUE', 'ENG_FILE', 'ENG_FOLDER'] as const
  for (const kind of kinds) {
    createShapeWithText(graph, page.id, { shapeWithTextType: kind, name: kind }, { text: kind.toLowerCase() })
  }
  createShapeWithText(graph, page.id, { width: 300, height: 200 }, { text: 'big' })
  const truncating = createShapeWithText(graph, page.id, { shapeTruncates: true }, { text: 'truncated' })
  graph.updateNode(truncating.id, { height: 90 })
  createShapeWithText(graph, page.id, { rotation: 30.123456 }, { text: 'turned' })
  createShapeWithText(graph, page.id, {}, { text: '' })
  const bare = createShapeWithText(graph, page.id, {}, { text: 'unlabelled' })
  for (const child of graph.getChildren(bare.id)) graph.deleteNode(child.id)
  return graph
}

function connectors() {
  const { graph, page } = fresh(41)
  const card = (name: string, x: number) => graph.createNode('FRAME', page.id, { name, x, y: 0, width: 100, height: 60 })
  const a = card('Card', 0)
  const b = card('Card', 300)
  const c = card('Solo', 600)
  const inside = graph.createNode('FRAME', a.id, { name: 'Inner', x: 10, y: 10, width: 30, height: 30 })
  const other = graph.createNode('FRAME', graph.addPage('Page 2').id, { name: 'Elsewhere', x: 0, y: 200, width: 50, height: 50 })
  createConnector(graph, page.id, { start: boundEndpoint(a.id), end: boundEndpoint(b.id) }, {})
  createConnector(graph, page.id, { start: boundEndpoint(a.id, 'RIGHT'), end: boundEndpoint(c.id, 'LEFT'), lineType: 'STRAIGHT', text: 'to solo' }, { name: 'Named link' })
  createConnector(graph, page.id, { start: freeEndpoint(5, 5), end: freeEndpoint(80, 120), lineType: 'CURVED', startCap: 'ROUND', endCap: 'TRIANGLE_FILLED' }, { opacity: 0.456, visible: false })
  createConnector(graph, page.id, { start: boundEndpoint(inside.id, 'TOP'), end: boundEndpoint(other.id, 'BOTTOM') }, {})
  const styled = createConnector(graph, page.id, { start: boundEndpoint(b.id, 'LEFT'), end: boundEndpoint(c.id, 'TOP'), text: 'styled' }, {})
  const line = graph.getChildren(styled.id)[0]
  graph.updateNode(line.id, { strokes: [{ ...line.strokes[0], color: { r: 1, g: 0, b: 0, a: 1 }, weight: 8 }], dashPattern: [4, 2] })
  const connectorInParent = graph.createNode('FRAME', page.id, { name: 'group', x: 50, y: 50, width: 400, height: 300 })
  createConnector(graph, connectorInParent.id, { start: boundEndpoint(a.id), end: freeEndpoint(10, 10) }, {})
  const unlinked = createConnector(graph, page.id, { start: freeEndpoint(0, 0), end: freeEndpoint(1, 1) }, {})
  for (const child of [...graph.getChildren(unlinked.id)]) graph.deleteNode(child.id)
  createSticky(graph, page.id, { text: 'sticky under roots' }, {})
  return graph
}

function icons() {
  const { graph, page } = fresh(51)
  const icon = (name: string, layerName: string, options?: object) => {
    const frame = graph.createNode('FRAME', page.id, { name: layerName, width: 24, height: 24 })
    const path = graph.createNode('VECTOR', frame.id, {
      name: 'path',
      fills: [{ type: 'SOLID', color: { r: 0.2, g: 0.4, b: 0.6, a: 1 }, opacity: 1, visible: true }],
      strokes: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 1, align: 'CENTER' }],
      vectorNetwork: { vertices: [{ x: 0, y: 0 }, { x: 24, y: 24 }], segments: [{ start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }], regions: [] }
    })
    graph.updateNode(frame.id, { pluginData: withIcon(frame, { name, ...(options ? { options } : {}) } as never) })
    return { frame, path }
  }
  const mdi = icon('mdi:cat', 'cat')
  graph.updateNode(mdi.path.id, { pluginData: withIconTint(mdi.path, ['fill']) })
  icon('mdi:dog', 'Icon / mdi:dog')
  const renamed = icon('lucide:home', 'My home')
  graph.updateNode(renamed.path.id, { pluginData: withIconTint(renamed.path, ['stroke']) })
  const black = icon('mdi:black', 'black')
  graph.updateNode(black.path.id, {
    fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }],
    pluginData: withIconTint(black.path, ['fill'])
  })
  icon('noset', 'noset')
  icon('own:thing', 'thing', { weight: 300 })
  const stamped = icon('mdi:stamped', 'stamped')
  graph.updateNode(stamped.frame.id, { pluginData: withIcon(stamped.frame, { name: 'mdi:stamped', glyph: iconGlyph(graph, stamped.frame) }) })
  const edited = icon('mdi:edited', 'edited')
  graph.updateNode(edited.frame.id, { pluginData: withIcon(edited.frame, { name: 'mdi:edited', glyph: iconGlyph(graph, edited.frame) }) })
  graph.updateNode(edited.path.id, { vectorNetwork: { vertices: [{ x: 1, y: 1 }], segments: [], regions: [] } })
  const wide = icon('mdi:wide', 'wide')
  graph.updateNode(wide.frame.id, { width: 40.5, height: 24.4 })
  const bare = graph.createNode('FRAME', page.id, { name: 'no children', width: 16, height: 16 })
  graph.updateNode(bare.id, { pluginData: withIcon(bare, { name: 'mdi:empty' }) })
  return graph
}

function paints() {
  const { graph, page } = fresh(61)
  const solid = (color: object, extra: object = {}) => ({ type: 'SOLID', color, opacity: (color as { a: number }).a, visible: true, ...extra })
  const c = { r: 0.2, g: 0.4, b: 0.6, a: 1 }
  const translucent = { r: 0.9, g: 0.1, b: 0.4, a: 0.5 }
  const gradient = (type: string, extra: object = {}) => ({
    type,
    color: c,
    opacity: 1,
    visible: true,
    gradientStops: [{ color: c, position: 0 }, { color: translucent, position: 1 }],
    gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 },
    ...extra
  })
  const make = (name: string, fields: Partial<SceneNode>, type: 'RECTANGLE' | 'TEXT' | 'FRAME' = 'RECTANGLE') =>
    graph.createNode(type, page.id, { name, width: 50, height: 50, ...fields })
  const fills: Array<[string, object[]]> = [
    ['none', []],
    ['solid', [solid(c)]],
    ['solid translucent', [solid(translucent)]],
    ['solid opacity differs', [solid(c, { opacity: 0.4 })]],
    ['solid hidden', [solid(c, { visible: false })]],
    ['solid multiply', [solid(c, { blendMode: 'MULTIPLY' })]],
    ['solid normal blend', [solid(c, { blendMode: 'NORMAL' })]],
    ['solid pass through', [solid(c, { blendMode: 'PASS_THROUGH' })]],
    ['two solids', [solid(c), solid(translucent)]],
    ['linear', [gradient('GRADIENT_LINEAR')]],
    ['linear turned', [gradient('GRADIENT_LINEAR', { gradientTransform: { m00: 0, m01: 1, m02: 0.5, m10: -1, m11: 0, m12: 0.5 }, opacity: 0.5, blendMode: 'OVERLAY' })]],
    ['radial', [gradient('GRADIENT_RADIAL', { visible: false })]],
    ['angular', [gradient('GRADIENT_ANGULAR')]],
    ['diamond', [gradient('GRADIENT_DIAMOND')]],
    ['gradient no stops', [{ ...gradient('GRADIENT_LINEAR'), gradientStops: [] }]],
    ['gradient missing stops', [{ type: 'GRADIENT_LINEAR', color: c, opacity: 1, visible: true }]],
    ['gradient no transform', [{ ...gradient('GRADIENT_LINEAR'), gradientTransform: undefined }]],
    ['image', [{ type: 'IMAGE', color: c, opacity: 0.8, visible: true, imageHash: 'abcd', imageScaleMode: 'FIT', imageTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }, imageRotation: 90 }]],
    ['pattern', [{ type: 'PATTERN', color: c, opacity: 1, visible: true, patternSpacing: { x: 1, y: 2 } }]],
    ['mixed', [solid(c), gradient('GRADIENT_LINEAR'), { type: 'IMAGE', color: c, opacity: 1, visible: true, imageHash: 'efgh' }]]
  ]
  for (const [name, list] of fills) {
    make(name, { fills: list as never })
    make(`${name} text`, { fills: list as never }, 'TEXT')
  }
  // Shaders: a preset, a preset with settings, and user code, each as an image fill of its frame.
  const shaderNode = (name: string, shader: object, fill: object = {}) => {
    const paint = { type: 'IMAGE', color: { r: 0, g: 0, b: 0, a: 0 }, opacity: 1, visible: true, imageScaleMode: 'FILL', imageHash: (shader as { image: string }).image, ...fill }
    const node = make(name, { fills: [paint as never] })
    graph.updateNode(node.id, { pluginData: withShaderPaints(node, [paint as never], [shader as never]) })
  }
  shaderNode('shader preset', { image: 'img1', preset: { components: [{ type: 'Aurora', props: { speed: 2 } }] } })
  shaderNode('shader preset settings', { image: 'img2', preset: { components: [{ type: 'Aurora' }], structureVersion: 2 } }, { opacity: 0.5, visible: false, blendMode: 'SCREEN' })
  shaderNode('shader source', { image: 'img3', source: 'void main() {}' })
  shaderNode('shader source uniforms', { image: 'img4', source: 'void main() { }', uniforms: { speed: 1.5, tint: '#ff0000', size: [1, 2] } }, { opacity: 0.25 })
  shaderNode('shader source empty uniforms', { image: 'img5', source: 'void main() { }', uniforms: {} }, { blendMode: 'MULTIPLY' })
  const orphan = make('shader entry elsewhere', { fills: [{ type: 'IMAGE', color: c, opacity: 1, visible: true, imageHash: 'other' } as never] })
  graph.updateNode(orphan.id, { pluginData: withShaderPaints(orphan, [{ type: 'IMAGE', imageHash: 'zzz' } as never], []) })

  const stroke = (extra: object = {}) => ({ type: 'SOLID', color: c, opacity: 1, visible: true, weight: 1, align: 'INSIDE', ...extra })
  const strokes: Array<[string, object[], Partial<SceneNode>]> = [
    ['stroke default', [stroke()], {}],
    ['stroke heavy', [stroke({ weight: 4 })], {}],
    ['stroke center', [stroke({ align: 'CENTER' })], {}],
    ['stroke outside', [stroke({ align: 'OUTSIDE', weight: 2.5 })], {}],
    ['stroke dashed', [stroke({ dashPattern: [4, 2] })], {}],
    ['stroke empty dash', [stroke({ dashPattern: [] })], {}],
    ['stroke translucent', [stroke({ color: translucent, opacity: 0.5 })], {}],
    ['stroke opacity differs', [stroke({ opacity: 0.3 })], {}],
    ['stroke hidden', [stroke({ visible: false })], {}],
    ['stroke cap', [stroke({ cap: 'ROUND' })], { strokeCap: 'ROUND' }],
    ['stroke cap node differs', [stroke({ cap: 'ROUND' })], { strokeCap: 'SQUARE' }],
    ['stroke join', [stroke({ join: 'BEVEL' })], { strokeJoin: 'BEVEL' }],
    ['stroke join node differs', [stroke({ join: 'ROUND' })], { strokeJoin: 'MITER' }],
    ['node cap only', [stroke()], { strokeCap: 'ARROW_LINES', strokeJoin: 'ROUND' }],
    ['two strokes', [stroke(), stroke({ weight: 3, color: translucent })], {}],
    ['no strokes dash', [], { dashPattern: [3, 3] }],
    ['no strokes', [], {}],
    ['independent weights', [stroke()], { independentStrokeWeights: true, borderTopWeight: 1, borderRightWeight: 2, borderBottomWeight: 3, borderLeftWeight: 4 }]
  ]
  for (const [name, list, extra] of strokes) make(name, { strokes: list as never, ...extra })

  const shadow = (extra: object = {}) => ({ type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 0, y: 4 }, radius: 8, spread: 0, visible: true, blendMode: 'NORMAL', ...extra })
  const blur = (type: string, extra: object = {}) => ({ type, color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 6, spread: 0, visible: true, ...extra })
  const effects: Array<[string, object[]]> = [
    ['no effects', []],
    ['drop shadow', [shadow()]],
    ['drop shadow spread', [shadow({ spread: 2 })]],
    ['drop shadow blend', [shadow({ blendMode: 'MULTIPLY' })]],
    ['drop shadow behind', [shadow({ showShadowBehindNode: true })]],
    ['drop shadow hidden', [shadow({ visible: false })]],
    ['inner shadow', [shadow({ type: 'INNER_SHADOW' })]],
    ['shadow then blur', [shadow(), blur('LAYER_BLUR')]],
    ['blur', [blur('LAYER_BLUR')]],
    ['two blurs', [blur('LAYER_BLUR'), blur('LAYER_BLUR', { radius: 2 })]],
    ['blur then shadow', [blur('LAYER_BLUR'), shadow()]],
    ['background blur', [blur('BACKGROUND_BLUR')]],
    ['foreground blur hidden', [blur('FOREGROUND_BLUR', { visible: false })]],
    ['shadow and background blur', [shadow(), blur('BACKGROUND_BLUR')]],
    ['noise', [{ type: 'NOISE', color: { r: 0, g: 0, b: 0, a: 0.5 }, visible: true, noise: { noiseType: 'MONOTONE', noiseSize: { x: 1, y: 1 }, density: 0.5 } }]],
    ['noise full', [{ type: 'NOISE', color: { r: 1, g: 1, b: 1, a: 1 }, visible: false, blendMode: 'OVERLAY', noise: { noiseType: 'DUOTONE', noiseSize: { x: 1, y: 2 }, density: 0.25, secondaryColor: { r: 1, g: 0, b: 0, a: 0.5 }, opacity: 0.5, seed: 7 } }]],
    ['texture', [{ type: 'TEXTURE', color: { r: 0, g: 0, b: 0, a: 1 }, radius: 4, visible: true, texture: { clipToShape: true, noiseSize: { x: 3, y: 3 }, seed: 1 } }]],
    ['texture hidden', [{ type: 'TEXTURE', color: { r: 0, g: 0, b: 0, a: 1 }, radius: 4, visible: false, texture: { clipToShape: false, noiseSize: { x: 3, y: 4 } } }]],
    ['shader effect', [{ type: 'SHADER', source: 'void main() { }', visible: true }]],
    ['shader effect then shadow', [{ type: 'SHADER', source: 'void main() { }', visible: true }, shadow()]]
  ]
  for (const [name, list] of effects) make(name, { effects: list as never })
  const grid = make('with shape', {}, 'FRAME')
  createShapeWithText(graph, grid.id, { shapeWithTextType: 'DIAMOND', fills: [solid(translucent) as never], strokes: [stroke({ weight: 3 }) as never], cornerRadius: 12 }, { text: 'painted' })
  return graph
}

graphs.push(paddedFrames(), stickies(), shapes(), connectors(), icons(), paints())

// Field changes the probes read, applied at random to random nodes.
const CHANGES: Array<(random: () => number) => Partial<SceneNode>> = [
  () => ({ paddingTop: 3 }),
  (r) => ({ paddingLeft: Math.round(r() * 20), paddingRight: Math.round(r() * 20) }),
  () => ({ cornerRadius: 4 }),
  () => ({ independentCorners: true, bottomLeftRadius: 5 }),
  () => ({ name: 'renamed' }),
  () => ({ name: 'Connector line' }),
  () => ({ visible: false }),
  (r) => ({ opacity: Math.round(r() * 1000) / 1000 }),
  () => ({ layoutMode: 'GRID' }),
  () => ({ layoutMode: 'VERTICAL' }),
  () => ({ layoutMode: 'NONE' }),
  (r) => ({ width: 100 + Math.round(r() * 400) }),
  (r) => ({ fontSize: [12, 16, 24, 40, 64, 96, 30][Math.floor(r() * 7)] }),
  () => ({ fontFamily: 'Inter' }),
  () => ({ fontFamily: 'Merriweather' }),
  () => ({ text: 'new text' }),
  () => ({ text: '' }),
  () => ({ dashPattern: [1, 2] }),
  () => ({ shapeWithTextType: 'DIAMOND' }),
  () => ({ strokes: [] }),
  () => ({ fills: [] })
]

const random = prng(SEED)
for (const graph of graphs) {
  const snapshot = load(graph)
  const nodes = [...graph.nodes.values()]
  script([snapshot, ...probeAll(graph)])
  for (let round = 0; round < 6; round++) {
    const edits: unknown[] = []
    for (let i = 0; i < 4 + Math.floor(random() * 4); i++) {
      const node = nodes[Math.floor(random() * nodes.length)]
      const change = CHANGES[Math.floor(random() * CHANGES.length)](random)
      edits.push({ op: 'updateNode', id: node.id, changes: change })
    }
    // After the edits the later probes read from the Rust graph and the TS graph alike.
    script([snapshot, ...edits, ...probeAll(graph)])
  }
}

// ---- 3. fixtures loaded as state -------------------------------------------------------------
setIdSession(1)
for (const name of FIXTURES) {
  const graph = await loadDocument(join(fixtureDir, name))
  const nodes = [...graph.nodes.values()]
  // A table cut to the first PROBED nodes keeps the root and its first page's layers.
  const keep = new Set(nodes.slice(0, PROBED).map((node) => node.id))
  keep.add(graph.rootId)
  const cut = nodes
    .filter((node) => keep.has(node.id))
    .map((node) => ({ ...node, childIds: node.childIds.filter((child) => keep.has(child)) }))
  const snapshot = { op: 'loadSnapshot', rootId: graph.rootId, nodes: cut.map((node) => JSON.parse(canonicalNode(node))) }
  const probes = cut.flatMap((node) => probe(graph, node as SceneNode, false))
  script([snapshot, ...probes])
}

process.stdout.write(rows.join('\n') + '\n')
