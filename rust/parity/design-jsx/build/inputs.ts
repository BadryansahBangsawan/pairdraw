/**
 * Writes the recording inputs of `design-jsx-graph-rs` (the `graph.ts` driver) as JSON lines on
 * stdout, one `{"fn":"runDesignJSXScript","args":[script]}` per line:
 *
 *     bun rust/parity/design-jsx/build/inputs.ts > rust/design-jsx-graph-rs/inputs.jsonl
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

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import { connectorExportScope } from '../../../../packages/design-jsx/src/connectors.ts'
import { createConnector } from '../../../../packages/scene-graph/src/connectors/create.ts'
import { boundEndpoint, freeEndpoint } from '../../../../packages/scene-graph/src/connectors/sublayers.ts'
import { createSticky } from '../../../../packages/scene-graph/src/generated/sticky.ts'
import { createShapeWithText } from '../../../../packages/scene-graph/src/generated/shape-with-text.ts'
import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { iconGlyph } from '../../../../packages/scene-graph/src/icons/glyph.ts'
import { withIcon, withIconTint } from '../../../../packages/scene-graph/src/icons/model.ts'
import { withShaderPaints } from '../../../../packages/scene-graph/src/shaders/model.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'
import { DESIGN_JSX_SUPPORTED_PROPERTY_NAMES } from '../../../../packages/design-jsx/src/definitions.ts'
import { canonicalNode } from '../../scene-graph/types/check.ts'
import { encodeCollection, encodeVariable } from '../../scene-graph/variables/check.ts'
import { encode as encodeValue } from '../../scene-graph/core/codec.ts'
import { prng } from '../../scene-graph/core/generate.ts'

const SEED = 20261211
const ELEMENT_NAMES = ['Frame', 'Text', 'Span', 'Paragraph', 'Rectangle', 'Ellipse', 'Line', 'Star', 'Polygon', 'Vector', 'Group', 'Section', 'Component', 'ComponentSet', 'Instance', 'View', 'Rect', 'Icon', 'Sticky', 'Shape', 'Connector', 'Button.Root', 'Toggle.Root', 'Switch.Root', 'Switch.Thumb', 'Checkbox.Root', 'Checkbox.Indicator', 'RadioGroup.Root', 'RadioGroup.Item', 'RadioGroup.Indicator', 'ToggleGroup.Root', 'ToggleGroup.Item', 'Slider.Root', 'Slider.Track', 'Slider.Range', 'Slider.Thumb', 'Progress.Root', 'Progress.Track', 'Progress.Indicator', 'Tabs.Root', 'Tabs.List', 'Tabs.Trigger', 'Tabs.Content', 'Collapsible.Root', 'Collapsible.Trigger', 'Collapsible.Content', 'Accordion.Root', 'Accordion.Item', 'Accordion.Header', 'Accordion.Trigger', 'Accordion.Content', 'NumberField.Root', 'NumberField.Input', 'NumberField.Increment', 'NumberField.Decrement', 'TextField.Root', 'TextField.Input', 'Textarea.Root', 'Textarea.Input']
const HELPER_NAMES = ['solid', 'gradient', 'linearGradient', 'radialGradient', 'angularGradient', 'diamondGradient', 'shader', 'shaderSource', 'dropShadow', 'innerShadow', 'layerBlur', 'backgroundBlur', 'foregroundBlur', 'noise', 'texture', 'defineVars', 'defineMode', 'designVar', 'designMode', 'property', 'ref']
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
const fixtureDir = join(import.meta.dirname, '../../fixtures')

/**
 * Colours as the web app holds them, `r, g, b, a`: canonical node text sorts their keys, and an
 * export that prints a paint from its own fields would record an order no document has.
 */
function colourOrder(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(colourOrder)
  if (value === null || typeof value !== 'object') return value
  const keys = Object.keys(value)
  const colour = keys.length === 4 && ['r', 'g', 'b', 'a'].every((key) => keys.includes(key))
  return Object.fromEntries(
    (colour ? ['r', 'g', 'b', 'a'] : keys).map((key) => [key, colourOrder(Reflect.get(value, key))])
  )
}

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(
    JSON.stringify({ fn: 'runDesignJSXScript', args: [JSON.stringify(colourOrder(ops))] })
  )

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
    { op: 'shapeWithTextProps', id },
    { op: 'presenceProps', id },
    { op: 'positionProps', id },
    { op: 'collectProps', id },
    { op: 'componentPropNames', id }
  ]
  if (node.type === 'TEXT') {
    for (const depth of [0, 2]) ops.push({ op: 'textChildren', id, depth }, { op: 'textChildren', id, depth, profile: 'display-p3' })
  }
  if (node.type === 'FRAME' || node.type === 'PAGE') {
    for (const declare of [true, false]) ops.push({ op: 'connectorExportScope', rootIds: [id], declare })
  }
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

/** The variable tables of `graph` as the ops that add them. */
function tables(graph: SceneGraph): unknown[] {
  return [
    ...[...graph.variableCollections.values()].map((collection) => ({ op: 'addCollection', collection: JSON.parse(encodeCollection(collection)) })),
    ...[...graph.variables.values()].map((variable) => ({ op: 'addVariable', variable: JSON.parse(encodeVariable(variable)) }))
  ]
}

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

// ---- 2c. layers: sizing, layout, appearance, text and shapes, read by `collectProps` ------------
function layers() {
  const { graph, page } = fresh(71)
  const frame = (name: string, fields: Partial<SceneNode> = {}, parent = page.id) =>
    graph.createNode('FRAME', parent, { name, width: 200, height: 100, x: 10, y: 20, ...fields })
  const row = frame('row', { layoutMode: 'HORIZONTAL', itemSpacing: 8, paddingTop: 4, paddingBottom: 4, paddingLeft: 12, paddingRight: 12, primaryAxisSizing: 'FIXED', counterAxisSizing: 'HUG' })
  frame('row child', { layoutAlignSelf: 'STRETCH', width: 50 }, row.id)
  frame('row grow', { layoutGrow: 1 }, row.id)
  frame('row absolute', { layoutPositioning: 'ABSOLUTE', x: 5, y: 6, horizontalConstraint: 'MAX', verticalConstraint: 'CENTER' }, row.id)
  frame('row fill', { layoutAlignSelf: 'STRETCH', layoutGrow: 1 }, row.id)
  graph.createNode('TEXT', row.id, { name: 'row text', text: 'hello', width: 80, height: 20, layoutGrow: 1, textAutoResize: 'HEIGHT' })
  graph.createNode('TEXT', row.id, { name: 'row text stretch', text: 'stretch', layoutAlignSelf: 'STRETCH', textAutoResize: 'WIDTH_AND_HEIGHT' })
  const column = frame('column', { layoutMode: 'VERTICAL', layoutWrap: 'WRAP', itemSpacing: 2, counterAxisSpacing: 6, primaryAxisAlign: 'SPACE_BETWEEN', counterAxisAlign: 'CENTER', paddingTop: 8, paddingBottom: 8, paddingLeft: 8, paddingRight: 8, layoutDirection: 'RTL', primaryAxisSizing: 'HUG', counterAxisSizing: 'FIXED' })
  frame('column child', { layoutAlignSelf: 'STRETCH' }, column.id)
  graph.createNode('TEXT', column.id, { name: 'column text', text: 'fill', layoutAlignSelf: 'STRETCH' })
  frame('column grow', { layoutGrow: 2 }, column.id)
  for (const [i, primary] of (['MIN', 'CENTER', 'MAX', 'SPACE_AROUND', 'SPACE_BETWEEN'] as const).entries()) {
    for (const counter of ['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE'] as const)
      frame(`align ${primary} ${counter}`, { layoutMode: i % 2 ? 'HORIZONTAL' : 'VERTICAL', primaryAxisAlign: primary, counterAxisAlign: counter, paddingLeft: i, paddingRight: i + 1 })
  }
  const grid = frame('grid', {
    layoutMode: 'GRID',
    gridTemplateColumns: [{ sizing: 'FR', value: 1 }, { sizing: 'FIXED', value: 80 }, { sizing: 'AUTO', value: 0 }],
    gridTemplateRows: [{ sizing: 'FIXED', value: 40 }],
    gridColumnGap: 4,
    gridRowGap: 6
  })
  frame('grid bare', { layoutMode: 'GRID' })
  frame('grid cell', { gridPosition: { column: 1, row: 2, columnSpan: 2, rowSpan: 3 } as never }, grid.id)
  frame('grid cell origin', { gridPosition: { column: 0, row: 0, columnSpan: 1, rowSpan: 1 } as never }, grid.id)
  frame('grid abs', { layoutPositioning: 'ABSOLUTE', x: 3, y: 4 }, grid.id)
  graph.createNode('TEXT', grid.id, { name: 'grid text', text: 'cell' })
  frame('uniform padding', { layoutMode: 'VERTICAL', paddingTop: 5, paddingRight: 5, paddingBottom: 5, paddingLeft: 5 })
  frame('symmetric padding', { layoutMode: 'VERTICAL', paddingTop: 5, paddingRight: 9, paddingBottom: 5, paddingLeft: 9 })
  frame('lopsided padding', { layoutMode: 'HORIZONTAL', paddingTop: 0, paddingRight: 9, paddingBottom: 3, paddingLeft: 0 })
  frame('limits', { minWidth: 10, maxWidth: 500, minHeight: 0, maxHeight: 400 })
  frame('constraints', { horizontalConstraint: 'STRETCH', verticalConstraint: 'SCALE' })
  frame('constraint min max', { horizontalConstraint: 'MIN', verticalConstraint: 'MAX' })
  frame('mask', { isMask: true, maskType: 'LUMINANCE' })
  frame('mask vector', { isMask: true, maskType: 'VECTOR', locked: true, visible: false })
  frame('blend', { blendMode: 'MULTIPLY', opacity: 0.456, rotation: 33.333, flipX: true, flipY: true, clipsContent: true, cornerSmoothing: 0.6 })
  frame('blend normal', { blendMode: 'NORMAL' })
  frame('blend pass', { blendMode: 'PASS_THROUGH', opacity: 1, rotation: 0 })
  frame('moved', { x: 0, y: -4.5 })
  frame('named like type', { name: 'FRAME' })
  frame('no name', { name: '' })
  frame('radius', { cornerRadius: 12 })
  frame('independent radius', { independentCorners: true, topLeftRadius: 4, topRightRadius: 4, bottomRightRadius: 4, bottomLeftRadius: 4 })
  frame('independent mixed', { independentCorners: true, topLeftRadius: 4, topRightRadius: 0, bottomRightRadius: 9, bottomLeftRadius: 0 })
  frame('zero size', { width: 0, height: 0 })
  graph.createNode('ELLIPSE', page.id, { name: 'ellipse', width: 40, height: 40, arcData: { startingAngle: 0, endingAngle: Math.PI * 2, innerRadius: 0 } })
  graph.createNode('ELLIPSE', page.id, { name: 'arc', width: 40, height: 40, arcData: { startingAngle: 0.5, endingAngle: 3.1, innerRadius: 0.4 } })
  graph.createNode('ELLIPSE', page.id, { name: 'arc turn', width: 40, height: 40, arcData: { startingAngle: 1, endingAngle: 1 + Math.PI * 2, innerRadius: 0 } })
  graph.createNode('ELLIPSE', page.id, { name: 'arc none', width: 40, height: 40, arcData: null })
  graph.createNode('STAR', page.id, { name: 'star', width: 40, height: 40, pointCount: 5, starInnerRadius: 0.382 })
  graph.createNode('STAR', page.id, { name: 'star 7', width: 40, height: 40, pointCount: 7, starInnerRadius: 0.5 })
  graph.createNode('POLYGON', page.id, { name: 'polygon', width: 40, height: 40, pointCount: 3 })
  graph.createNode('POLYGON', page.id, { name: 'polygon 6', width: 40, height: 40, pointCount: 6 })
  graph.createNode('RECTANGLE', page.id, { name: 'rect', width: 40, height: 40 })
  graph.createNode('LINE', page.id, { name: 'line', width: 40, height: 0 })
  const net = {
    vertices: [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 20, y: 20 }],
    segments: [
      { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
      { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
      { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
      { start: 2, end: 3, tangentStart: { x: 1, y: 1 }, tangentEnd: { x: 0, y: 0 } }
    ],
    regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }]
  }
  graph.createNode('VECTOR', page.id, { name: 'vector', width: 20, height: 20, vectorNetwork: net as never })
  graph.createNode('VECTOR', page.id, { name: 'vector open', width: 20, height: 20, vectorNetwork: { vertices: net.vertices, segments: net.segments.slice(3), regions: [] } })
  graph.createNode('VECTOR', page.id, { name: 'vector empty', width: 20, height: 20, vectorNetwork: { vertices: [], segments: [], regions: [] } })
  graph.createNode('VECTOR', page.id, { name: 'vector none', width: 20, height: 20, vectorNetwork: null })
  graph.createNode('BOOLEAN_OPERATION', page.id, { name: 'boolean', width: 20, height: 20, vectorNetwork: net as never })
  return graph
}

