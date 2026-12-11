/**
 * Graph-dump parity driver for `renderTree` (`packages/design-jsx/src/renderer.ts`), the tree ->
 * layers half of the `render` tool. The Rust counterpart is `rust/design-jsx-render-graph-rs` on
 * `rust/shared/design-jsx`'s `renderer` module.
 *
 * The script is `{"tree": TreeNode, "options"?: {"parentId"?, "x"?, "y"?, "positions"?,
 * "deferLayout"?}}`; invalid scripts are `{"error": "invalid script"}` on both sides. The result is
 * `{"ok": {"result": RenderResult, "nodes": [canonicalNode…]}}` — the first root as `renderTree`
 * returns it, then every node in creation order as the scene-graph drivers encode nodes — or
 * `{"error": message}`.
 *
 * The driver's services are the renderer host's stand-ins: no icon or SVG exists, no artwork or
 * vector bounds are made, and layout throws unless `deferLayout` is set. A tree that needs one of
 * them fails here exactly as it fails on the Rust side, with the host's message. Layout on the
 * other side is `rust/design-jsx-render-graph-rs`'s `NoLayout` host.
 */
import * as v from 'valibot'

import { SceneGraph } from '@pairdraw/scene-graph'
import { renderTree } from '../../../packages/design-jsx/src/renderer.ts'
import type { TreeNode } from '../../../packages/design-jsx/src/tree.ts'
import { encodeNode } from '../scene-graph/core.ts'

const treeSchema: v.GenericSchema<TreeNode> = v.lazy(() =>
  v.object({
    type: v.string(),
    props: v.record(v.string(), v.unknown()),
    children: v.array(v.union([v.string(), treeSchema]))
  })
)

const variableSchema = v.object({
  collection: v.string(),
  name: v.string(),
  type: v.picklist(['FLOAT', 'BOOLEAN', 'COLOR', 'STRING']),
  value: v.union([v.number(), v.boolean(), v.string()])
})

const scriptSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({
    tree: treeSchema,
    vars: v.optional(v.array(variableSchema)),
    options: v.optional(
      v.object({
        parentId: v.optional(v.string()),
        x: v.optional(v.number()),
        y: v.optional(v.number()),
        positions: v.optional(
          v.array(v.object({ x: v.optional(v.number()), y: v.optional(v.number()) }))
        ),
        deferLayout: v.optional(v.boolean())
      })
    )
  })
)

const FILL_TYPES: Record<string, true> = {
  SOLID: true,
  GRADIENT_LINEAR: true,
  GRADIENT_RADIAL: true,
  GRADIENT_ANGULAR: true,
  GRADIENT_DIAMOND: true,
  MESH: true,
  IMAGE: true,
  VIDEO: true,
  PATTERN: true,
  NOISE: true,
  CUSTOM: true
}

/** Every key a `Fill` takes, as the graph's patch decoder accepts them (ADR-029). */
const FILL_KEYS: Record<string, true> = {
  blendMode: true,
  color: true,
  customEffectId: true,
  density: true,
  filters: true,
  gradientStops: true,
  gradientTransform: true,
  horizontalAlignment: true,
  imageHash: true,
  imageRotation: true,
  imageScaleMode: true,
  imageTransform: true,
  meshColumns: true,
  meshPoints: true,
  meshRows: true,
  noiseSize: true,
  noiseType: true,
  opacity: true,
  patternSpacing: true,
  patternTileType: true,
  scale: true,
  shader: true,
  sourceNodeId: true,
  spacing: true,
  type: true,
  verticalAlignment: true,
  visible: true
}

const FILTER_KEYS: Record<string, true> = {
  exposure: true,
  contrast: true,
  saturation: true,
  temperature: true,
  tint: true,
  highlights: true,
  shadows: true
}

const MATRIX_KEYS: Record<string, true> = {
  m00: true,
  m01: true,
  m02: true,
  m10: true,
  m11: true,
  m12: true
}

const FILL_ENUMS: Record<string, Record<string, true>> = {
  blendMode: { NORMAL: true, DARKEN: true, MULTIPLY: true, LINEAR_BURN: true, COLOR_BURN: true, LIGHTEN: true, SCREEN: true, LINEAR_DODGE: true, COLOR_DODGE: true, OVERLAY: true, SOFT_LIGHT: true, HARD_LIGHT: true, DIFFERENCE: true, EXCLUSION: true, HUE: true, SATURATION: true, COLOR: true, LUMINOSITY: true, PASS_THROUGH: true },
  imageScaleMode: { FILL: true, FIT: true, CROP: true, TILE: true },
  noiseType: { MULTITONE: true, MONOTONE: true, DUOTONE: true },
  patternTileType: { RECTANGULAR: true, HORIZONTAL_HEXAGONAL: true, VERTICAL_HEXAGONAL: true },
  horizontalAlignment: { START: true, CENTER: true, END: true },
  verticalAlignment: { START: true, CENTER: true, END: true },
}

