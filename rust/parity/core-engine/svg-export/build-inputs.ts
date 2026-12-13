/**
 * Writes `svg-export/inputs.jsonl` for the SVG export driver (`../svg-export.ts`): one
 * `{"fn":"runSvgExportScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: argument errors, empty/slice/hidden cases, every shape, fill, gradient,
 *    stroke, effect (shadow, blur, noise, texture), transform, clip, mask (vector/alpha/luminance),
 *    text (runs, newlines, case, alignment, RTL, XML escaping) and color-space/xmlDeclaration options;
 * 2. generated scripts: random layer trees (`../../scene-graph/spatial/generate.ts`, seed `SEED`);
 * 3. the fixture snapshots of `../../scene-graph/spatial/inputs.jsonl`.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/svg-export/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { prng } from '../../scene-graph/core/generate.ts'
import { blob } from '../../scene-graph/spatial/hand.ts'
import { generateScripts } from '../../scene-graph/spatial/generate.ts'

type Op = Record<string, unknown>

const SEED = 20261217
const GENERATED = 120
const SIZE = 12
const P = '0:2'

const here = import.meta.dirname

const node = (type: string, parent: string, overrides: Op = {}): Op => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const render = (nodeIds: string[], extra: Op = {}): Op => ({
  op: 'renderNodesToSVG',
  pageId: P,
  nodeIds,
  ...extra
})
const solid = (r: number, g: number, b: number, a = 1, opacity = 1, extra: Op = {}): Op => ({
  type: 'SOLID',
  color: { r, g, b, a },
  opacity,
  visible: true,
  ...extra
})
const stroke = (align: string, weight: number, extra: Op = {}): Op => ({
  type: 'SOLID',
  color: { r: 0.1, g: 0.2, b: 0.3, a: 1 },
  opacity: 1,
  visible: true,
  align,
  weight,
  ...extra
})

const TRIANGLE = {
  vertices: [
    { x: 0, y: 0 },
    { x: 20, y: 0 },
    { x: 10, y: 18 }
  ],
  segments: [
    { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
    { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
  ],
  regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }]
}

const HAND: Op[][] = [
  // Argument errors.
  [
    render([], { pageId: 3 }),
    render([], { nodeIds: '0:3' }),
    render([], { xmlDeclaration: 'yes' }),
    render([], { colorSpace: 'lab' }),
    render([], { documentColorSpace: 'lab' })
  ],
  // Icon tint (`vectorElement`'s `readIconTint`): the paints the icon's colour sets draw
  // `currentColor`, a tinted solid keeps `fill-opacity` in display-p3, and a path without the
  // icon takes its own colors.
  [
    node('FRAME', P, {
      x: 0,
      y: 0,
      width: 32,
      height: 32,
      pluginData: [{ pluginId: 'pairdraw', key: 'icon', value: JSON.stringify({ name: 'lucide:home' }) }]
    }),
    node('VECTOR', '0:3', {
      x: 6,
      y: 6,
      width: 20,
      height: 18,
      fills: [solid(0.07, 0.09, 0.15, 1, 0.5)],
      strokes: [stroke('CENTER', 2)],
      vectorNetwork: TRIANGLE,
      pluginData: [{ pluginId: 'pairdraw', key: 'iconTint', value: JSON.stringify(['fill']) }]
    }),
    node('VECTOR', '0:3', {
      x: 6,
      y: 6,
      width: 20,
      height: 18,
      fills: [solid(0.07, 0.09, 0.15, 1, 0.5)],
      vectorNetwork: TRIANGLE
    }),
    { op: 'renderNodeSVGElement', nodeId: '0:3' },
    { op: 'renderNodeSVGElement', nodeId: '0:3', colorSpace: 'display-p3' },
    { op: 'renderNodeSVGElement', nodeId: '0:4' },
    { op: 'renderNodeSVGElement', nodeId: '0:5' }
  ],
  // A stroke tint draws `currentColor` on the stroke only; the fill keeps its own color.
  [
    node('FRAME', P, {
      x: 0,
      y: 0,
      width: 32,
      height: 32,
      pluginData: [{ pluginId: 'pairdraw', key: 'icon', value: JSON.stringify({ name: 'lucide:link' }) }]
    }),
    node('VECTOR', '0:3', {
      x: 4,
      y: 4,
      width: 24,
      height: 24,
      fills: [solid(0.8, 0.2, 0.2)],
      strokes: [stroke('CENTER', 2)],
      vectorNetwork: TRIANGLE,
      pluginData: [{ pluginId: 'pairdraw', key: 'iconTint', value: JSON.stringify(['stroke']) }]
    }),
    { op: 'renderNodeSVGElement', nodeId: '0:3' }
  ],
  // Empty, hidden, group-only, missing page/node.
  [
    render([]),
    render(['missing']),
    node('RECTANGLE', P, { x: 0, y: 0, width: 40, height: 40, visible: false }),
    node('GROUP', P, { x: 0, y: 0, width: 40, height: 40 }),
    render(['0:3']),
    render(['0:4']),
    render(['0:3'], { pageId: 'missing' })
  ],
  // Slice region export.
  [
    node('RECTANGLE', P, { x: 10, y: 10, width: 100, height: 80, fills: [solid(1, 0, 0)] }),
    node('SLICE', P, { x: 20, y: 20, width: 50, height: 40 }),
    render(['0:4']),
    render(['0:4'], { xmlDeclaration: false })
  ],
  // Rectangles: plain, uniform radius, clamped radius, independent corners, smooth corners.
  [
    node('RECTANGLE', P, { x: 0, y: 0, width: 60, height: 40, fills: [solid(0.2, 0.4, 0.6)] }),
    node('RECTANGLE', P, { x: 70, y: 0, width: 60, height: 40, cornerRadius: 50, fills: [solid(0.2, 0.4, 0.6)] }),
    node('RECTANGLE', P, {
      x: 140,
      y: 0,
      width: 60,
      height: 40,
      independentCorners: true,
      topLeftRadius: 4,
      topRightRadius: 8,
      bottomRightRadius: 12,
      bottomLeftRadius: 0,
      fills: [solid(0.2, 0.4, 0.6)]
    }),
    node('RECTANGLE', P, {
      x: 210,
      y: 0,
      width: 60,
      height: 40,
      cornerRadius: 12,
      cornerSmoothing: 0.6,
      fills: [solid(0.2, 0.4, 0.6)]
    }),
    render(['0:3', '0:4', '0:5', '0:6'])
  ],
  // Ellipses & arcs, polygons & stars.
  [
    node('ELLIPSE', P, { x: 0, y: 0, width: 50, height: 30, fills: [solid(1, 0.5, 0)] }),
    node('ELLIPSE', P, {
      x: 60,
      y: 0,
      width: 50,
      height: 50,
      arcData: { startingAngle: 0, endingAngle: Math.PI * 2, innerRadius: 0.5 },
      fills: [solid(0, 0.5, 1)]
    }),
    node('ELLIPSE', P, {
      x: 120,
      y: 0,
      width: 50,
      height: 50,
      arcData: { startingAngle: 0.2, endingAngle: 2.5, innerRadius: 0.4 },
      fills: [solid(0, 0.8, 0.4)]
    }),
    node('POLYGON', P, { x: 180, y: 0, width: 50, height: 50, pointCount: 5, fills: [solid(0.5, 0, 1)] }),
    node('STAR', P, { x: 240, y: 0, width: 50, height: 50, pointCount: 5, starInnerRadius: 0.4, cornerRadius: 4, fills: [solid(1, 1, 0)] }),
    render(['0:3', '0:4', '0:5', '0:6', '0:7'])
  ],
  // Lines, arrow caps, dash patterns.
  [
    node('LINE', P, {
      x: 0,
      y: 10,
      width: 100,
      height: 0,
      strokes: [stroke('CENTER', 2, { cap: 'ARROW_LINES', dashPattern: [6, 3, 2] })]
    }),
    node('LINE', P, {
      x: 0,
      y: 30,
      width: 100,
      height: 0,
      strokes: [stroke('CENTER', 3, { cap: 'ARROW_EQUILATERAL' })]
    }),
    node('LINE', P, {
      x: 0,
      y: 50,
      width: 100,
      height: 0,
      strokes: [stroke('CENTER', 3, { cap: 'CIRCLE_FILLED' })]
    }),
    node('LINE', P, {
      x: 0,
      y: 70,
      width: 100,
      height: 0,
      strokes: [stroke('CENTER', 3, { cap: 'DIAMOND_FILLED' })]
    }),
    render(['0:3', '0:4', '0:5', '0:6'])
  ],
  // Vectors: vectorNetwork with regions, loose segments, arrowheads, empty vector fallback, fillGeometry.
  [
    node('VECTOR', P, {
      x: 0,
      y: 0,
      width: 60,
      height: 60,
      fills: [solid(0.8, 0.2, 0.2)],
      strokes: [stroke('CENTER', 2, { cap: 'TRIANGLE_FILLED' })],
      vectorNetwork: {
        vertices: [
          { x: 0, y: 0 },
          { x: 40, y: 0 },
          { x: 40, y: 40 },
          { x: 55, y: 55 }
        ],
        segments: [
          { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
        ],
        regions: [{ windingRule: 'EVENODD', loops: [[0, 1, 2]] }]
      }
    }),
    node('VECTOR', P, { x: 70, y: 0, width: 30, height: 20, fills: [solid(0, 0, 1)] }),
    node('VECTOR', P, {
      x: 105,
      y: 40,
      width: 30,
      height: 30,
      fills: [solid(0.3, 0.7, 0.2)],
      vectorNetwork: {
        vertices: [
          { x: 0, y: 0 },
          { x: 30, y: 0 },
          { x: 30, y: 30 }
        ],
        segments: [
          { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
        ],
        regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }]
      }
    }),
    node('VECTOR', P, {
      x: 110,
      y: 0,
      width: 40,
      height: 40,
      fillGeometry: [
        {
          commandsBlob: { $bytes: [1, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 32, 66, 0, 0, 0, 0, 2, 0, 0, 32, 66, 0, 0, 32, 66, 0] },
          windingRule: 'EVENODD',
          fills: [solid(0.1, 0.9, 0.2, 1, 0.8)]
        }
      ],
      fills: [solid(0.1, 0.9, 0.2)]
    }),
    render(['0:3', '0:4', '0:5', '0:6'])
  ],
  // ShapeWithText: database with details, speech bubble, rounded corners.
  [
    node('SHAPE_WITH_TEXT', P, {
      x: 0,
      y: 0,
      width: 80,
      height: 60,
      shapeWithTextType: 'ENG_DATABASE',
      fills: [solid(0.9, 0.9, 1)],
      strokes: [stroke('INSIDE', 2)]
    }),
    node('SHAPE_WITH_TEXT', P, {
      x: 90,
      y: 0,
      width: 80,
      height: 60,
      shapeWithTextType: 'SPEECH_BUBBLE',
      cornerRadius: 6,
      fills: [solid(1, 0.9, 0.8)],
      strokes: [stroke('OUTSIDE', 2)]
    }),
    render(['0:3', '0:4'])
  ],
  // Gradients, multiple fills with blend mode, aligned strokes, Display P3.
  [
    node('RECTANGLE', P, {
      x: 0,
      y: 0,
      width: 80,
      height: 60,
      fills: [
        {
          type: 'GRADIENT_LINEAR',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          gradientStops: [
            { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
            { position: 1, color: { r: 0, g: 0, b: 1, a: 0.5 } }
          ],
          gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
        },
        solid(0, 1, 0, 1, 0.5, { blendMode: 'MULTIPLY' })
      ],
      strokes: [stroke('INSIDE', 4), stroke('OUTSIDE', 2, { join: 'ROUND' })]
    }),
    node('RECTANGLE', P, {
      x: 90,
      y: 0,
      width: 60,
      height: 60,
      fills: [
        {
          type: 'GRADIENT_ANGULAR',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          gradientStops: [{ position: 0, color: { r: 1, g: 1, b: 0, a: 1 } }],
          gradientTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.25 }
        }
      ]
    }),
    render(['0:3', '0:4']),
    render(['0:3', '0:4'], { colorSpace: 'display-p3', documentColorSpace: 'display-p3' })
  ],
  // Effects: drop shadow, inner shadow, layer blur, noise (duotone & multitone), texture.
  [
    node('RECTANGLE', P, {
      x: 10,
      y: 10,
      width: 50,
      height: 50,
      fills: [solid(0.5, 0.5, 0.5)],
      effects: [
        { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.4 }, offset: { x: 2, y: 4 }, radius: 6, spread: 0, visible: true },
        { type: 'INNER_SHADOW', color: { r: 1, g: 1, b: 1, a: 0.5 }, offset: { x: 0, y: 1 }, radius: 2, spread: 0, visible: true },
        { type: 'LAYER_BLUR', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 4, spread: 0, visible: true }
      ]
    }),
    node('RECTANGLE', P, {
      x: 80,
      y: 10,
      width: 50,
      height: 50,
      fills: [solid(0.2, 0.3, 0.4)],
      effects: [
        {
          type: 'NOISE',
          color: { r: 1, g: 1, b: 1, a: 0.5 },
          offset: { x: 0, y: 0 },
          radius: 0,
          spread: 0,
          visible: true,
          noise: {
            noiseType: 'DUOTONE',
            noiseSize: { x: 2, y: 2 },
            density: 0.5,
            seed: 7,
            secondaryColor: { r: 0, g: 0, b: 0, a: 0.5 }
          }
        }
      ]
    }),
    node('RECTANGLE', P, {
      x: 150,
      y: 10,
      width: 50,
      height: 50,
      fills: [solid(0.8, 0.3, 0.4)],
      effects: [
        {
          type: 'TEXTURE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          offset: { x: 0, y: 0 },
          radius: 3,
          spread: 0,
          visible: true,
          texture: { noiseSize: { x: 4, y: 4 }, clipToShape: true, seed: 3 }
        }
      ]
    }),
    render(['0:3', '0:4', '0:5'])
  ],
  // Transforms, clips, vector masks and alpha masks.
  [
    node('FRAME', P, { x: 10, y: 10, width: 120, height: 120, clipsContent: true, opacity: 0.8, blendMode: 'MULTIPLY', rotation: 15, flipX: true }),
    node('RECTANGLE', '0:3', { x: 10, y: 10, width: 40, height: 40, isMask: true, maskType: 'VECTOR', fills: [solid(0, 0, 0)] }),
    node('RECTANGLE', '0:3', { x: 0, y: 0, width: 80, height: 80, fills: [solid(1, 0, 0)] }),
    node('RECTANGLE', '0:3', { x: 20, y: 20, width: 30, height: 30, isMask: true, maskType: 'ALPHA', fills: [solid(0, 0, 0, 0.5)] }),
    node('RECTANGLE', '0:3', { x: 15, y: 15, width: 50, height: 50, fills: [solid(0, 1, 0)] }),
    render(['0:3'])
  ],
  // Text: runs, explicit newlines, textCase, alignment, RTL, stroke, XML escaping.
  [
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 200,
      height: 80,
      text: 'hello & <world>\nSECOND line',
      fontFamily: 'Inter',
      fontSize: 16,
      fontWeight: 700,
      italic: true,
      textAlignHorizontal: 'CENTER',
      textCase: 'TITLE',
      textDecoration: 'UNDERLINE',
      letterSpacing: { value: 5, unit: 'PERCENT' },
      fills: [solid(0.1, 0.1, 0.1)],
      strokes: [stroke('OUTSIDE', 2)],
      styleRuns: [{ start: 6, length: 8, style: { fontSize: 20, textCase: 'UPPER', fills: [solid(1, 0, 0)] } }]
    }),
    node('TEXT', P, {
      x: 0,
      y: 100,
      width: 100,
      height: 20,
      text: 'plain "text"',
      textDirection: 'RTL',
      textAlignHorizontal: 'LEFT',
      fills: [solid(0, 0, 0)]
    }),
    render(['0:3', '0:4'])
  ],
  // Radial and diamond gradients, and the fill types that paint a solid color or nothing.
  [
    node('RECTANGLE', P, {
      x: 0,
      y: 0,
      width: 60,
      height: 60,
      fills: [
        {
          type: 'GRADIENT_RADIAL',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          gradientStops: [
            { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
            { position: 0.5, color: { r: 0, g: 1, b: 0, a: 0.5 } },
            { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
          ],
          gradientTransform: { m00: 2, m01: 0, m02: 0.1, m10: 0, m11: 2, m12: 0.2 }
        }
      ]
    }),
    node('RECTANGLE', P, {
      x: 70,
      y: 0,
      width: 60,
      height: 60,
      fills: [
        {
          type: 'GRADIENT_DIAMOND',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          gradientStops: [{ position: 0, color: { r: 1, g: 1, b: 1, a: 1 } }],
          gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
        }
      ]
    }),
    node('RECTANGLE', P, {
      x: 140,
      y: 0,
      width: 40,
      height: 40,
      fills: [
        solid(0.9, 0.1, 0.1, 1, 1, { type: 'MESH' }),
        solid(0.1, 0.9, 0.1, 1, 1, { type: 'PATTERN' }),
        solid(0.1, 0.1, 0.9, 1, 1, { type: 'NOISE' }),
        solid(0.5, 0.5, 0.5, 1, 1, { type: 'CUSTOM' }),
        solid(0.1, 0.1, 0.1, 1, 1, { type: 'VIDEO' })
      ]
    }),
    render(['0:3', '0:4', '0:5'])
  ],
  // Boolean operations: a stored result path, and one with no path (no resolver headless).
  [
    node('BOOLEAN_OPERATION', P, {
      x: 0,
      y: 0,
      width: 60,
      height: 60,
      booleanOperation: 'UNION',
      fills: [solid(0.2, 0.6, 0.9)],
      strokes: [stroke('CENTER', 2), stroke('INSIDE', 1)],
      fillGeometry: [
        {
          commandsBlob: { $bytes: [1, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 32, 66, 0, 0, 0, 0, 2, 0, 0, 32, 66, 0, 0, 32, 66, 0] },
          windingRule: 'NONZERO',
          fills: [solid(0.2, 0.6, 0.9)]
        }
      ]
    }),
    node('BOOLEAN_OPERATION', P, {
      x: 70,
      y: 0,
      width: 40,
      height: 40,
      booleanOperation: 'SUBTRACT',
      fills: [solid(0.9, 0.4, 0.1)]
    }),
    render(['0:3', '0:4'])
  ],
  // A luminance mask, foreground and background blur effects, hidden paints.
  [
    node('FRAME', P, { x: 0, y: 0, width: 80, height: 80, clipsContent: false }),
    node('RECTANGLE', '0:3', {
      x: 0,
      y: 0,
      width: 80,
      height: 80,
      isMask: true,
      maskType: 'LUMINANCE',
      fills: [solid(1, 1, 1, 1)],
      effects: [
        { type: 'FOREGROUND_BLUR', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 2, spread: 0, visible: true },
        { type: 'BACKGROUND_BLUR', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 2, spread: 0, visible: true }
      ]
    }),
    node('RECTANGLE', '0:3', {
      x: 10,
      y: 10,
      width: 60,
      height: 60,
      fills: [solid(1, 0, 1, 1, 1, { visible: false }), solid(0, 0, 1, 1)],
      strokes: [stroke('OUTSIDE', 3, { visible: false })]
    }),
    render(['0:3'])
  ],
  // A text run with a strike-through, lower case and pixel letter spacing.
  [
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 220,
      height: 40,
      text: 'Mixed CASE run',
      fontFamily: 'Inter',
      fontSize: 14,
      textCase: 'LOWER',
      textDecoration: 'STRIKETHROUGH',
      letterSpacing: { value: 1.5, unit: 'PIXELS' },
      styleRuns: [{ start: 0, length: 5, style: { textCase: 'UPPER', fontWeight: 500 } }],
      fills: [solid(0, 0, 0)]
    }),
    render(['0:3'])
  ],

  // A vector network whose segment names no vertex: JS reads `undefined.x` and throws the
  // TypeError, and the Rust port must answer with the same error rather than an index panic.
  ...[
    {
      segment: { start: 0, end: 42 },
      label: 'out-of-range end'
    },
    {
      segment: { start: 42, end: 0 },
      label: 'out-of-range start'
    },
    {
      segment: { start: 0, end: 1.5 },
      label: 'fractional end'
    },
    {
      segment: { start: 0.5, end: 1 },
      label: 'fractional start'
    },
    {
      segment: { start: -1, end: 0 },
      label: 'negative start'
    }
  ].map(({ segment }) => {
    const network = {
      vertices: [
        { x: 0, y: 0 },
        { x: 20, y: 10 },
        { x: 30, y: 20 }
      ],
      segments: [{ ...segment, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
      regions: []
    }
    return [
      node('VECTOR', P, {
        x: 0,
        y: 0,
        width: 40,
        height: 30,
        vectorNetwork: network,
        fills: [solid(1, 0, 0)],
        strokes: [stroke('CENTER', 2)]
      }),
      render(['0:3'])
    ]
  }),
  // A broken open end under an arrow cap reads its vertex for the head.
  [
    node('VECTOR', P, {
      x: 0,
      y: 0,
      width: 40,
      height: 30,
      strokeCap: 'TRIANGLE_FILLED',
      vectorNetwork: {
        vertices: [
          { x: 0, y: 0 },
          { x: 20, y: 10 },
          { x: 30, y: 20 }
        ],
        segments: [
          { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 1, end: 42, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
        ],
        regions: []
      },
      fills: [solid(1, 0, 0)],
      strokes: [stroke('CENTER', 2)]
    }),
    render(['0:3'])
  ],
  // A drawn geometry path keeps its broken network out of the fill's path building, but the
  // stroke's arrow heads still read its open ends.
  [
    node('VECTOR', P, {
      x: 0,
      y: 0,
      width: 40,
      height: 30,
      strokeCap: 'TRIANGLE_FILLED',
      fillGeometry: [
        {
          commandsBlob: blob([
            [1, 0, 0],
            [2, 40, 0],
            [2, 40, 30],
            [2, 0, 30],
            [0]
          ]),
          windingRule: 'NONZERO'
        }
      ],
      vectorNetwork: {
        vertices: [{ x: 0, y: 0 }],
        segments: [{ start: 0, end: 9, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
        regions: []
      },
      fills: [solid(1, 0, 0)],
      strokes: [stroke('CENTER', 2)]
    }),
    render(['0:3'])
  ],
  // A geometry path with no visible stroke never reads the broken network, as in the original.
  [
    node('VECTOR', P, {
      x: 0,
      y: 0,
      width: 40,
      height: 30,
      fillGeometry: [
        {
          commandsBlob: blob([
            [1, 0, 0],
            [2, 40, 0],
            [2, 40, 30],
            [2, 0, 30],
            [0]
          ]),
          windingRule: 'NONZERO'
        }
      ],
      vectorNetwork: {
        vertices: [{ x: 0, y: 0 }],
        segments: [{ start: 0, end: 9, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
        regions: []
      },
      fills: [solid(1, 0, 0)],
      strokes: [stroke('CENTER', 2, { visible: false })]
    }),
    render(['0:3'])
  ],
  // A hidden layer with a broken network is not drawn, so nothing reads it.
  [
    node('VECTOR', P, {
      x: 0,
      y: 0,
      width: 40,
      height: 30,
      visible: false,
      vectorNetwork: {
        vertices: [{ x: 0, y: 0 }],
        segments: [{ start: 0, end: 9, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
        regions: []
      },
      fills: [solid(1, 0, 0)]
    }),
    render(['0:3'])
  ],
  // A vector mask's clip path reads its own network.
  [
    node('FRAME', P, { x: 0, y: 0, width: 60, height: 60 }),
    node('VECTOR', '0:3', {
      x: 0,
      y: 0,
      width: 40,
      height: 30,
      isMask: true,
      maskType: 'VECTOR',
      vectorNetwork: {
        vertices: [{ x: 0, y: 0 }, { x: 20, y: 10 }],
        segments: [{ start: 0, end: 7, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
        regions: []
      },
      fills: [solid(1, 0, 0)]
    }),
    node('RECTANGLE', '0:3', { x: 0, y: 0, width: 20, height: 20, fills: [solid(0, 0, 1)] }),
    render(['0:3'])
  ],
  // Style runs past the text clamp like `String.prototype.slice`.
  [
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 160,
      height: 24,
      text: 'Mixed CASE run',
      fontFamily: 'Inter',
      fontSize: 14,
      styleRuns: [{ start: 1000000, length: 5, style: { textCase: 'UPPER' } }],
      fills: [solid(0, 0, 0)]
    }),
    node('TEXT', P, {
      x: 0,
      y: 30,
      width: 160,
      height: 24,
      text: 'Negative run',
      fontFamily: 'Inter',
      fontSize: 14,
      styleRuns: [{ start: -4, length: 6, style: { textCase: 'UPPER' } }],
      fills: [solid(0, 0, 0)]
    }),
    node('TEXT', P, {
      x: 0,
      y: 60,
      width: 160,
      height: 24,
      text: 'Fractional run',
      fontFamily: 'Inter',
      fontSize: 14,
      styleRuns: [{ start: 1.5, length: 4.5, style: { fontWeight: 700 } }],
      fills: [solid(0, 0, 0)]
    }),
    render(['0:3', '0:4', '0:5'])
  ],
  // Arrow caps trim the shaft by the stroke's weight; a negative or zero weight still trims it.
  [
    node('LINE', P, {
      x: 0,
      y: 10,
      width: 100,
      height: 0,
      strokes: [stroke('CENTER', -7, { cap: 'ARROW_EQUILATERAL' })]
    }),
    node('LINE', P, {
      x: 0,
      y: 40,
      width: 80,
      height: 0,
      strokes: [stroke('CENTER', 0, { cap: 'ARROW_LINES' })]
    }),
    node('VECTOR', P, {
      x: 0,
      y: 70,
      width: 60,
      height: 40,
      vectorNetwork: {
        vertices: [
          { x: 0, y: 20 },
          { x: 60, y: 20 }
        ],
        segments: [{ start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
        regions: []
      },
      fills: [],
      strokes: [stroke('CENTER', -3, { cap: 'TRIANGLE_FILLED' })]
    }),
    render(['0:3', '0:4', '0:5'])
  ],
  // A broken render does not poison the next one.
  [
    node('VECTOR', P, {
      x: 0,
      y: 0,
      width: 40,
      height: 30,
      vectorNetwork: {
        vertices: [{ x: 0, y: 0 }],
        segments: [{ start: 0, end: 9, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
        regions: []
      },
      fills: [solid(1, 0, 0)]
    }),
    node('RECTANGLE', P, { x: 0, y: 0, width: 20, height: 20, fills: [solid(0, 0, 1)] }),
    render(['0:3']),
    render(['0:4'])
  ]
]

const random = prng(SEED)
const GEN: Op[][] = generateScripts(SEED, GENERATED, SIZE, 0).map((ops) => {
  const created = ['0:3', '0:4', '0:5']
  const pickXml = random() > 0.5
  const space = random() > 0.8 ? 'display-p3' : 'srgb'
  return [
    ...(ops as Op[]),
    render(created),
    render(created, { xmlDeclaration: pickXml, colorSpace: space })
  ]
})

const SNAPSHOTS: Op[][] = []
for (const raw of readFileSync(join(here, '../../scene-graph/spatial/inputs.jsonl'), 'utf8').split('\n')) {
  if (!raw) continue
  const { args } = JSON.parse(raw) as { args: [string] }
  const ops = JSON.parse(args[0]) as unknown
  if (!Array.isArray(ops) || (ops[0] as Op | undefined)?.op !== 'loadSnapshot') continue
  SNAPSHOTS.push([ops[0] as Op, render(['0:3'], { xmlDeclaration: true })])
}

const lines = [...HAND, ...GEN, ...SNAPSHOTS].map((ops) =>
  JSON.stringify({ fn: 'runSvgExportScript', args: [JSON.stringify(ops)] })
)
writeFileSync(join(here, 'inputs.jsonl'), `${lines.join('\n')}\n`)