function texts() {
  const { graph, page } = fresh(81)
  const text = (name: string, fields: Partial<SceneNode> = {}, parent = page.id) =>
    graph.createNode('TEXT', parent, { name, text: 'Hello', width: 100, height: 20, ...fields })
  text('plain')
  text('size', { fontSize: 20 })
  text('font', { fontFamily: 'Roboto' })
  text('default font', { fontFamily: 'Inter' })
  text('no font', { fontFamily: '' })
  for (const fontWeight of [100, 300, 500, 600, 700, 900]) text(`weight ${fontWeight}`, { fontWeight })
  text('italic', { italic: true })
  text('arabic', { text: 'مرحبا' })
  text('hebrew', { text: 'שלום' })
  text('cyrillic', { text: 'Привет' })
  text('digits then arabic', { text: '123 مرحبا' })
  text('rtl forced', { textDirection: 'RTL' })
  text('ltr forced on arabic', { textDirection: 'LTR', text: 'مرحبا' })
  text('auto on arabic', { textDirection: 'AUTO', text: 'مرحبا' })
  text('empty text', { text: '' })
  text('thaana', { text: 'ދިވެހި' })
  text('greek', { text: 'Γειά' })
  for (const textAlignHorizontal of ['LEFT', 'CENTER', 'RIGHT', 'JUSTIFIED'] as const) text(`align ${textAlignHorizontal}`, { textAlignHorizontal })
  for (const textAlignVertical of ['TOP', 'CENTER', 'BOTTOM'] as const) text(`valign ${textAlignVertical}`, { textAlignVertical })
  text('line height px', { lineHeight: { unit: 'PIXELS', value: 24 } })
  text('line height percent', { lineHeight: { unit: 'PERCENT', value: 150 } })
  text('line height fraction', { lineHeight: { unit: 'PERCENT', value: 133.3333 } })
  text('spacing px', { letterSpacing: { unit: 'PIXELS', value: 1.5 } })
  text('spacing percent', { letterSpacing: { unit: 'PERCENT', value: -2 } })
  text('spacing zero px', { letterSpacing: { unit: 'PIXELS', value: 0 } })
  for (const textDecoration of ['UNDERLINE', 'STRIKETHROUGH'] as const) text(`decoration ${textDecoration}`, { textDecoration })
  text('decoration details', { textDecoration: 'UNDERLINE', textDecorationStyle: 'WAVY', textDecorationThickness: 3, textUnderlineOffset: 2, textDecorationSkipInk: false })
  text('decoration fills', { textDecoration: 'UNDERLINE', textDecorationFills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] })
  text('decoration gradient', { textDecorationFills: [{ type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, gradientStops: [{ color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 }, { color: { r: 0, g: 0, b: 1, a: 1 }, position: 1 }], gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 } }] })
  text('font settings', { fontFeatures: [{ tag: 'LIGA', enabled: true }, { tag: 'TNUM', enabled: false }], fontVariations: [{ axis: 'wght', value: 450 }], textLanguage: 'en' })
  text('language null', { textLanguage: null })
  text('optical off', { opticalSizeFromFontSize: false })
  for (const textCase of ['UPPER', 'LOWER', 'TITLE'] as const) text(`case ${textCase}`, { textCase })
  text('max lines', { maxLines: 2 })
  text('truncate', { textTruncation: 'ENDING' })
  text('truncate lines', { textTruncation: 'ENDING', maxLines: 3 })
  text('paragraph spacing', { paragraphSpacing: 8, listSpacing: 2, paragraphIndent: 12, hangingList: true })
  for (const textAutoResize of ['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE'] as const) text(`resize ${textAutoResize}`, { textAutoResize })
  text('no fills', { fills: [] })
  text('red', { fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] })
  text('opacity', { opacity: 0.5, visible: false, locked: true })
  text('wide', { width: 0, height: 0 })
  const box = graph.createNode('FRAME', page.id, { name: 'text box', width: 300, height: 100, layoutMode: 'VERTICAL' })
  text('in column grow', { layoutGrow: 1 }, box.id)
  text('in column stretch', { layoutAlignSelf: 'STRETCH', textAutoResize: 'NONE' }, box.id)
  const hbox = graph.createNode('FRAME', page.id, { name: 'hbox', width: 300, height: 100, layoutMode: 'HORIZONTAL' })
  text('in row grow', { layoutGrow: 1, textAutoResize: 'NONE' }, hbox.id)
  text('in row stretch', { layoutAlignSelf: 'STRETCH' }, hbox.id)
  return graph
}