const PAINT_KEYS: Record<string, true> = {
  fills: true,
  strokes: true,
  bg: true,
  fill: true,
  background: true,
  backgroundColor: true,
  color: true,
  stroke: true,
  border: true,
  borderColor: true
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const isNumber = (value: unknown): value is number => typeof value === 'number'

function isColor(value: unknown): boolean {
  if (!isRecord(value)) return false
  const keys = Object.keys(value)
  return (
    keys.length === 4 && keys.every((key) => ['r', 'g', 'b', 'a'].includes(key)) &&
    keys.every((key) => isNumber(value[key]))
  )
}

function isVector(value: unknown): boolean {
  return isRecord(value) && isNumber(value.x) && isNumber(value.y)
}

function isMatrix(value: unknown): boolean {
  if (Array.isArray(value)) {
    return (
      value.length === 2 &&
      value.every(
        (row) => Array.isArray(row) && row.length === 3 && row.every((item) => isNumber(item))
      )
    )
  }
  if (!isRecord(value)) return false
  const keys = Object.keys(value)
  return keys.every((key) => key in MATRIX_KEYS && isNumber(value[key]))
}

function paintProblem(value: unknown, path: string, top: boolean): string | undefined {
  if (typeof value === 'string') return undefined
  if (Array.isArray(value)) {
    if (!top) return `${path}: expected a colour or a paint`
    for (const [index, item] of value.entries()) {
      const problem = paintProblem(item, `${path}[${index}]`, false)
      if (problem) return problem
    }
    return undefined
  }
  if (!isRecord(value)) return `${path}: expected a colour or a paint`
  if (typeof value.$var === 'string' || typeof value.$mode === 'string') return undefined
  if (isColor(value)) return undefined
  const type = value.type
  if (typeof type !== 'string' || !(type in FILL_TYPES)) {
    return `${path}: expected a colour or a paint`
  }
  for (const [key, item] of Object.entries(value)) {
    if (!(key in FILL_KEYS)) return `${path}.${key}: unknown fill field`
    if (key === 'color' && !isColor(item)) return `${path}.color: expected a colour`
    if (key === 'opacity' && !isNumber(item)) return `${path}.opacity: expected a number`
    if (key === 'visible' && typeof item !== 'boolean')
      return `${path}.visible: expected a boolean`
    if (
      ['blendMode', 'imageHash', 'imageScaleMode', 'sourceNodeId', 'customEffectId', 'noiseType', 'patternTileType', 'horizontalAlignment', 'verticalAlignment'].includes(key) &&
      typeof item !== 'string'
    ) {
      return `${path}.${key}: expected a string`
    }
    const values = FILL_ENUMS[key]
    if (values && typeof item === 'string' && !(item in values)) {
      return `${path}.${key}: expected an enum value`
    }
    if (
      ['density', 'imageRotation', 'meshColumns', 'meshRows', 'scale', 'spacing'].includes(key) &&
      !isNumber(item)
    ) {
      return `${path}.${key}: expected a number`
    }
    if (key === 'gradientStops') {
      if (!Array.isArray(item)) return `${path}.gradientStops: expected a list`
      for (const [index, stop] of item.entries()) {
        const stopPath = `${path}.gradientStops[${index}]`
        if (!isRecord(stop)) return `${stopPath}: expected a stop`
        for (const stopKey of Object.keys(stop)) {
          if (stopKey !== 'color' && stopKey !== 'position')
            return `${stopPath}.${stopKey}: unknown stop field`
        }
        if (!isColor(stop.color)) return `${stopPath}.color: expected a colour`
        if (!isNumber(stop.position)) return `${stopPath}.position: expected a number`
      }
    }
    if (key === 'gradientTransform' || key === 'imageTransform') {
      if (!isMatrix(item)) return `${path}.${key}: expected a matrix`
    }
    if (key === 'meshPoints') {
      if (!Array.isArray(item)) return `${path}.meshPoints: expected a list`
      for (const [index, point] of item.entries()) {
        const pointPath = `${path}.meshPoints[${index}]`
        if (!isRecord(point)) return `${pointPath}: expected a point`
        for (const pointKey of Object.keys(point)) {
          if (pointKey !== 'color' && pointKey !== 'position')
            return `${pointPath}.${pointKey}: unknown point field`
        }
        if (!isColor(point.color)) return `${pointPath}.color: expected a colour`
        if (!isVector(point.position)) return `${pointPath}.position: expected {x, y}`
      }
    }
    if ((key === 'patternSpacing' || key === 'noiseSize') && !isVector(item)) {
      return `${path}.${key}: expected {x, y}`
    }
    if (key === 'filters') {
      if (!isRecord(item)) return `${path}.filters: expected an object`
      for (const [filterKey, filterValue] of Object.entries(item)) {
        if (!(filterKey in FILTER_KEYS)) return `${path}.filters.${filterKey}: unknown filter`
        if (!isNumber(filterValue)) return `${path}.filters.${filterKey}: expected a number`
      }
    }
  }
  return undefined
}

/** The first paint/fill/effect shape the graph's strict patch decoder would refuse. */
function treeProblem(value: unknown, path: string): string | undefined {
  if (!isRecord(value)) return `${path}: expected a node`
  const props = isRecord(value.props) ? value.props : {}
  for (const [key, item] of Object.entries(props)) {
    if (key in PAINT_KEYS) {
      const problem = paintProblem(item, `${path}.props.${key}`, true)
      if (problem) return problem
    }
    if (key === 'style' && isRecord(item)) {
      for (const [styleKey, styleValue] of Object.entries(item)) {
        if (styleKey in PAINT_KEYS) {
          const problem = paintProblem(styleValue, `${path}.props.style.${styleKey}`, true)
          if (problem) return problem
        }
      }
    }
  }
  if (Array.isArray(value.children)) {
    for (const [index, child] of value.children.entries()) {
      if (!isRecord(child)) continue
      const problem = treeProblem(child, `${path}.children[${index}]`)
      if (problem) return problem
    }
  }
  return undefined
}

const VAR_SYMBOL = Symbol.for('pairdraw.variable')
const MODE_SYMBOL = Symbol.for('pairdraw.variable-mode')

/** The handles `designVar()` and `designMode()` make, from the script's `$var`/`$mode` markers. */
function reviveHandles(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(reviveHandles)
  if (!isRecord(value)) return value
  if (typeof value.$var === 'string') {
    return Object.freeze({ [VAR_SYMBOL]: true, name: value.$var, collection: reviveHandles(value.collection) })
  }
  if (typeof value.$mode === 'string') {
    return Object.freeze({ [MODE_SYMBOL]: true, name: value.$mode, collection: reviveHandles(value.collection) })
  }
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, reviveHandles(item)]))
}

