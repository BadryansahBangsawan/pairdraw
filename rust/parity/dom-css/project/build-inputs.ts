/**
 * Writes the recording inputs of `dom-css-project-rs` (`rust/parity/dom-css/project.ts`) as JSON
 * lines on stdout: S1 op scripts that build a graph and ask for its projection, hand cases per
 * branch and per decline, fixed-seed random trees (`generate.ts`) and the fixture documents'
 * pages, cut to the ported subset.
 *
 *     bun rust/parity/dom-css/project/build-inputs.ts > rust/parity/dom-css/project/inputs.jsonl
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'

import { encode } from '../../scene-graph/core/codec.ts'
import { runProjectScript } from '../project.ts'
import { generateScripts, supported } from './generate.ts'
const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runProjectScript', args: [JSON.stringify(ops)] }))

const PAGE = '0:2'
const frame = (id: number, overrides: Record<string, unknown> = {}, parent = PAGE, type = 'FRAME') => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const project = (nodeIds: string[], options: Record<string, unknown> = {}) => ({
  op: 'sceneNodesToDesignDocument',
  nodeIds,
  tokens: false,
  ...options
})

const RED = { r: 1, g: 0, b: 0, a: 1 }
const INK = { r: 0.07, g: 0.09, b: 0.15, a: 1 }

// ---- the rest of `export/projection.ts` --------------------------------------------------
// `paintsSomething`, `designNodeDraws` and `sceneGraphToDesignDocument` directly.
script([{ op: 'paintsSomething', style: { background: 'red', borderRadius: '4px' } }])
script([{ op: 'paintsSomething', style: { borderRadius: '4px', width: '10px' } }])
script([{ op: 'paintsSomething', style: {} }])
script([{ op: 'designNodeDraws', node: { type: 'text', text: '   ' } }])
script([{ op: 'designNodeDraws', node: { type: 'text', text: 'x' } }])
script([{ op: 'designNodeDraws', node: { type: 'element', tagName: 'div', attrs: {}, computedStyle: { color: 'red' }, children: [] } }])
script([{ op: 'designNodeDraws', node: { type: 'element', tagName: 'div', attrs: {}, inlineStyle: { borderRadius: '4px' }, children: [{ type: 'text', text: 'a' }] } }])
script([{ op: 'designNodeDraws', node: { type: 'element', tagName: 'svg', attrs: {}, children: [] } }])
script([{ op: 'designNodeDraws', node: { type: 'element', tagName: 'div', attrs: {}, shader: { frame: 'url(a)' }, children: [] } }])
script([frame(3, { name: 'Root', width: 100, height: 50 }), frame(4, { name: 'Child', width: 10, height: 10 }, '0:3'), { op: 'sceneGraphToDesignDocument', tokens: false }])
script([frame(3, { name: 'Root', width: 100, height: 50 }), { op: 'sceneGraphToDesignDocument', rootId: '0:3', tokens: false }])
script([frame(3, { name: 'Root' }), { op: 'sceneGraphToDesignDocument', rootId: 'nope', tokens: false }])

// `sceneNodesToTailwindJSX` / `...WithLayers`: projected nodes printed, layer ids in pre-order.
script([
  frame(3, { name: 'Card', width: 300, height: 120, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }] }),
  frame(4, { name: 'Body', width: 120, height: 40 }, '0:3', 'TEXT'),
  { op: 'sceneNodesToTailwindJSX', nodeIds: ['0:3'] }
])
script([
  frame(3, { name: 'Card', width: '100%', height: 120 }),
  frame(4, { name: 'Title', width: 80, height: 20 }, '0:3'),
  { op: 'sceneNodesToTailwindJSXWithLayers', nodeIds: ['0:3'] }
])
script([{ op: 'sceneNodesToTailwindJSX', nodeIds: ['nope'] }])

// State layers (`behaviours/states/layers.ts`): a variant projected and keyed, and layerKind.
script([
  frame(3, { name: 'Set', width: 200, height: 100 }, PAGE, 'COMPONENT_SET'),
  frame(4, { name: 'Rest', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  frame(5, { name: 'Card', width: 200, height: 100 }, '0:4'),
  frame(6, { name: 'Label', width: 80, height: 20 }, '0:5', 'TEXT'),
  { op: 'projectVariant', id: '0:4' }
])
script([
  frame(3, { name: 'Set', width: 200, height: 100 }, PAGE, 'COMPONENT_SET'),
  frame(4, { name: 'Rest', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  frame(5, { name: 'Card', width: 200, height: 100 }, '0:4'),
  { op: 'layerKind', id: '0:5' }
])
script([
  frame(3, { name: 'Set', width: 200, height: 100 }, PAGE, 'COMPONENT_SET'),
  frame(4, { name: 'Rest', width: 200, height: 100 }, '0:3', 'COMPONENT'),
  { op: 'layerKind', id: '0:3' }
])
script([{ op: 'layerKind', id: 'nope' }])

// ---- image paints and icons ------------------------------------------------------------------
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='
const png = () => Array.from(Buffer.from(PNG, 'base64'))
const imageFrame = (overrides: Record<string, unknown>) =>
  frame(3, {
    width: 20,
    height: 10,
    fills: [{ type: 'IMAGE', visible: true, opacity: 1, color: RED, imageHash: 'img1', ...overrides }]
  })
script([{ op: 'setImage', hash: 'img1', bytes: png() }, imageFrame({}), project(['0:3'])])
script([{ op: 'setImage', hash: 'img1', bytes: png() }, imageFrame({ imageScaleMode: 'FIT' }), project(['0:3'])])
script([{ op: 'setImage', hash: 'img1', bytes: png() }, imageFrame({ imageScaleMode: 'FILL' }), project(['0:3'])])
script([{ op: 'setImage', hash: 'img1', bytes: png() }, imageFrame({ imageScaleMode: 'CROP' }), project(['0:3'])])
script([{ op: 'setImage', hash: 'img1', bytes: png() }, imageFrame({ imageScaleMode: 'TILE' }), project(['0:3'])])
// A PNG header whose width or height reads as zero (the held-out draw writes the width byte as
// `null`, and another byte as `100.0`): the crop scale is infinite, and `Matrix.scaled`'s
// `0 - sx * 0` translation is NaN, which reaches background-position.
const zeroWidthPng = png().map((byte, index) =>
  index === 19 ? null : index === 57 ? 100.0 : byte
)
const zeroHeightPng = png().map((byte, index) => (index === 23 ? null : byte))
script([
  { op: 'setImage', hash: 'img1', bytes: zeroWidthPng },
  imageFrame({ imageScaleMode: 'CROP' }),
  project(['0:3'])
])
script([
  { op: 'setImage', hash: 'img1', bytes: zeroHeightPng },
  imageFrame({ imageScaleMode: 'CROP' }),
  project(['0:3'])
])
script([
  { op: 'setImage', hash: 'img1', bytes: zeroWidthPng },
  imageFrame({ imageScaleMode: 'TILE' }),
  project(['0:3'])
])
script([
  { op: 'setImage', hash: 'img1', bytes: zeroWidthPng },
  imageFrame({
    imageScaleMode: 'CROP',
    imageTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0, m20: 0, m21: 0, m22: 1 }
  }),
  project(['0:3'])
])
script([
  { op: 'setImage', hash: 'img1', bytes: [0, 1, 2, 3] },
  imageFrame({ imageScaleMode: 'CROP' }),
  project(['0:3'])
])
script([
  { op: 'setImage', hash: 'img1', bytes: png() },
  imageFrame({ imageScaleMode: 'CROP', imageTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0, m20: 0, m21: 0, m22: 1 } }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 20,
    height: 10,
    pluginData: [{ pluginId: 'pairdraw-dom-css', key: 'image-source-url', value: 'https://example.test/a.png' }]
  }),
  project(['0:3'])
])
const iconFrame = () =>
  frame(3, {
    width: 20,
    height: 20,
    pluginData: [{ pluginId: 'pairdraw', key: 'icon', value: JSON.stringify({ name: 'lucide:home' }) }]
  })
const TRIANGLE = {
  vertices: [
    { x: 0, y: 0 },
    { x: 14, y: 0 },
    { x: 7, y: 14 }
  ],
  segments: [
    { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
  ],
  regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }]
}
const tintedPath = (paints: string[], extra: Record<string, unknown> = {}) => ({
  op: 'createNode',
  type: 'VECTOR',
  parent: '0:3',
  overrides: {
    x: 3,
    y: 3,
    width: 14,
    height: 14,
    vectorNetwork: TRIANGLE,
    fills: [{ type: 'SOLID', color: { r: 0.07, g: 0.09, b: 0.15, a: 1 }, opacity: 0.5, visible: true }],
    pluginData: [{ pluginId: 'pairdraw', key: 'iconTint', value: JSON.stringify(paints) }],
    ...extra
  }
})
const STROKE = { type: 'SOLID', color: { r: 0.1, g: 0.2, b: 0.3, a: 1 }, opacity: 1, visible: true, weight: 2, align: 'CENTER' }
script([iconFrame(), project(['0:3'])])
script([iconFrame(), project(['0:3'], { vectorElement: true })])
// An icon's tinted paints draw `currentColor`; the layer keeps `data-icon` and the icon color.
script([iconFrame(), tintedPath(['fill']), project(['0:3'], { vectorElement: true })])
script([iconFrame(), tintedPath(['stroke'], { fills: [], strokes: [STROKE] }), project(['0:3'], { vectorElement: true })])

// ---- boxes and paint ------------------------------------------------------------------------
script([frame(3, { name: 'Card', width: 300, height: 120 }), project(['0:3'])])
script([
  frame(3, {
    name: 'Box',
    width: 16,
    height: 37,
    fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }],
    strokes: [{ type: 'SOLID', visible: true, opacity: 1, color: INK, weight: 2, align: 'INSIDE' }]
  }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 40,
    height: 40,
    cornerRadius: 8,
    independentCorners: true,
    topLeftRadius: 8,
    topRightRadius: 4,
    bottomRightRadius: 2,
    bottomLeftRadius: 2
  }),
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'ELLIPSE', parent: PAGE, overrides: { width: 20, height: 20 } },
  project(['0:3'])
])
script([
  frame(3, {
    width: 100,
    height: 50,
    fills: [
      {
        type: 'GRADIENT_LINEAR',
        visible: true,
        opacity: 1,
        gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 },
        gradientStops: [
          { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ]
      }
    ]
  }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 100,
    height: 50,
    fills: [
      {
        type: 'GRADIENT_RADIAL',
        visible: true,
        opacity: 1,
        gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 },
        gradientStops: [
          { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ]
      }
    ]
  }),
  project(['0:3'])
])
script([
  frame(3, {
    width: 50,
    height: 50,
    effects: [
      { type: 'DROP_SHADOW', visible: true, color: INK, offset: { x: 0, y: 4 }, radius: 8, spread: 2 },
      { type: 'INNER_SHADOW', visible: true, color: RED, offset: { x: 1, y: 1 }, radius: 2, spread: 0 },
      { type: 'LAYER_BLUR', visible: true, color: INK, offset: { x: 0, y: 0 }, radius: 4, spread: 0 }
    ],
    opacity: 0.5,
    blendMode: 'MULTIPLY'
  }),
  project(['0:3'])
])
// ---- layout ---------------------------------------------------------------------------------
script([
  frame(3, {
    width: 400,
    height: 100,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 16,
    counterAxisSpacing: 8,
    paddingTop: 12,
    paddingRight: 10,
    paddingBottom: 12,
    paddingLeft: 10,
    primaryAxisAlign: 'CENTER',
    counterAxisAlign: 'MAX',
    layoutWrap: 'WRAP',
    primaryAxisSizing: 'FIXED',
    counterAxisSizing: 'HUG',
    clipsContent: true
  }),
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { width: 20, height: 20 } },
  project(['0:3'])
])
script([
  frame(3, { width: 200, height: 100, layoutMode: 'VERTICAL', itemSpacing: 4, maxWidth: 300, minHeight: 40 }),
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { width: 50, height: 20, layoutGrow: 1 } },
  project(['0:3'])
])
script([
  frame(3, {
    width: 200,
    height: 100,
    layoutMode: 'GRID',
    gridTemplateColumns: [
      { sizing: 'FR', value: 1 },
      { sizing: 'FR', value: 1 }
    ],
    gridTemplateRows: [{ sizing: 'FIXED', value: 40 }],
    gridColumnGap: 8,
    gridRowGap: 4
  }),
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:3',
    overrides: { width: 20, height: 20, gridPosition: { column: 1, columnSpan: 2, row: 0, rowSpan: 0 } }
  },
  project(['0:3'])
])
script([
  frame(3, {
    width: 100,
    height: 60,
    rotation: 15,
    layoutDirection: 'RTL',
    layoutMode: 'HORIZONTAL',
    primaryAxisAlign: 'SPACE_BETWEEN',
    counterAxisAlign: 'BASELINE'
  }),
  project(['0:3'])
])
// absolute placement with constraints
script([
  frame(3, { width: 200, height: 100, layoutMode: 'NONE' }),
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:3',
    overrides: { x: 10, y: 20, width: 30, height: 40, layoutPositioning: 'ABSOLUTE', horizontalConstraint: 'MIN', verticalConstraint: 'CENTER' }
  },
  project(['0:3'])
])
// ---- text -----------------------------------------------------------------------------------
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { x: 0, y: 0, width: 120, height: 20, text: 'VAR', fontSize: 12, fontWeight: 400, fontFamily: 'Inter', lineHeight: { unit: 'PIXELS', value: 20 } } },
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { width: 120, height: 20, text: 'Hi', fontSize: 16, textAutoResize: 'WIDTH_AND_HEIGHT', letterSpacing: { unit: 'PERCENT', value: 10 }, textAlignHorizontal: 'CENTER', maxLines: 1 } },
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { width: 120, height: 20, text: '', fontSize: 16 } },
  project(['0:3'])
])
script([
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { width: 120, height: 20, text: 'X', fontSize: 16, textDecoration: 'UNDERLINE', textDecorationStyle: 'WAVY', textDecorationThickness: 2, textUnderlineOffset: 3, textDecorationSkipInk: false } },
  project(['0:3'])
])
// ---- modes and errors -----------------------------------------------------------------------
script([frame(3, { width: 10, height: 10 }), project(['0:3'], { includeSourceIds: false })])
script([frame(3, { name: 'Box', width: 10, height: 10 }), project(['0:3'], { includeLayerNames: true })])
script([frame(3, { width: 12.345678, height: 5, cornerRadius: 1.234567, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] }), project(['0:3'])])
script([frame(3, { width: 10, height: 10 }), { op: 'sceneNodesToDesignDocument', nodeIds: ['0:3'] }])
script([frame(3, { width: 10, height: 10 }), project(['0:3'], { tokens: true })])
script([project(['0:3'])])
script([frame(3, { width: 10, height: 10 }), { op: 'sceneNodesToDesignDocument', nodeIds: 4, tokens: false }])
// ---- masks ----------------------------------------------------------------------------------
script([
  frame(3, { width: 100, height: 100, layoutMode: 'NONE' }),
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { x: 10, y: 10, width: 20, height: 20, isMask: true, maskType: 'VECTOR' } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { x: 0, y: 0, width: 50, height: 50 } },
  project(['0:3'])
])
script([
  frame(3, { width: 100, height: 100, layoutMode: 'NONE' }),
  { op: 'createNode', type: 'ELLIPSE', parent: '0:3', overrides: { x: 10, y: 10, width: 20, height: 20, isMask: true, maskType: 'VECTOR' } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { x: 0, y: 0, width: 50, height: 50 } },
  project(['0:3'])
])

// ---- token references and modes --------------------------------------------------------------
const collectionOps = (name = 'Colors', mode = 'Dark'): unknown[] => [
  { op: 'createCollection', name },
  { op: 'createMode', collectionId: '0:3', name: mode }
]
const boundColor = (r: number, g: number, b: number) => [
  { type: 'SOLID', color: { r, g, b, a: 1 }, opacity: 1, visible: true }
]
const primary = {
  op: 'createVariable',
  name: 'primary',
  type: 'COLOR',
  collectionId: '0:3',
  value: { r: 1, g: 0, b: 0, a: 1 }
}

// A color and a radius reference, on the default mode.
script([
  ...collectionOps(),
  primary,
  { op: 'createVariable', name: 'radius', type: 'FLOAT', collectionId: '0:3', value: 8 },
  frame(0, { width: 100, height: 100, fills: boundColor(1, 0, 0), cornerRadius: 8 }),
  { op: 'bindVariable', nodeId: '0:8', field: 'fills/0/color', variableId: '0:6' },
  { op: 'bindVariable', nodeId: '0:8', field: 'cornerRadius', variableId: '0:7' },
  project(['0:8'], { tokens: true })
])
// A bound paint the canvas no longer draws as the token does keeps its literal color.
script([
  ...collectionOps(),
  primary,
  frame(0, { width: 100, height: 100, fills: boundColor(1, 0, 0) }),
  { op: 'bindVariable', nodeId: '0:7', field: 'fills/0/color', variableId: '0:6' },
  { op: 'updateNode', id: '0:7', changes: { fills: boundColor(0, 0, 1) } },
  project(['0:7'], { tokens: true })
])
// The editor's active mode: a mode attribute and the value drawn in it.
script([
  ...collectionOps(),
  primary,
  { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:5', value: { r: 0, g: 0, b: 1, a: 1 } },
  frame(0, { width: 100, height: 100, fills: boundColor(0, 0, 1) }),
  { op: 'setActiveMode', collectionId: '0:3', modeId: '0:5' },
  { op: 'bindVariable', nodeId: '0:7', field: 'fills/0/color', variableId: '0:6' },
  project(['0:7'], { tokens: true })
])
// A layer that sets its own mode.
script([
  ...collectionOps(),
  primary,
  { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:5', value: { r: 0, g: 0, b: 1, a: 1 } },
  frame(0, { width: 200, height: 200 }),
  frame(0, { width: 50, height: 50, fills: boundColor(0, 0, 1) }, '0:7'),
  { op: 'updateNode', id: '0:8', changes: { variableModes: { '0:3': '0:5' } } },
  { op: 'bindVariable', nodeId: '0:8', field: 'fills/0/color', variableId: '0:6' },
  project(['0:7', '0:8'], { tokens: true })
])
// A stroke color binding.
script([
  ...collectionOps(),
  primary,
  frame(0, {
    width: 100,
    height: 100,
    strokes: [
      { type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 }, weight: 2, align: 'INSIDE' }
    ]
  }),
  { op: 'bindVariable', nodeId: '0:7', field: 'strokes/0/color', variableId: '0:6' },
  project(['0:7'], { tokens: true })
])
// An alias chain reaches the token the canvas draws.
script([
  ...collectionOps(),
  primary,
  { op: 'createVariable', name: 'alias', type: 'COLOR', collectionId: '0:3', value: { aliasId: '0:6' } },
  frame(0, { width: 100, height: 100, fills: boundColor(1, 0, 0) }),
  { op: 'bindVariable', nodeId: '0:8', field: 'fills/0/color', variableId: '0:7' },
  project(['0:8'], { tokens: true })
])
// A unitless opacity token.
script([
  ...collectionOps(),
  {
    op: 'addVariable',
    variable: {
      id: 'v-opacity',
      name: 'opacity',
      type: 'FLOAT',
      collectionId: '0:3',
      valuesByMode: { '0:4': 0.5, '0:5': 0.5 },
      description: '',
      hiddenFromPublishing: false,
      scopes: ['OPACITY']
    }
  },
  frame(0, { width: 100, height: 100, opacity: 0.5 }),
  { op: 'bindVariable', nodeId: '0:6', field: 'opacity', variableId: 'v-opacity' },
  project(['0:6'], { tokens: true })
])
// A token whose WEB code syntax names the property.
script([
  ...collectionOps(),
  {
    op: 'addVariable',
    variable: {
      id: 'v-brand',
      name: 'primary',
      type: 'COLOR',
      collectionId: '0:3',
      valuesByMode: {
        '0:4': { r: 1, g: 0, b: 0, a: 1 },
        '0:5': { r: 1, g: 0, b: 0, a: 1 }
      },
      description: '',
      hiddenFromPublishing: false,
      codeSyntax: { WEB: 'var(--brand)' }
    }
  },
  frame(0, { width: 100, height: 100, fills: boundColor(1, 0, 0) }),
  { op: 'bindVariable', nodeId: '0:6', field: 'fills/0/color', variableId: 'v-brand' },
  project(['0:6'], { tokens: true })
])
// A rem length token.
script([
  ...collectionOps(),
  {
    op: 'addVariable',
    variable: {
      id: 'v-radius',
      name: 'radius',
      type: 'FLOAT',
      collectionId: '0:3',
      valuesByMode: { '0:4': 8, '0:5': 8 },
      description: '',
      hiddenFromPublishing: false,
      unit: 'rem'
    }
  },
  frame(0, { width: 100, height: 100, cornerRadius: 8 }),
  { op: 'bindVariable', nodeId: '0:6', field: 'cornerRadius', variableId: 'v-radius' },
  project(['0:6'], { tokens: true })
])
// The same binding with the token collector off keeps the literal.
script([
  ...collectionOps(),
  primary,
  frame(0, { width: 100, height: 100, fills: boundColor(1, 0, 0) }),
  { op: 'bindVariable', nodeId: '0:7', field: 'fills/0/color', variableId: '0:6' },
  project(['0:7'])
])

// ---- fixed-seed random trees -----------------------------------------------------------------
const SEED = 20261212
const GENERATED = 300
const SIZE = 16
for (const ops of generateScripts(SEED, GENERATED, SIZE)) script(ops)

// ---- fixture pages ---------------------------------------------------------------------------
const SNAPSHOT_BYTES = 300_000
const MAX_OUTPUT = 400_000
const MAX_PAGE_CHILDREN = 8
const FIXTURES = [
  'circle-text.fig',
  'design-system.fig',
  'gold-preview.fig',
  'slots.fig',
  'variable-override-precedence.fig',
  'pen-imports.pen',
  'pen-layout-defaults.pen',
  'pen-variables.pen',
  'pencil_button.pen',
  'pencil_simple.pen'
]
const here = import.meta.dirname
const fixtureDir = join(here, '../../fixtures')

/** The graph's node table as driver values, cut to `SNAPSHOT_BYTES` depth first. */
function snapshotTable(graph: SceneGraph): SceneNode[] {
  const all = [...graph.nodes.values()]
  const keep = new Set<string>([graph.rootId])
  let size = 0
  const pages = graph.getPages(true).map((page) => page.id)
  for (const page of pages) keep.add(page)
  const stack = [...(graph.getNode(pages[0] ?? '')?.childIds ?? [])].reverse()
  while (stack.length > 0) {
    const id = stack.pop()
    const node = id === undefined ? undefined : graph.getNode(id)
    if (!node) continue
    size += encode(node).length
    if (size > SNAPSHOT_BYTES) break
    keep.add(node.id)
    stack.push(...[...node.childIds].reverse())
  }
  return all
    .filter((node) => keep.has(node.id))
    .map((node) => ({ ...node, childIds: node.childIds.filter((child) => keep.has(child)) }))
}