/** Collections and variables, bound to layers by every field the props bind through. */
function variableLayers() {
  const { graph, page } = fresh(91)
  const theme = graph.createCollection('Theme')
  const light = theme.defaultModeId
  graph.renameMode(theme.id, light, 'Light')
  const dark = graph.createMode(theme.id, 'Dark')
  const density = graph.createCollection('Density')
  const compact = density.defaultModeId
  graph.renameMode(density.id, compact, 'Compact')
  const comfy = graph.createMode(density.id, 'Comfortable')
  const color = (r: number, g: number, b: number, a = 1) => ({ r, g, b, a })
  const make = (collection: typeof theme, name: string, type: 'COLOR' | 'FLOAT' | 'STRING' | 'BOOLEAN', values: Record<string, unknown>) => {
    const variable = graph.createVariable(name, type, collection.id)
    graph.updateVariable(variable.id, (target) => {
      for (const [mode, value] of Object.entries(values)) target.valuesByMode[mode] = value as never
    })
    return variable
  }
  const surface = make(theme, 'Surface', 'COLOR', { [light]: color(1, 1, 1), [dark]: color(0.1, 0.1, 0.1) })
  const ink = make(theme, 'Ink', 'COLOR', { [light]: color(0, 0, 0), [dark]: color(1, 1, 1, 0.5) })
  const brand = make(theme, 'Brand', 'COLOR', { [light]: { aliasId: surface.id }, [dark]: color(0.2, 0.3, 0.9) })
  const pad = make(density, 'Pad', 'FLOAT', { [compact]: 8, [comfy]: 16 })
  const radius = make(density, 'Radius', 'FLOAT', { [compact]: 4, [comfy]: 8 })
  const gap = make(density, 'Gap', 'FLOAT', { [compact]: { aliasId: pad.id }, [comfy]: 12 })
  const label = make(density, 'Label', 'STRING', { [compact]: 'x', [comfy]: 'y' })
  const flag = make(density, 'Flag', 'BOOLEAN', { [compact]: true, [comfy]: false })
  // The same variable name in a second collection, so a bare name no longer finds one variable.
  const other = graph.createCollection('Other')
  const otherSurface = make(other, 'Surface', 'COLOR', { [other.defaultModeId]: color(0.5, 0.5, 0.5) })
  // A collection named twice, so its name finds neither.
  const twinA = graph.createCollection('Twin')
  const twinB = graph.createCollection('Twin')
  const twinColor = make(twinA, 'Tint', 'COLOR', { [twinA.defaultModeId]: color(0.9, 0.2, 0.2) })
  const twinFloat = make(twinB, 'Size', 'FLOAT', { [twinB.defaultModeId]: 3 })
  // Names that need a handle: spaces, a leading digit, a reserved word, an element, a helper.
  const odd = [
    graph.createCollection('My Tokens'),
    graph.createCollection('123 numbers'),
    graph.createCollection('class'),
    graph.createCollection('Frame'),
    graph.createCollection('solid'),
    graph.createCollection('svg'),
    graph.createCollection('React'),
    graph.createCollection('HTTPRequest'),
    graph.createCollection('日本語'),
    graph.createCollection('')
  ]
  const oddVariables = odd.map((collection, i) => make(collection, `v${i}`, 'FLOAT', { [collection.defaultModeId]: i }))
  for (const [i, collection] of odd.entries()) {
    if (i % 2 === 0) continue
    graph.renameMode(collection.id, collection.defaultModeId, ['Default', 'default', 'Mode 2', '', 'Frame', 'Dark mode', 'Compact'][i % 7])
    graph.createMode(collection.id, ['Dark', 'default', 'x y', 'Dark', 'Wide', '', 'solid'][i % 7])
  }
  // A formula, an alias to an alias, an alias in its own collection, a cycle and a deleted variable.
  const formula = make(density, 'Double', 'FLOAT', {
    [compact]: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'multiply', operands: [{ aliasId: pad.id }, 2] } }
  })
  const chain = make(density, 'Chain', 'FLOAT', { [compact]: { aliasId: gap.id }, [comfy]: { aliasId: pad.id } })
  const loopA = make(density, 'LoopA', 'FLOAT', { [compact]: 1, [comfy]: 2 })
  const loopB = make(density, 'LoopB', 'FLOAT', { [compact]: { aliasId: loopA.id }, [comfy]: 2 })
  graph.updateVariable(loopA.id, (target) => {
    target.valuesByMode[compact] = { aliasId: loopB.id } as never
  })
  const gone = make(density, 'Gone', 'FLOAT', { [compact]: 1, [comfy]: 2 })
  graph.updateVariable(gone.id, (target) => {
    target.deleted = true
  })
  const crossAlias = make(theme, 'Spacing', 'FLOAT', { [light]: { aliasId: pad.id }, [dark]: 1 })

  const frame = (name: string, fields: Partial<SceneNode> = {}, parent = page.id) =>
    graph.createNode('FRAME', parent, { name, width: 200, height: 100, ...fields })
  const bind = (node: SceneNode, field: string, variable: { id: string }) => graph.bindVariable(node.id, field, variable.id)
  const filled = (name: string, fields: Partial<SceneNode> = {}) =>
    frame(name, { fills: [{ type: 'SOLID', color: color(1, 1, 1), opacity: 1, visible: true }], strokes: [{ type: 'SOLID', color: color(0, 0, 0), opacity: 1, visible: true, weight: 1, align: 'INSIDE' }], ...fields })

  const a = filled('bound colors')
  bind(a, 'fills/0/color', surface)
  bind(a, 'strokes/0/color', ink)
  const b = filled('bound sizes', { layoutMode: 'VERTICAL', paddingTop: 8, paddingRight: 8, paddingBottom: 8, paddingLeft: 8, cornerRadius: 6, itemSpacing: 4 })
  for (const field of ['paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft']) bind(b, field, pad)
  bind(b, 'cornerRadius', radius)
  bind(b, 'itemSpacing', gap)
  bind(b, 'width', pad)
  bind(b, 'height', pad)
  const c = frame('bound some padding', { layoutMode: 'HORIZONTAL', paddingTop: 8, paddingRight: 4, paddingBottom: 8, paddingLeft: 4 })
  bind(c, 'paddingTop', pad)
  bind(c, 'paddingBottom', pad)
  const d = frame('bound one padding', { layoutMode: 'HORIZONTAL', paddingTop: 1, paddingRight: 2, paddingBottom: 3, paddingLeft: 4 })
  bind(d, 'paddingLeft', pad)
  const e = frame('bound padding no layout', { paddingTop: 8 })
  bind(e, 'paddingTop', pad)
  const f = frame('bound corners', { independentCorners: true, topLeftRadius: 4, topRightRadius: 4, bottomRightRadius: 4, bottomLeftRadius: 4 })
  bind(f, 'topLeftRadius', radius)
  const g2 = frame('bound radius and corner', { cornerRadius: 5 })
  bind(g2, 'cornerRadius', radius)
  bind(g2, 'topLeftRadius', radius)
  const h = filled('bound opacity', { opacity: 0.5, strokeWeight: 2 })
  bind(h, 'opacity', pad)
  bind(h, 'strokeWeight', pad)
  bind(h, 'fills/0/color', brand)
  const i2 = frame('bound formula alias chain', { layoutMode: 'GRID', gridColumnGap: 3, gridRowGap: 3 })
  bind(i2, 'gridColumnGap', gap)
  bind(i2, 'gridRowGap', chain)
  const j = frame('bound twin', { layoutMode: 'HORIZONTAL', itemSpacing: 3, layoutWrap: 'WRAP', counterAxisSpacing: 1 })
  bind(j, 'itemSpacing', twinFloat)
  bind(j, 'counterAxisSpacing', pad)
  const k = filled('bound ambiguous')
  bind(k, 'fills/0/color', otherSurface)
  bind(k, 'strokes/0/color', twinColor)
  const l = filled('bound deleted and loops', { layoutMode: 'VERTICAL', itemSpacing: 1 })
  bind(l, 'itemSpacing', loopB)
  bind(l, 'width', loopA)
  bind(l, 'height', formula)
  const m = frame('bound cross alias', { itemSpacing: 3, layoutMode: 'VERTICAL' })
  bind(m, 'itemSpacing', crossAlias)
  bind(m, 'height', gone)
  const n = frame('bound odd names', { layoutMode: 'VERTICAL' })
  for (const [index, variable] of oddVariables.entries()) {
    bind(n, ['itemSpacing', 'paddingTop', 'cornerRadius', 'strokeWeight', 'opacity', 'topLeftRadius', 'paddingLeft', 'width', 'height', 'counterAxisSpacing'][index], variable)
  }
  const o = graph.createNode('TEXT', page.id, { name: 'bound text', text: 'x', fontSize: 12, fills: [{ type: 'SOLID', color: color(0, 0, 0), opacity: 1, visible: true }] })
  bind(o, 'fontSize', pad)
  bind(o, 'fills/0/color', ink)
  bind(o, 'letterSpacing', radius)
  const modes = frame('pinned modes')
  graph.updateNode(modes.id, { variableModes: { [theme.id]: dark } })
  const modes2 = frame('pinned two modes')
  graph.updateNode(modes2.id, { variableModes: { [theme.id]: light, [density.id]: comfy } })
  const modes3 = frame('pinned odd modes')
  graph.updateNode(modes3.id, { variableModes: { [odd[1].id]: odd[1].modes[1].modeId, [twinA.id]: twinA.defaultModeId, [odd[3].id]: odd[3].modes[1].modeId, nope: 'nope', [theme.id]: 'missing' } })
  const inner = frame('with children', {}, frame('outer', { variableModes: { [density.id]: comfy } }).id)
  bind(inner, 'width', pad)
  frame('unbound')
  return { graph, ids: { theme: theme.id, density: density.id, other: other.id, twinA: twinA.id, twinB: twinB.id, odd: odd.map((x) => x.id), variables: [surface, ink, brand, pad, radius, gap, label, flag, otherSurface, twinColor, twinFloat, ...oddVariables, formula, chain, loopA, loopB, gone, crossAlias].map((x) => x.id), page: page.id } }
}