function reviveTree(tree: TreeNode): TreeNode {
  return {
    type: tree.type,
    props: reviveHandles(tree.props) as Record<string, unknown>,
    children: tree.children.map((child) => (typeof child === 'string' ? child : reviveTree(child))),
    ...(tree.source ? { source: tree.source } : {})
  }
}

function seedVariables(graph: SceneGraph, vars: readonly { collection: string; name: string; type: 'FLOAT' | 'BOOLEAN' | 'COLOR' | 'STRING'; value: number | boolean | string }[]): void {
  const collections = new Map<string, string>()
  for (const variable of vars) {
    let collectionId = collections.get(variable.collection)
    if (!collectionId) {
      const collection = graph.createCollection(variable.collection)
      collectionId = collection.id
      collections.set(variable.collection, collectionId)
    }
    const created = graph.createVariable(variable.name, variable.type, collectionId)
    let value: unknown = variable.value
    if (variable.type === 'COLOR' && typeof value === 'string') {
      const digits = /^#([0-9a-f]{6})$/i.exec(value)?.[1] ?? ''
      value = {
        r: Number.parseInt(digits.slice(0, 2), 16) / 255,
        g: Number.parseInt(digits.slice(2, 4), 16) / 255,
        b: Number.parseInt(digits.slice(4, 6), 16) / 255,
        a: 1
      }
    }
    graph.updateVariable(created.id, (target) => {
      const modeId = graph.variableCollections.get(collectionId)?.defaultModeId
      if (modeId) target.valuesByMode[modeId] = value
    })
  }
}

const services = {
  icon: async () => null,
  svg: () => null,
  createArtwork: () => {
    throw new Error('createArtwork needs the renderer host')
  },
  layout: () => {
    throw new Error('layout needs the renderer host')
  },
  vectorBounds: () => {
    throw new Error('vectorBounds needs the renderer host')
  }
}

/** Runs one render from a `{"tree", "options"?}` script and dumps the graph. */
export async function runRenderGraphScript(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return JSON.stringify({ error: 'invalid script' })
  let counter = 0
  const graph = new SceneGraph(() => `0:${++counter}`)
  const { tree, options, vars } = parsed.output
  const problem = treeProblem(tree, 'tree')
  if (problem) return JSON.stringify({ error: `InvalidOp: ${problem}` })
  if (vars) seedVariables(graph, vars)
  const revived = reviveTree(tree)
  try {
    const result = await renderTree(services, graph, revived, options)
    return JSON.stringify({
      ok: { result, nodes: [...graph.getAllNodes()].map((node) => encodeNode(node)) }
    })
  } catch (error) {
    const message = (error as { message?: unknown } | null)?.message
    return JSON.stringify({ error: typeof message === 'string' ? message : String(error) })
  }
}