function deeplySupported(graph: SceneGraph, node: SceneNode): boolean {
  if (!supported(node)) return false
  return node.childIds.every((id) => {
    const child = graph.getNode(id)
    return child === undefined || deeplySupported(graph, child)
  })
}

setIdSession(1)
for (const name of FIXTURES) {
  const graph = await loadDocument(join(fixtureDir, name))
  const table = snapshotTable(graph)
  const kept = new Set(table.map((node) => node.id))
  const nodes = table.map((node) => JSON.parse(encode(node)))
  const load = { op: 'loadSnapshot', rootId: graph.rootId, nodes }
  const page = table.find((node) => node.type === 'CANVAS')
  if (!page) continue
  const roots = page.childIds
    .filter((id) => kept.has(id))
    .map((id) => graph.getNode(id))
    .filter((node): node is SceneNode => node !== undefined)
    .filter((node) => deeplySupported(graph, node))
  const nodeIds = roots.slice(0, MAX_PAGE_CHILDREN).map((node) => node.id)
  if (nodeIds.length === 0) continue
  script([load, { op: 'sceneNodesToDesignDocument', nodeIds, tokens: false }])
  const whole = page.childIds.every((id) => {
    const child = graph.getNode(id)
    return child === undefined || deeplySupported(graph, child)
  })
  if (whole) script([load, { op: 'sceneNodesToDesignDocument', nodeIds: [page.id], tokens: false }])
}

const out: string[] = []
for (const row of rows) {
  const parsed: unknown = JSON.parse(row)
  const scriptText =
    parsed && typeof parsed === 'object' && 'args' in parsed && Array.isArray(parsed.args)
      ? parsed.args[0]
      : ''
  if (typeof scriptText !== 'string') continue
  let result = ''
  try {
    result = runProjectScript(scriptText)
  } catch {
    // A script the driver itself refuses fails identically on both sides.
  }
  if (result.length <= MAX_OUTPUT) out.push(row)
}
const text = `${out.join('\n')}\n`
writeFileSync(join(here, 'inputs.jsonl'), text)
console.log(JSON.stringify({ lines: out.length, leftOut: rows.length - out.length, bytes: text.length }))