/** Components, sets and instances, some sharing a name, with properties and exposed instances. */
function components() {
  const { graph, page } = fresh(121)
  const def = (id: string, name: string, type: string, defaultValue: string, extra: object = {}) => ({ id, name, type, defaultValue, ...extra })
  const button = graph.createNode('COMPONENT', page.id, { name: 'Button', width: 80, height: 30 })
  graph.updateNode(button.id, { componentPropertyDefinitions: [def('p1', 'Label', 'TEXT', 'Go'), def('p2', 'Disabled', 'BOOLEAN', 'false')] as never })
  const icon = graph.createNode('COMPONENT', page.id, { name: 'Icon', width: 20, height: 20 })
  const iconCopy = graph.createNode('COMPONENT', page.id, { name: 'Icon', width: 24, height: 24 })
  const set = graph.createNode('COMPONENT_SET', page.id, { name: 'Button', width: 300, height: 100 })
  graph.updateNode(set.id, { componentPropertyDefinitions: [def('s1', 'Size', 'VARIANT', 'S', { variantOptions: ['S', 'L'] }), def('s2', 'State', 'VARIANT', 'On', { variantOptions: ['On', 'Off'] })] as never })
  const small = graph.createNode('COMPONENT', set.id, { name: 'Size=S, State=On', width: 80, height: 30 })
  const large = graph.createNode('COMPONENT', set.id, { name: 'Size=L, State=On', width: 100, height: 40 })
  graph.updateNode(small.id, { componentPropertyValues: { Size: 'S', State: 'On' } as never, componentPropertyDefinitions: [def('v1', 'Title', 'TEXT', 'x')] as never })
  graph.updateNode(large.id, { componentPropertyValues: { Size: 'L', State: 'On' } as never })
  const lone = graph.createNode('COMPONENT_SET', page.id, { name: 'Lonely', width: 100, height: 100 })
  graph.updateNode(lone.id, { componentPropertyDefinitions: [def('l1', 'Kind', 'VARIANT', 'a', { variantOptions: ['a', 'b'] }), def('l2', 'Kind', 'TEXT', 'dup')] as never })
  graph.createNode('COMPONENT', lone.id, { name: 'Kind=a', width: 10, height: 10 })
  const twinSet = graph.createNode('COMPONENT_SET', page.id, { name: 'Icon', width: 100, height: 100 })
  graph.updateNode(twinSet.id, { componentPropertyDefinitions: [def('t1', 'Tone', 'VARIANT', 'a', { variantOptions: ['a', 'b'] })] as never })
  graph.createNode('COMPONENT', twinSet.id, { name: 'Tone=a', width: 10, height: 10 })
  const nested = graph.createNode('COMPONENT', page.id, { name: 'Card', width: 200, height: 100 })
  graph.updateNode(nested.id, { componentPropertyDefinitions: [def('c1', 'Heading', 'TEXT', 'h'), def('c2', 'Show', 'BOOLEAN', 'true'), def('c3', 'Glyph', 'INSTANCE_SWAP', icon.id), def('c4', 'Dup', 'TEXT', 'a'), def('c5', 'Dup', 'TEXT', 'b')] as never })
  const heading = graph.createNode('TEXT', nested.id, { name: 'Heading text', text: 'h', width: 50, height: 10 })
  graph.updateNode(heading.id, { componentPropertyReferences: [{ propertyId: 'c1', field: 'TEXT' }] as never })
  const badge = graph.createNode('FRAME', nested.id, { name: 'Badge', width: 10, height: 10 })
  graph.updateNode(badge.id, { componentPropertyReferences: [{ propertyId: 'c2', field: 'VISIBLE' }] as never })
  const inCard = graph.createInstance(button.id, nested.id, {})
  graph.updateNode(inCard.id, { name: 'Action', isExposedInstance: true })
  const sized = graph.createInstance(small.id, nested.id, {})
  graph.updateNode(sized.id, { name: 'Sized', isExposedInstance: true })
  const hidden = graph.createInstance(icon.id, nested.id, {})
  graph.updateNode(hidden.id, { name: 'Glyph' })
  const frameInCard = graph.createNode('FRAME', nested.id, { name: 'Row', width: 50, height: 20 })
  const deep = graph.createInstance(icon.id, frameInCard.id, {})
  graph.updateNode(deep.id, { name: 'Deep', isExposedInstance: true })
  const unnamed = graph.createInstance(icon.id, frameInCard.id, {})
  graph.updateNode(unnamed.id, { name: '', isExposedInstance: true })
  graph.createInstance(button.id, page.id, {})
  graph.createInstance(small.id, page.id, {})
  graph.createInstance(nested.id, page.id, {})
  const wrapper = graph.createNode('FRAME', page.id, { name: 'wrapper', width: 100, height: 100 })
  graph.createNode('FRAME', wrapper.id, { name: 'inner', width: 10, height: 10 })
  return graph
}

/** Texts whose characters and paragraphs are styled apart. */
function richTexts() {
  const { graph, page } = fresh(101)
  const red = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
  const blue = { type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 0.5 }, opacity: 1, visible: true }
  const text = (name: string, content: string, fields: Partial<SceneNode> = {}) =>
    graph.createNode('TEXT', page.id, { name, text: content, width: 200, height: 40, ...fields })
  const runs = (list: Array<[number, number, object]>) => list.map(([start, length, style]) => ({ start, length, style }))
  text('plain', 'Hello world')
  text('multiline plain', 'one\ntwo\n\nfour')
  text('empty', '')
  text('quotes', 'say "hi" {x} <b> & \'q\' \\ ok')
  text('braces', '{ } < > &amp; &#x;')
  text('trailing newline', 'a\n')
  text('spaces', '  two  spaces  ')
  text('emoji', 'smile 😀 ok')
  text('cjk', '日本語のテキスト')
  text('bold part', 'Hello world', { styleRuns: runs([[0, 5, { fontWeight: 700 }]]) as never })
  text('weights', 'abcdef', { styleRuns: runs([[0, 2, { fontWeight: 500 }], [2, 2, { fontWeight: 600 }], [4, 2, { fontWeight: 800 }]]) as never })
  text('italic part', 'Hello world', { styleRuns: runs([[6, 5, { italic: true }]]) as never })
  text('sized', 'Hello world', { styleRuns: runs([[0, 1, { fontSize: 30 }], [1, 4, { fontSize: 16 }]]) as never })
  text('font family', 'Hello world', { styleRuns: runs([[0, 5, { fontFamily: 'Roboto' }]]) as never })
  text('colored', 'Hello world', { styleRuns: runs([[0, 5, { fills: [red] }], [6, 5, { fills: [blue] }]]) as never })
  text('two fills', 'Hello world', { styleRuns: runs([[0, 5, { fills: [red, blue] }]]) as never })
  text('no fills run', 'Hello world', { styleRuns: runs([[0, 5, { fills: [] }]]) as never })
  text('spacing', 'Hello world', { styleRuns: runs([[0, 5, { letterSpacing: { unit: 'PIXELS', value: 2 } }, ], [6, 5, { letterSpacing: { unit: 'PERCENT', value: 10 } }]]) as never })
  text('line heights', 'Hello world', { styleRuns: runs([[0, 5, { lineHeight: { unit: 'PIXELS', value: 30 } }], [6, 5, { lineHeight: { unit: 'PERCENT', value: 120 } }]]) as never })
  text('line height auto', 'Hello world', { styleRuns: runs([[0, 5, { lineHeight: null }]]) as never })
  text('decoration', 'Hello world', { styleRuns: runs([[0, 5, { textDecoration: 'UNDERLINE' }], [6, 5, { textDecoration: 'STRIKETHROUGH', textDecorationStyle: 'DOTTED', textDecorationThickness: 2, textUnderlineOffset: 1, textDecorationSkipInk: false }]]) as never })
  text('decoration fills', 'Hello world', { styleRuns: runs([[0, 5, { textDecorationFills: [red] }]]) as never })
  text('features', 'Hello world', { styleRuns: runs([[0, 5, { fontFeatures: [{ tag: 'LIGA', enabled: true }], fontVariations: [{ axis: 'wght', value: 450 }], textLanguage: 'en' }]]) as never })
  text('case', 'Hello world', { styleRuns: runs([[0, 5, { textCase: 'UPPER' }], [6, 5, { textCase: 'TITLE' }]]) as never })
  text('link', 'Hello world', { styleRuns: runs([[0, 5, { hyperlink: { type: 'URL', value: 'https://example.com/?a=1&b="2"' } }]]) as never })
  text('node link', 'Hello world', { styleRuns: runs([[0, 5, { hyperlink: { type: 'NODE', value: '0:1' } }]]) as never })
  text('same as text', 'Hello world', { fontSize: 20, styleRuns: runs([[0, 5, { fontSize: 20 }], [5, 3, { fontSize: 12 }]]) as never })
  text('overlapping', 'abcdefgh', { styleRuns: runs([[0, 5, { fontWeight: 700 }], [3, 5, { italic: true }]]) as never })
  text('run past end', 'abc', { styleRuns: runs([[1, 50, { fontWeight: 700 }]]) as never })
  text('run before start', 'abc', { styleRuns: runs([[-2, 3, { fontWeight: 700 }]]) as never })
  text('run empty', 'abc', { styleRuns: runs([[1, 0, { fontWeight: 700 }]]) as never })
  text('adjacent equal runs', 'abcdef', { styleRuns: runs([[0, 3, { fontWeight: 700 }], [3, 3, { fontWeight: 700 }]]) as never })
  text('all styled', 'abc', { styleRuns: runs([[0, 3, { fontWeight: 700, italic: true }]]) as never })
  text('lines styled', 'one\ntwo', { styleRuns: runs([[2, 3, { fontWeight: 700 }]]) as never })
  const para = (content: string, paragraphs: object[], fields: Partial<SceneNode> = {}) =>
    text(`paragraphs ${content.slice(0, 8)} ${paragraphs.length}`, content, { textParagraphs: paragraphs as never, ...fields })
  const plain = { listType: 'NONE', indentation: 0 }
  para('a\nb\nc', [{ listType: 'UNORDERED', indentation: 1 }, { listType: 'ORDERED', indentation: 2 }, plain])
  para('a\nb\nc', [{ listType: 'UNORDERED', indentation: 3 }, { listType: 'ORDERED', indentation: 9 }, { listType: 'ORDERED', indentation: 1 }])
  para('a\nb', [{ listType: 'ORDERED', indentation: 1, paragraphSpacing: 12 }, { listType: 'NONE', indentation: 0, listSpacing: 3, paragraphIndent: 8 }])
  para('a\nb', [{ listType: 'NONE', indentation: 0, paragraphSpacing: 4 }], { paragraphSpacing: 4 })
  para('a\nb', [{ listType: 'NONE', indentation: 0, paragraphSpacing: 4 }], { paragraphSpacing: 9 })
  para('a\nb', [{ listType: 'NONE', indentation: 0, listSpacing: 4, paragraphIndent: 2 }], { listSpacing: 4, paragraphIndent: 3 })
  para('a\nb', [plain, plain])
  para('a\nb', [])
  para('a', [{ listType: 'UNORDERED', indentation: 1 }])
  para('', [{ listType: 'UNORDERED', indentation: 1 }])
  para('a\n', [{ listType: 'UNORDERED', indentation: 1 }, { listType: 'UNORDERED', indentation: 1 }])
  para('first\nsecond', [{ listType: 'UNORDERED', indentation: 1 }, plain], { styleRuns: runs([[0, 5, { fontWeight: 700 }], [6, 3, { fills: [red] }]]) as never })
  para('first\nsecond', [plain, { listType: 'ORDERED', indentation: 2 }], { styleRuns: runs([[3, 6, { italic: true, hyperlink: { type: 'URL', value: 'x' } }]]) as never })
  para('x\ny', [{ listType: 'ORDERED', indentation: 1, paragraphSpacing: 0 }], { paragraphSpacing: 5 })
  return graph
}

/** Connectors between layers named alike, so `refName` has numbers to take. */
function scopes() {
  const { graph, page } = fresh(111)
  const card = (name: string, x: number, parent = page.id) => graph.createNode('FRAME', parent, { name, x, y: 0, width: 100, height: 60 })
  const a = card('Card', 0)
  const b = card('Card', 300)
  const c = card('Card One', 600)
  const d = card('card-1', 900)
  const e = card('card 1', 1200)
  const f = card('日本語', 1500)
  const g2 = card('日本語', 1800)
  const h = card('123', 2100)
  const i = card('123', 2400)
  const j = card('', 2700)
  const k = card('', 3000)
  const l = card('Solo', 3300)
  const m = card('class', 3600)
  const n = card('class', 3900)
  const o = card('constructor', 4200)
  const p = card('constructor', 4500)
  const q = card('toString', 4800)
  const r = card('__proto__', 5100)
  const s = card('HTTPServer', 5400)
  const t = card('HTTPServer', 5700)
  const u = card('card1', 6000)
  const v = card('Card1', 6300)
  const group = card('group', 0)
  const inner = card('Card', 0, group.id)
  const all = [a, b, c, d, e, f, g2, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, inner]
  all.forEach((x, index) => {
    const y = all[(index + 1) % all.length]
    createConnector(graph, page.id, { start: boundEndpoint(x.id), end: boundEndpoint(y.id) }, {})
  })
  createConnector(graph, group.id, { start: boundEndpoint(a.id), end: boundEndpoint(inner.id) }, {})
  createConnector(graph, page.id, { start: freeEndpoint(0, 0), end: boundEndpoint(l.id) }, {})
  return graph
}

graphs.push(paddedFrames(), stickies(), shapes(), connectors(), icons(), paints(), layers(), texts(), richTexts(), scopes(), components())

// ---- 2b. text styles: font settings and decorations, read on text nodes ----------------------
script([{ op: 'fontWeightValue' }])
script([{ op: 'fontWeightValue', weight: '700' }])
for (const weight of [100, 400, 500, 600, 700, 800, 0, -1, 500.5, 1e21])
  script([{ op: 'fontWeightValue', weight }])
script([{ op: 'collectFontSettingProps' }])
script([{ op: 'collectFontSettingProps', style: [] }])
script([{ op: 'collectDecorationProps', style: {}, id: 'nope' }])
script([{ op: 'collectDecorationProps', style: 3, id: '0:1' }])
script([{ op: 'collectDecorationProps', style: {}, id: '0:1', profile: 'cmyk' }])
script([{ op: 'collectDecorationProps', style: {}, id: '0:1' }])

const SOLID = { type: 'SOLID', color: { r: 0.2, g: 0.4, b: 0.6, a: 1 }, opacity: 1, visible: true }
const GRADIENT = {
  type: 'GRADIENT_LINEAR',
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 0.5,
  visible: true,
  blendMode: 'OVERLAY',
  gradientStops: [{ color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 }, { color: { r: 0, g: 0, b: 1, a: 0.5 }, position: 1 }],
  gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
}
const STYLES: Array<[string, Record<string, unknown>]> = [
  ['empty', {}],
  ['solid', { textDecorationStyle: 'SOLID' }],
  ['dotted', { textDecorationStyle: 'DOTTED' }],
  ['wavy', { textDecorationStyle: 'WAVY' }],
  ['unknown style', { textDecorationStyle: 'BOGUS' }],
  ['lowercase style', { textDecorationStyle: 'wavy' }],
  ['null style', { textDecorationStyle: null }],
  ['no fills', { textDecorationFills: [] }],
  ['one fill', { textDecorationFills: [SOLID] }],
  ['two fills', { textDecorationFills: [SOLID, GRADIENT] }],
  ['gradient fill', { textDecorationFills: [GRADIENT] }],
  ['null fills', { textDecorationFills: null }],
  ['fills 5', { textDecorationFills: 5 }],
  ['null first fill', { textDecorationFills: [null] }],
  ['thickness', { textDecorationThickness: 3 }],
  ['thickness null', { textDecorationThickness: null }],
  ['thickness 0', { textDecorationThickness: 0 }],
  ['offset', { textUnderlineOffset: -2.5 }],
  ['offset null', { textUnderlineOffset: null }],
  ['skip ink', { textDecorationSkipInk: false }],
  ['skip ink null', { textDecorationSkipInk: null }],
  ['everything', { textDecorationStyle: 'WAVY', textDecorationFills: [SOLID], textDecorationThickness: 2, textUnderlineOffset: null, textDecorationSkipInk: true }],
  ['features', { fontFeatures: [{ tag: 'LIGA', enabled: true }, { tag: 'tnum', enabled: false }] }],
  ['features numeric tags', { fontFeatures: [{ tag: '1234', enabled: true }, { tag: 'ss01', enabled: true }, { tag: '0007', enabled: false }] }],
  ['features repeated', { fontFeatures: [{ tag: 'LIGA', enabled: true }, { tag: 'liga', enabled: false }] }],
  ['features empty', { fontFeatures: [] }],
  ['features null', { fontFeatures: null }],
  ['features string', { fontFeatures: 'x' }],
  ['features bad tag', { fontFeatures: [{ tag: 5, enabled: true }] }],
  ['features missing enabled', { fontFeatures: [{ tag: 'LIGA' }] }],
  ['features null item', { fontFeatures: [null] }],
  ['variations', { fontVariations: [{ axis: 'wght', value: 700 }, { axis: 'wdth', value: 87.5 }] }],
  ['variations numeric axis', { fontVariations: [{ axis: 5, value: 1 }, { axis: 'a', value: 2 }] }],
  ['variations empty', { fontVariations: [] }],
  ['variations object', { fontVariations: {} }],
  ['variations null item', { fontVariations: [null] }],
  ['language', { textLanguage: 'en' }],
  ['language null', { textLanguage: null }],
  ['language empty', { textLanguage: '' }],
  ['all settings', { fontFeatures: [{ tag: 'LIGA', enabled: true }], fontVariations: [{ axis: 'wght', value: 300 }], textLanguage: 'tr' }]
]
{
  const graph = graphs[5]
  const snapshot = load(graph)
  const texts = [...graph.nodes.values()].filter((node) => node.type === 'TEXT')
  for (const [index, text] of [0, 1, 2, 5, 9].map((at) => [at, texts[at]] as const)) {
    for (const profile of index === 0 ? [undefined, 'display-p3', 'srgb'] : [undefined])
      script([
        snapshot,
        ...STYLES.flatMap(([, style]) => [
          { op: 'collectDecorationProps', id: text.id, style, ...(profile ? { profile } : {}) },
          ...(profile === undefined ? [{ op: 'collectFontSettingProps', style }] : [])
        ])
      ])
  }
}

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

// ---- 2d. variables: bound layers read with the default and the declared export -----------------
{
  const { graph, ids } = variableLayers()
  const base = [load(graph), ...tables(graph)]
  const nodes = [...graph.nodes.values()]
  const tops = graph.getChildren(ids.page).map((node) => node.id)
  const exports: Array<Record<string, unknown>> = [{}, { declare: false }, { declare: true, rootIds: [ids.page] }, { declare: true, rootIds: [] }, { declare: true, rootIds: tops.slice(0, 3) }]
  for (const spec of exports) {
    script([...base, ...nodes.map((node) => ({ op: 'collectProps', id: node.id, ...spec }))])
    const calls = [
      ...ids.variables.map((variable) => ({ variable })),
      { variable: 'nope' },
      ...[...graph.variableCollections.values()].flatMap((collection) => collection.modes.map((mode) => ({ mode: [collection.id, mode.modeId] }))),
      { mode: ['nope', 'nope'] },
      { mode: [ids.theme, 'nope'] }
    ]
    script([...base, { op: 'variableExportCalls', calls, ...spec }])
  }
  // The state, binding and mode readers over props the export would already have written.
  const PROPS: Array<unknown[]> = [
    [],
    [['p', 8]],
    [['px', 4], ['py', 8]],
    [['pt', 8], ['pb', 8]],
    [['rounded', 6]],
    [['rounded', 6], ['w', 'fill']],
    [['w', 'fill'], ['h', 120]],
    [['w', 200], ['h', 100], ['gap', 4], ['opacity', 0.5]],
    [['bg', '#FFFFFF'], ['stroke', '#000000']],
    [['bg', { $helper: 'linearGradient', args: [] }]],
    [['fontSize', 12], ['size', 12], ['color', '#000000']],
    [['strokeWidth', 2], ['gap', 3], ['rowGap', 1], ['columnGap', 2]]
  ]
  const bound = nodes.filter((node) => Object.keys(node.boundVariables).length > 0 || Object.keys(node.variableModes).length > 0)
  for (const props of PROPS) {
    for (const spec of [{}, { declare: true, rootIds: [ids.page] }])
      script([...base, ...bound.flatMap((node) => ['collectStateProps', 'collectBindingProps', 'collectModeProps'].map((op) => ({ op, id: node.id, props, ...spec })))])
  }
  // The handles `variables/graph.ts` finds variables, collections and modes through.
  const collectionList = [...graph.variableCollections.values()]
  const variableList = [...graph.variables.values()]
  const collectionNames = ['Theme', 'Density', 'Other', 'Twin', 'Nothing', '', ...collectionList.map((item) => item.name), ...collectionList.map((item) => item.id)]
  script([...base, ...collectionNames.map((name) => ({ op: 'collectionNamed', name }))])
  const variableHandles: unknown[] = []
  for (const variable of variableList) {
    variableHandles.push({ $var: variable.name }, { $var: variable.id })
    for (const collection of collectionList.slice(0, 8)) {
      variableHandles.push({ $var: variable.name, collection: collection.name }, { $var: variable.name, collection: { name: collection.name } }, { $var: variable.id, collection: collection.id })
    }
    variableHandles.push({ $var: variable.name, collection: '' }, { $var: variable.name, collection: 'Nothing' }, { $var: variable.name, collection: { name: 'Twin', modes: [] } })
  }
  variableHandles.push({ $var: 'Surface' }, { $var: 'Nothing' }, { $var: '' }, { $var: 'Pad', collection: 'Twin' }, { $var: 'Tint', collection: 'Twin' }, { $var: 'Gone' }, { $var: 'Gone', collection: 'Density' }, { $var: 'v1' }, { $var: 'v1', collection: '' })
  for (let i = 0; i < variableHandles.length; i += 60) {
    const chunk = variableHandles.slice(i, i + 60)
    script([...base, ...chunk.flatMap((variable) => [{ op: 'resolveVariableId', variable }, { op: 'requireVariableId', variable }])])
  }
  const modeHandles: unknown[] = []
  for (const collection of collectionList) {
    for (const mode of [...collection.modes.map((item) => item.name), 'Nothing', '']) {
      modeHandles.push({ $mode: mode, collection: collection.name }, { $mode: mode, collection: collection.id }, { $mode: mode, collection: { name: collection.name } })
    }
  }
  modeHandles.push({ $mode: 'Dark', collection: 'Nothing' }, { $mode: 'Dark', collection: { name: 'Nothing' } }, { $mode: 'Dark', collection: 'Twin' }, { $mode: 'Dark', collection: { name: 'Twin' } }, { $mode: 'Dark', collection: '' })
  script([...base, ...modeHandles.map((value) => ({ op: 'variableModes', value }))])
  script([...base, ...modeHandles.slice(0, 40).map((value) => ({ op: 'variableModes', value: [value, modeHandles[7], modeHandles[3]] }))])
  const dark = { $mode: 'Dark', collection: 'Theme' }
  const comfy = { $mode: 'Comfortable', collection: 'Density' }
  script([
    ...base,
    { op: 'variableModes' },
    { op: 'variableModes', value: [] },
    { op: 'variableModes', value: [dark, comfy] },
    { op: 'variableModes', value: [comfy, dark, { $mode: 'Light', collection: 'Theme' }] },
    { op: 'variableModes', value: [dark, 'Dark'] },
    { op: 'variableModes', value: 'Dark' },
    { op: 'variableModes', value: null },
    { op: 'variableModes', value: 5 },
    { op: 'variableModes', value: [{ name: 'Dark', collection: 'Theme' }] },
    { op: 'variableModes', value: { $mode: 'Dark', collection: 'Theme', extra: 1 } },
    { op: 'variableModes', value: [[dark]] },
    { op: 'variableModes', value: { $mode: 'Dark' } },
    { op: 'variableModes', value: { $mode: 5, collection: 'Theme' } },
    { op: 'variableModes', value: { $mode: 'Dark', collection: 5 } },
    { op: 'variableModes', value: { $mode: 'Dark', collection: { name: 5 } } },
    { op: 'variableModes', value: { $mode: 'Dark', collection: {} } },
    { op: 'variableModes', value: [dark, { $var: 'Pad' }] },
    { op: 'variableModes', value: { $var: 'Pad', collection: 'Density' } },
    { op: 'resolveVariableId' },
    { op: 'resolveVariableId', variable: 'Pad' },
    { op: 'resolveVariableId', variable: {} },
    { op: 'resolveVariableId', variable: { $var: 5 } },
    { op: 'resolveVariableId', variable: { $var: 'Pad', collection: 5 } },
    { op: 'resolveVariableId', variable: { $var: 'Pad', collection: null } },
    { op: 'resolveVariableId', variable: { $var: 'Pad', collection: { name: 5 } } },
    { op: 'resolveVariableId', variable: { $mode: 'Dark', collection: 'Theme' } },
    { op: 'requireVariableId', variable: { name: 'Pad' } },
    { op: 'collectionNamed' },
    { op: 'collectionNamed', name: 5 }
  ])
  // Errors of the new operations.
  script([...base, { op: 'collectProps', id: '0:1', declare: 'yes' }])
  script([...base, { op: 'collectProps', id: '0:1', declare: true, rootIds: 'a' }])
  script([...base, { op: 'collectStateProps', id: nodes[2].id, props: 'a' }])
  script([...base, { op: 'collectStateProps', id: nodes[2].id, props: [1] }])
  script([...base, { op: 'collectStateProps', id: nodes[2].id, props: [['a']] }])
  script([...base, { op: 'collectBindingProps', id: 'nope' }])
  script([...base, { op: 'variableExportCalls' }])
  script([...base, { op: 'variableExportCalls', calls: [{ other: 1 }] }])
  script([...base, { op: 'variableExportCalls', calls: [{ mode: ['a'] }] }])
  script([...base, { op: 'variableExportCalls', calls: [], declare: null }])
  script([...base, { op: 'collectProps' }])
  script([...base, { op: 'collectProps', id: 'nope' }])
  script([{ op: 'collectModeProps', id: '0:1', declare: true, rootIds: ['nope'] }])
  const texty = nodes.find((node) => node.type === 'TEXT')?.id ?? '0:1'
  script([...base, { op: 'textChildren', id: texty }])
  script([...base, { op: 'textChildren', id: 'nope', depth: 0 }])
  script([...base, { op: 'textChildren', id: texty, depth: 'a' }])
  script([...base, { op: 'textChildren', id: texty, depth: 1, profile: 'cmyk' }])
  script([...base, { op: 'textChildren', id: texty, depth: 1, profile: 5 }])
  script([...base, { op: 'connectorExportScope', rootIds: [] }])
  script([...base, { op: 'connectorExportScope', rootIds: 'a', declare: true }])
  script([...base, { op: 'connectorExportScope', rootIds: [], declare: 1 }])
  script([...base, { op: 'connectorExportScope', rootIds: ['nope', ids.page, ids.page], declare: true }])
}

// ---- 2e. the helper and element names a handle must not take ----------------------------------
{
  const { graph, page } = fresh(95)
  const names = [...ELEMENT_NAMES, ...HELPER_NAMES, 'svg', 'React', 'default', 'class', 'await', 'NaN', 'undefined', 'arguments', 'eval', 'Infinity', 'vars', 'solid2', 'frame', 'text', 'Text']
  const frame = graph.createNode('FRAME', page.id, { name: 'owner', width: 10, height: 10 })
  const ids: string[] = []
  for (const name of names) {
    const collection = graph.createCollection(name)
    graph.renameMode(collection.id, collection.defaultModeId, name)
    graph.createMode(collection.id, name)
    graph.createMode(collection.id, `${name} ${name}`)
    const variable = graph.createVariable('v', 'FLOAT', collection.id)
    graph.updateVariable(variable.id, (target) => {
      target.valuesByMode[collection.defaultModeId] = 1
    })
    graph.bindVariable(frame.id, ids.length === 0 ? 'width' : ['height', 'itemSpacing', 'cornerRadius', 'opacity', 'strokeWeight', 'paddingTop', 'paddingLeft', 'paddingRight', 'paddingBottom'][ids.length % 9], variable.id)
    ids.push(variable.id)
  }
  const frames = names.map((name, i) => graph.createNode('FRAME', page.id, { name: `f${i}`, width: 10, height: 10 }))
  const calls = [...graph.variableCollections.values()].flatMap((collection) => [
    { variable: [...graph.variables.values()].find((v) => v.collectionId === collection.id)?.id ?? '' },
    ...collection.modes.map((mode) => ({ mode: [collection.id, mode.modeId] }))
  ])
  // One frame binds every variable, one field at a time, in several scripts of nine at a time.
  for (let from = 0; from < ids.length; from += 9) {
    const chunk = [...graph.variables.values()].slice(from, from + 9)
    const target = frames[from]
    const fields = ['width', 'height', 'itemSpacing', 'cornerRadius', 'opacity', 'strokeWeight', 'paddingTop', 'paddingLeft', 'paddingRight']
    chunk.forEach((variable, index) => graph.bindVariable(target.id, fields[index], variable.id))
  }
  const base = [load(graph), ...tables(graph)]
  script([...base, { op: 'variableExportCalls', calls, declare: true, rootIds: [page.id] }])
  script([...base, ...frames.filter((_, i) => i % 9 === 0).map((f) => ({ op: 'collectProps', id: f.id, declare: true, rootIds: [page.id] }))])
}

// ---- 2f. what the props of an element say about a component, and the sizes they set -----------
{
  const graph = components()
  const base = [load(graph)]
  const named = [...graph.nodes.values()].filter((node) => node.type === 'COMPONENT' || node.type === 'COMPONENT_SET')
  const refs: unknown[] = ['Button', 'Icon', 'Lonely', 'Card', 'Nothing', '', 'Size=S, State=On', ...named.map((node) => node.id), 'wrapper', 'inner']
  const calls: unknown[] = []
  for (const ref of refs) {
    for (const key of ['component', 'componentId', 'of']) {
      calls.push({ [key]: ref })
      calls.push({ [key]: ref, Size: 'L' })
      calls.push({ [key]: ref, Tone: 'b', Label: 'x' })
      calls.push({ [key]: ref, Kind: 'a' })
    }
  }
  calls.push({}, { component: null, of: 'Button' }, { component: undefined, componentId: 'Icon' }, { component: 5, of: 'Button' }, { of: 5 }, { of: { $ref: 'x' } }, { of: ['Button'] }, { of: true })
  calls.push({ component: null, componentId: null, of: 'Icon', Size: 'S' }, { of: 'Button', Missing: 1 }, { of: 'Icon', Tone: 'a', Size: 'L' })
  for (let i = 0; i < calls.length; i += 40)
    script([...base, ...calls.slice(i, i + 40).map((props) => ({ op: 'componentReferenceWarnings', props }))])
  script([...base, { op: 'componentReferenceWarnings' }])
  script([...base, { op: 'componentReferenceWarnings', props: [] }])
  script([...base, { op: 'componentReferenceWarnings', props: null }])
  script([...base, { op: 'componentPropNames', id: 'nope' }])
  script([...base, { op: 'componentPropNames' }])
  script([...base, ...[...graph.nodes.values()].map((node) => ({ op: 'componentPropNames', id: node.id }))])
}
{
  const layouts = [undefined, 'NONE', 'HORIZONTAL', 'VERTICAL', 'GRID', 'x', null, 5]
  const propsList: object[] = [
    {}, { w: 10 }, { h: 20 }, { width: 5, height: 6 }, { w: 'fill' }, { h: 'fill' }, { w: 'fill', h: 'fill' }, { width: 'fill' }, { w: null, width: 7 },
    { w: 'hug' }, { w: '10' }, { w: NaN }, { x: 1 }, { y: 2 }, { top: 3 }, { left: 4 }, { x: 1, left: 9 }, { y: 1, top: 9 }, { x: null }, { y: '5' },
    { position: 'absolute' }, { position: 'relative' }, { position: 'absolute', x: 1 }, { x: 0, y: 0 }, { w: 10, h: 'fill', x: 1, top: 2, left: 3, position: 'absolute' },
    { w: 'fill', x: 1 }, { rounded: 1 }, { cornerRadius: 3, w: 4 }, { w: 0 }, { h: -1 }, { w: Infinity }
  ]
  for (const parentLayout of layouts) {
    script(propsList.map((props) => ({ op: 'applySizeOverrides', props, ...(parentLayout === undefined ? {} : { parentLayout }) })))
  }
  script([{ op: 'applySizeOverrides' }])
  script([{ op: 'applySizeOverrides', props: 3, parentLayout: 'NONE' }])
  script([{ op: 'applySizeOverrides', props: [], parentLayout: 'NONE' }])
  const types = ['STAR', 'POLYGON', 'ELLIPSE', 'RECTANGLE', 'FRAME', 'LINE', 'star', '', 'VECTOR']
  const shapeProps: object[] = [
    {}, { pointCount: 5 }, { points: 6 }, { pointCount: 5, points: 6 }, { pointCount: '5', points: 7 }, { pointCount: null, points: 8 }, { points: '9' }, { pointCount: NaN },
    { innerRadius: 0.5 }, { innerRadius: '0.5' }, { pointCount: 4, innerRadius: 0.25 },
    { startAngle: 0 }, { endAngle: 90 }, { innerRadius: 0.3 }, { startAngle: 90, endAngle: 270 }, { startAngle: 45 }, { endAngle: 360 }, { startAngle: -30, endAngle: 30, innerRadius: 0.5 },
    { startAngle: '10' }, { startAngle: '10', endAngle: 20 }, { startAngle: null, endAngle: null, innerRadius: null }, { startAngle: 1e9, endAngle: -1e9 }, { startAngle: 0.1, innerRadius: 1.5 },
    { pointCount: 5, startAngle: 10 }
  ]
  for (const nodeType of types) script(shapeProps.map((props) => ({ op: 'shapeOverrides', nodeType, props })))
  script([{ op: 'shapeOverrides', props: {} }])
  script([{ op: 'shapeOverrides' }])
  script([{ op: 'shapeOverrides', nodeType: 'STAR' }])
  script([{ op: 'shapeOverrides', nodeType: 'STAR', props: 'x' }])
  script([{ op: 'shapeOverrides', nodeType: 7, props: {} }])
}

// ---- 2g. the state and stroke props of a layer ------------------------------------------------
{
  const states: object[] = [
    {}, { visible: true }, { visible: false }, { visible: 'yes' }, { locked: true }, { locked: 0 }, { visible: false, locked: true },
    { constraints: {} }, { constraints: { horizontal: 'min' } }, { constraints: { vertical: 'SCALE' } }, { constraints: { horizontal: 'Stretch', vertical: 'center' } },
    { constraints: { horizontal: 'left', vertical: 7 } }, { constraints: [] }, { constraints: 'min' }, { constraints: null }, { constraints: { horizontal: 'max', vertical: 'max', extra: 1 } },
    { minW: 10 }, { maxW: 100 }, { minH: 0 }, { maxH: 50.5 }, { minW: '10' }, { minW: null }, { maxH: -5 }, { minW: 1, maxW: 2, minH: 3, maxH: 4 },
    { mask: true }, { mask: false }, { mask: 'alpha' }, { mask: 'LUMINANCE' }, { mask: 'Vector' }, { mask: 'blur' }, { mask: 1 }, { mask: null }, { mask: [] },
    { visible: false, constraints: { horizontal: 'max' }, minW: 5, mask: 'vector', locked: true }
  ]
  script(states.map((props) => ({ op: 'applyStateOverrides', props })))
  script([{ op: 'applyStateOverrides' }])
  script([{ op: 'applyStateOverrides', props: [] }])
  script([{ op: 'applyStateOverrides', props: 'x' }])
  const RGB = { r: 1, g: 0.5, b: 0, a: 1 }
  const strokes: object[] = [
    {}, { stroke: '#ff0000' }, { stroke: 'red' }, { stroke: 'rgb(10, 20, 30)' }, { stroke: 'oklch(0.7 0.1 200)' }, { stroke: 'not a color' }, { stroke: '' }, { stroke: 'rgba(0,0,0,0.5)' },
    { stroke: RGB }, { stroke: { r: 1, a: 0.5 } }, { stroke: { r: 1 } }, { stroke: 5 }, { stroke: null }, { stroke: true },
    { border: '#00f' }, { borderColor: '#0f0' }, { stroke: '#f00', border: '#00f' }, { stroke: null, border: '#00f' },
    { stroke: '#f00', strokeWidth: 3 }, { stroke: '#f00', borderWidth: 4 }, { stroke: '#f00', strokeWidth: 3, borderWidth: 4 }, { stroke: '#f00', strokeWidth: null, borderWidth: 4 }, { stroke: '#f00', strokeWidth: 'thick' },
    { stroke: '#f00', strokeAlign: 'center' }, { stroke: '#f00', strokeAlign: 'OUTSIDE' }, { stroke: '#f00', strokeAlign: 'middle' }, { stroke: '#f00', strokeAlign: 3 },
    { stroke: '#f00', strokeDash: [4, 2] }, { stroke: '#f00', strokeDash: [4, 'x', 2] }, { stroke: '#f00', strokeDash: ['a'] }, { stroke: '#f00', strokeDash: [] }, { stroke: '#f00', strokeDash: 4 },
    { stroke: '#f00', dashPattern: [5, 5] }, { stroke: '#f00', dashPattern: [5, 5], strokeDash: [1, 1] }, { stroke: '#f00', dashPattern: [5], strokeDash: 'x' }, { dashPattern: [3, 3] }, { dashPattern: 'x' }, { dashPattern: [] },
    { strokeCap: 'round' }, { strokeCap: 'ARROW_LINES' }, { strokeCap: 'arrow' }, { strokeCap: 3 }, { strokeJoin: 'bevel' }, { strokeJoin: 'MITER' }, { strokeJoin: 'sharp' }, { strokeCap: 'square', strokeJoin: 'round' },
    { strokeWeights: {} }, { strokeWeights: { top: 1 } }, { strokeWeights: { top: 1, right: 2, bottom: 3, left: 4 } }, { strokeWeights: { top: '1', left: null } }, { strokeWeights: [] }, { strokeWeights: 3 }, { strokeWeights: null }, { strokeWeights: [1, 2] },
    { strokes: [] }, { strokes: [{ color: '#f00' }] }, { strokes: [{ color: RGB, opacity: 0.3, weight: 2, align: 'center', dash: [1, 2], cap: 'round', join: 'bevel', visible: false }] },
    { strokes: [{ color: '#f00' }, { color: 'blue', weight: 5 }, { color: 3 }, { nope: 1 }, null, 'x', [], { color: { r: 0, a: 1 } }] },
    { strokes: [{ color: '#f00', opacity: 'x' }, { color: '#0f0', opacity: 0 }, { color: RGB, opacity: null }, { color: { r: 1, a: 0.25 } }] },
    { strokes: [{ color: '#f00', visible: null, weight: null, align: null }, { color: '#f00', visible: 0, weight: 0, align: 'inside' }] },
    { strokes: [{ color: '#f00' }, { color: '#0f0', dash: [9] }, { color: '#00f', dash: 'x' }, { color: '#000', dash: null }], dashPattern: [7, 7] },
    { strokes: [{ color: '#f00', cap: 'nope', join: 7 }], strokeCap: 'round', strokeJoin: 'bevel' },
    { strokes: [{ color: '#f00' }], stroke: '#00f', strokeWidth: 9 }, { strokes: 'x', stroke: '#00f' }, { strokes: null, stroke: '#0f0', strokeWidth: 2 }, { strokes: {}, stroke: '#0f0' },
    { stroke: '#f00', strokeWidth: 2, strokeAlign: 'center', strokeDash: [3, 1], strokeCap: 'round', strokeJoin: 'round', strokeWeights: { top: 1, left: 2 }, dashPattern: [1] }
  ]
  for (const profile of [undefined, 'srgb', 'display-p3'])
    script(strokes.map((props) => ({ op: 'applyStrokeOverrides', props, ...(profile ? { profile } : {}) })))
  script([{ op: 'applyStrokeOverrides' }])
  script([{ op: 'applyStrokeOverrides', props: [] }])
  script([{ op: 'applyStrokeOverrides', props: {}, profile: 'cmyk' }])
  script([{ op: 'applyStrokeOverrides', props: {}, profile: 3 }])
}

// ---- 2h. fills and the text details of a layer ------------------------------------------------
{
  const fills: unknown[] = [
    '#ff0000', 'red', 'rgb(1,2,3)', 'oklch(0.5 0.1 100)', 'nope', '', { r: 1, g: 0, b: 0, a: 1 }, { r: 1, g: 0, b: 0, a: 0.5 }, { r: 'x', g: 0, b: 0, a: 1 }, { r: 1, g: 0, b: 0 }, 5, null, true, [], {},
    { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, visible: true },
    { type: 'SOLID', color: '#fff', visible: false, opacity: 0.5 },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: [[1, 0, 0], [0, 1, 0]] },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 } },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: [[1, 0, 0]] },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: [[1, 0, 0, 9], [0, 1, 0]] },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: { m00: 1 } },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0, m20: 0 } },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: 'x' },
    { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, visible: true, gradientTransform: [['a', 0, 0], [0, 1, 0]] },
    { type: 'IMAGE', color: '#000', visible: true, imageTransform: [[2, 0, 0], [0, 2, 0]], gradientTransform: null },
    { type: 'IMAGE', color: '#000', visible: true, imageTransform: [[2, 0, 0], [0, 2, 0]], gradientTransform: [[1, 0, 0]] },
    { type: 'IMAGE', color: '#000', visible: true, imageTransform: 7 },
    { type: 'SOLID', color: 1 }, { type: 1, color: 2, visible: 3 }
  ]
  for (const profile of [undefined, 'display-p3'])
    script(fills.map((value) => ({ op: 'fillFromValue', value, ...(profile ? { profile } : {}) })))
  script([{ op: 'fillFromValue' }])
  script([{ op: 'fillFromValue', value: '#fff', profile: 'cmyk' }])
  const RED = { r: 1, g: 0, b: 0, a: 1 }
  const details: object[] = [
    {}, { textDecorationStyle: 'wavy' }, { textDecorationStyle: 'DOTTED' }, { textDecorationStyle: 'zigzag' }, { textDecorationStyle: 3 },
    { textDecorationColor: '#f00' }, { textDecorationColor: 'currentColor' }, { textDecorationColor: 'CURRENTCOLOR' }, { textDecorationColor: 'currentcolour' }, { textDecorationColor: RED }, { textDecorationColor: { type: 'SOLID', color: RED, visible: true } },
    { textDecorationColor: 5 }, { textDecorationColor: null }, { textDecorationColor: {} }, { textDecorationColor: { r: 1 } }, { textDecorationColor: [] }, { textDecorationColor: 'nope' },
    { textDecorationColor: { type: 'IMAGE', color: RED, visible: true, imageTransform: 'bad' } },
    { textDecorationThickness: 2 }, { textDecorationThickness: 'auto' }, { textDecorationThickness: 'thick' }, { textDecorationThickness: null }, { textDecorationThickness: Infinity === 1 ? 1 : -3.5 },
    { textUnderlineOffset: 3 }, { textUnderlineOffset: 'auto' }, { textUnderlineOffset: [] }, { textDecorationSkipInk: false }, { textDecorationSkipInk: 'no' },
    { fontFeatures: {} }, { fontFeatures: { liga: true } }, { fontFeatures: { liga: true, TNUM: false } }, { fontFeatures: { liga: true, LIGA: false } }, { fontFeatures: { 'li ga': true } }, { fontFeatures: { lig: true } }, { fontFeatures: { ligaa: true } },
    { fontFeatures: { liga: 1 } }, { fontFeatures: [] }, { fontFeatures: 'x' }, { fontFeatures: null }, { fontFeatures: { '1234': true, abcd: false, '0001': true } }, { fontFeatures: { 'é123': true } }, { fontFeatures: { '    ': true } },
    { fontVariations: {} }, { fontVariations: { wght: 450 } }, { fontVariations: { wght: 450, wdth: 90.5, '1234': 1 } }, { fontVariations: { wght: '450' } }, { fontVariations: { wght: NaN } }, { fontVariations: { weight: 1 } }, { fontVariations: [] },
    { lang: 'en' }, { lang: '  en-US  ' }, { lang: '' }, { lang: '   ' }, { lang: null }, { lang: 5 },
    { fontOpticalSizing: 'auto' }, { fontOpticalSizing: 'none' }, { fontOpticalSizing: 'AUTO' }, { fontOpticalSizing: true },
    { paragraphSpacing: 8 }, { listSpacing: 2 }, { paragraphIndent: 12 }, { paragraphSpacing: '8' }, { listSpacing: null }, { hangingList: true }, { hangingList: 1 },
    { textDecorationStyle: 'solid', textDecorationColor: '#00f', textDecorationThickness: 'auto', textUnderlineOffset: 1, textDecorationSkipInk: true, fontFeatures: { kern: true }, fontVariations: { wght: 500 }, lang: 'fr', fontOpticalSizing: 'none', paragraphSpacing: 1, listSpacing: 2, paragraphIndent: 3, hangingList: false },
    { textDecorationThickness: 'x', fontFeatures: { liga: 1 }, lang: 5, hangingList: 'y' },
    { unknown: 1, textDecorationStyle: 'solid' }
  ]
  for (const profile of [undefined, 'display-p3'])
    script(details.map((props) => ({ op: 'applyTextDetailOverrides', props, ...(profile ? { profile } : {}) })))
  script([{ op: 'applyTextDetailOverrides' }])
  script([{ op: 'applyTextDetailOverrides', props: 'x' }])
  script([{ op: 'applyTextDetailOverrides', props: [] }])
  script([{ op: 'applyTextDetailOverrides', props: {}, profile: 'cmyk' }])
}

// ---- 2i. the property values an <Instance> is given -------------------------------------------
{
  const graph = components()
  const nodes = [...graph.nodes.values()]
  const instances = nodes.filter((node) => node.type === 'INSTANCE')
  const base = [load(graph)]
  const named = (name: string) => nodes.find((node) => node.name === name && node.type === 'INSTANCE')
  const inputs: unknown[] = [
    {}, { Label: 'Hi' }, { Label: 5 }, { Label: true }, { Disabled: true }, { Disabled: 'false' }, { Disabled: 'maybe' }, { Disabled: 1 },
    { Heading: 'Hello' }, { Show: false }, { Show: 'x' }, { Glyph: 'Icon' }, { Glyph: 'Nothing' }, { Glyph: 'Button' }, { Glyph: nodes.find((n) => n.name === 'Icon')?.id },
    { c1: 'by id' }, { Heading: 'a', Show: true, Glyph: 'Icon' }, { Dup: 'x' }, { c4: 'x', c5: 'y' }, { Nope: 'x' }, { Size: 'L' }, { Title: 'x' },
    { Heading: null }, { Heading: [] }, { Heading: { a: 1 } }, { Action: { Label: 'Save' } }, { Action: { Label: 'Save', Disabled: true } }, { Action: {} }, { Action: { Nope: 1 } }, { Action: { Label: [] } },
    { Action: { Size: 'L' } }, { Deep: { Kind: 'x' } }, { Sized: { Size: 'L' } }, { Sized: { Size: 'S' } }, { Sized: { Size: 'XL' } }, { Sized: { Title: 't' } }, { Sized: { Size: 'L', Title: 'x' } }, { Sized: { State: 'Off' } }, { Sized: { State: 'On', Size: 'L' } }, { Sized: { Size: 5 } }, { Sized: 'x' }, { Sized: {} }, { Glyph: 'Icon', Action: { Label: 'x' } }, { Glyph: 3 }, { name: 'x', Heading: 'ok' }, { w: 5, Label: 'ok' }, { key: 1, ref: 2, of: 3, text: 'x', visible: true }
  ]
  const lists = [instances.slice(0, 6), []]
  for (const id of instances.map((node) => node.id)) {
    script([...base, ...inputs.map((props) => ({ op: 'assignNamedProperties', id, props })), { op: 'collectProps', id }])
    script([...base, ...inputs.map((input) => ({ op: 'assignComponentProperties', id, input })), { op: 'collectProps', id }])
    script([...base, { op: 'assignComponentProperties', id }, { op: 'assignComponentProperties', id, input: 'x' }, { op: 'assignComponentProperties', id, input: [] }, { op: 'assignComponentProperties', id, input: { a: [] } }, { op: 'assignComponentProperties', id, input: { a: null } }])
    script([...base, { op: 'exposeInstance', id }])
  }
  void lists; void named
  const cardInstance = nodes.find((node) => node.type === 'INSTANCE' && node.name === 'Card')
  if (cardInstance) {
    const alone = [{ Sized: { Size: 'L' } }, { Sized: { Size: 'S' } }, { Sized: { Size: 'XL' } }, { Sized: { Title: 't' } }, { Sized: { Size: 'L', Title: 'x' } }, { Sized: { State: 'Off' } }, { Sized: { State: 'On', Size: 'L' } }, { Sized: { Size: 5 } }, { Sized: {} }, { Sized: { Size: 'L' }, Action: { Label: 'z' } }, { Action: { Label: 'z', Disabled: false } }]
    for (const input of alone) {
      script([...base, { op: 'assignComponentProperties', id: cardInstance.id, input }, { op: 'collectProps', id: cardInstance.id }])
      script([...base, { op: 'assignNamedProperties', id: cardInstance.id, props: input }])
    }
  }
  for (const node of nodes) script([...base, { op: 'exposeInstance', id: node.id }])
  script([...base, { op: 'exposeInstance' }])
  script([...base, { op: 'exposeInstance', id: 'nope' }])
  script([...base, { op: 'assignNamedProperties', id: 'nope', props: {} }])
  script([...base, { op: 'assignNamedProperties', id: instances[0]?.id }])
  script([...base, { op: 'assignNamedProperties', id: instances[0]?.id, props: [] }])
  script([...base, { op: 'assignComponentProperties', id: 'nope', input: {} }])
  // Every name the props skip, as an instance property of that name.
  const skipped = DESIGN_JSX_SUPPORTED_PROPERTY_NAMES
  const { graph: g2, page: p2 } = fresh(131)
  const comp = g2.createNode('COMPONENT', p2.id, { name: 'Many', width: 10, height: 10 })
  g2.updateNode(comp.id, { componentPropertyDefinitions: [...skipped.map((name, index) => ({ id: `m${index}`, name, type: 'TEXT', defaultValue: 'd' })), { id: 'mx', name: 'Extra', type: 'TEXT', defaultValue: 'd' }] as never })
  g2.createNode('TEXT', comp.id, { name: 'label', text: 'd' })
  const many = g2.createInstance(comp.id, p2.id, {})
  script([load(g2), { op: 'assignNamedProperties', id: many.id, props: Object.fromEntries([...skipped.map((name) => [name, 'v']), ['Extra', 'e']]) }, { op: 'collectProps', id: many.id }])
  script([load(g2), { op: 'assignNamedProperties', id: many.id, props: Object.fromEntries(skipped.map((name) => [name, { a: 1 }])) }])
  for (const name of skipped.slice(0, 160)) script([load(g2), { op: 'assignNamedProperties', id: many.id, props: { [name]: 'only' } }])
}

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
