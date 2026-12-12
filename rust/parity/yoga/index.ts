/**
 * Parity driver for the pinned Yoga fork (`@open-pencil/yoga-layout@3.3.0-grid.3`): a JSON op
 * script builds a Yoga tree, lays it out, and returns every node's computed layout plus the
 * measure calls the layout made. The Rust counterpart is `rust/yoga-rs` on `rust/shared/yoga`;
 * unlike the editor drivers this oracle is the layout engine itself, so a difference is the port's,
 * not the editor's use of it.
 *
 * Ops (all JSON, one array):
 * - `{op:'node', id, parent?, style?}` creates a node and applies its style.
 * - `{op:'measure', id, kind}` installs a measure function and records its calls.
 * - `{op:'calculate', root, availableWidth?, availableHeight?, direction?}` lays the tree out.
 * - `{op:'layout', id}` reads one node's computed layout.
 * - `{op:'free'}` frees the tree.
 */
import * as YogaNamespace from '../../../packages/core/node_modules/yoga-layout/dist/src/index.js'

type YogaModule = {
  default: {
    Config: { create(): unknown }
    Node: { create(config?: unknown): YogaNode }
  }
  [key: string]: unknown
}

type MeasureCallback = (
  width: number,
  widthMode: number,
  height: number,
  heightMode: number
) => { width: number; height: number }

type YogaNode = {
  calculateLayout(width?: number, height?: number, direction?: number): void
  getComputedLayout(): { left: number; top: number; width: number; height: number; right: number; bottom: number }
  insertChild(child: YogaNode, index: number): void
  getChildCount(): number
  free(): void
  setMeasureFunc(callback: MeasureCallback | null): void
  [key: string]: unknown
}

// The driver lives outside `packages/core`, so a bare `yoga-layout` specifier cannot resolve; this
// path is the same package `packages/core` imports (the pinned fork's build), loaded statically so
// `rust-anything` can bridge the function.
const yoga = YogaNamespace as unknown as YogaModule & {
  default: { Node: { create(config?: unknown): YogaNode } }
}
const Yoga = yoga.default

type StyleOp = Record<string, unknown>
type ScriptOp = {
  op: string
  id?: string
  parent?: string
  root?: string
  availableWidth?: number
  availableHeight?: number
  direction?: number
  kind?: string
  style?: StyleOp
}

type NodeRecord = {
  node: YogaNode
  id: string
}

const EDGES: Record<string, number> = {
  Left: 0,
  Top: 1,
  Right: 2,
  Bottom: 3,
  Start: 4,
  End: 5,
  Horizontal: 6,
  Vertical: 7,
  All: 8
}
const GUTTERS: Record<string, number> = { Column: 0, Row: 1, All: 2 }
const GRID_TRACK_TYPE: Record<string, number> = { Auto: 0, Points: 1, Percent: 2, Fr: 3, Minmax: 4 }
const ENUM_BY_PROPERTY: Record<string, string> = {
  direction: 'Direction',
  flexDirection: 'FlexDirection',
  justifyContent: 'Justify',
  justifyItems: 'Justify',
  justifySelf: 'Justify',
  alignItems: 'Align',
  alignSelf: 'Align',
  alignContent: 'Align',
  flexWrap: 'Wrap',
  positionType: 'PositionType',
  display: 'Display',
  overflow: 'Overflow'
}

function setterName(prefix: string, key: string): string {
  return `${prefix}${key[0].toUpperCase()}${key.slice(1)}`
}

function ensureNumber(key: string, value: unknown): number {
  if (typeof value !== 'number') throw new Error(`Invalid ${key}`)
  return value
}
function ensureSize(key: string, value: unknown): number | string {
  if (typeof value === 'number' || typeof value === 'string') return value
  throw new Error(`Invalid ${key}`)
}
function ensureLength(key: string, value: unknown): number | string {
  if (typeof value === 'number' || typeof value === 'string') return value
  throw new Error(`Invalid ${key}`)
}
function trackValue(track: unknown): unknown {
  if (typeof track === 'number') return { type: GRID_TRACK_TYPE.Points, value: track }
  if (typeof track !== 'object' || track === null) throw new Error('Invalid grid track')
  const record = track as Record<string, unknown>
  switch (record.type) {
    case 'points':
      return { type: GRID_TRACK_TYPE.Points, value: record.value }
    case 'percent':
      return { type: GRID_TRACK_TYPE.Percent, value: record.value }
    case 'fr':
      return { type: GRID_TRACK_TYPE.Fr, value: record.value }
    case 'auto':
      return { type: GRID_TRACK_TYPE.Auto }
    case 'minmax':
      return {
        type: GRID_TRACK_TYPE.Minmax,
        min: trackValue(record.min),
        max: trackValue(record.max)
      }
    default:
      throw new Error(`Invalid grid track type ${String(record.type)}`)
  }
}

function applyStyle(node: YogaNode, style: StyleOp) {
  for (const [key, value] of Object.entries(style)) {
    if (value === undefined) continue
    if (key.endsWith('Stretch') && value === true) {
      const base = key.slice(0, -'Stretch'.length)
      ;(node[setterName('set', base)] as () => void).call(node)
      continue
    }
    if (key === 'width' || key === 'height' || key === 'minWidth' || key === 'minHeight' || key === 'maxWidth' || key === 'maxHeight' || key === 'flexBasis') {
      ;(node[setterName('set', `${key[0].toUpperCase()}${key.slice(1)}`)] as (v: unknown) => void).call(node, ensureSize(key, value))
      continue
    }
    if (key === 'aspectRatio' || key === 'flex' || key === 'flexGrow' || key === 'flexShrink') {
      ;(node[setterName('set', `${key[0].toUpperCase()}${key.slice(1)}`)] as (v: unknown) => void).call(node, ensureNumber(key, value))
      continue
    }
    const enumName = ENUM_BY_PROPERTY[key]
    if (enumName) {
      if (typeof value !== 'string') throw new Error(`enum ${key} needs a name`)
      const enumValue = (yoga as unknown as Record<string, unknown>)[enumName]
      if (typeof enumValue !== 'object' || enumValue === null) throw new Error(`Unknown enum ${enumName}`)
      const number = (enumValue as Record<string, number>)[value]
      if (typeof number !== 'number') throw new Error(`Unknown ${enumName} value ${value}`)
      ;(node[setterName('set', `${key[0].toUpperCase()}${key.slice(1)}`)] as (v: number) => void).call(node, number)
      continue
    }
    if (key.startsWith('gap')) {
      const gutter = GUTTERS[key.slice(3) as keyof typeof GUTTERS]
      if (gutter === undefined) throw new Error(`Unknown gutter ${key}`)
      ;(node.setGap as (gutter: number, value: unknown) => void).call(node, gutter, ensureLength(key, value))
      continue
    }
    if (key.startsWith('gridTemplateColumns') || key.startsWith('gridTemplateRows') || key.startsWith('gridAutoColumns') || key.startsWith('gridAutoRows')) {
      const tracks = (value as unknown[]).map(trackValue)
      ;(node[setterName('set', `${key[0].toUpperCase()}${key.slice(1)}`)] as (v: unknown) => void).call(node, tracks)
      continue
    }
    if (key === 'left' || key === 'top' || key === 'right' || key === 'bottom') {
      const edge = EDGES[(key[0].toUpperCase() + key.slice(1)) as keyof typeof EDGES]
      ;(node.setPosition as (edge: number, value: unknown) => void).call(node, edge, ensureLength(key, value))
      continue
    }
    if (key === 'gridColumnStart' || key === 'gridColumnEnd' || key === 'gridRowStart' || key === 'gridRowEnd') {
      const setter = node[setterName('set', `${key[0].toUpperCase()}${key.slice(1)}`)]
      if (typeof value === 'string' && value.startsWith('span:')) {
        const span = Number(value.slice(5))
        const spanSetter = node[`${setterName('set', `${key[0].toUpperCase()}${key.slice(1)}`)}Span`]
        ;(spanSetter as (v: number) => void).call(node, span)
      } else {
        ;(setter as (v: number) => void).call(node, value as number)
      }
      continue
    }
    if (key.endsWith('Left') || key.endsWith('Top') || key.endsWith('Right') || key.endsWith('Bottom') || key.endsWith('Start') || key.endsWith('End') || key.endsWith('Horizontal') || key.endsWith('Vertical') || key.endsWith('All')) {
      const match = key.match(
        /^(margin|padding|border|position)(Left|Top|Right|Bottom|Start|End|Horizontal|Vertical|All)$/
      )
      if (match) {
        const [, setter, edge] = match
        const edgeValue = EDGES[edge as keyof typeof EDGES]
        const method = node[setterName('set', `${setter[0].toUpperCase()}${setter.slice(1)}`)]
        ;(method as (edge: number, value: unknown) => void).call(node, edgeValue, ensureLength(key, value))
        continue
      }
    }
    throw new Error(`Unknown style property ${key}`)
  }
}

const MEASURE_KINDS: Record<string, (width: number, height: number) => { width: number; height: number }> = {
  halfWidth: (width) => ({ width: width / 2 + 3, height: 11 }),
  constant: () => ({ width: 17, height: 9 }),
  aspect: (width) => ({ width, height: width / 2 }),
  heightOnly: (_width, height) => ({ width: 5, height })
}

function invalidScript(): string {
  return JSON.stringify({ results: [{ err: 'Invalid script JSON' }], measureCalls: [] })
}

export function runYogaScript(scriptJson: string): string {
  let script: ScriptOp[]
  try {
    const parsed: unknown = JSON.parse(scriptJson)
    if (!Array.isArray(parsed)) return invalidScript()
    script = parsed as ScriptOp[]
  } catch {
    return invalidScript()
  }
  const nodes = new Map<string, NodeRecord>()
  const measureCalls: unknown[] = []
  const results: unknown[] = []
  try {
    for (const op of script) {
      switch (op.op) {
        case 'node': {
          if (!op.id) throw new Error('node needs an id')
          const node = Yoga.Node.create()
          nodes.set(op.id, { node, id: op.id })
          if (op.parent) {
            const parent = nodes.get(op.parent)
            if (!parent) throw new Error(`Missing parent ${op.parent}`)
            parent.node.insertChild(node, parent.node.getChildCount())
          }
          if (op.style) applyStyle(node, op.style)
          results.push({ ok: op.id })
          break
        }
        case 'measure': {
          if (!op.id) throw new Error('measure needs an id')
          const record = nodes.get(op.id)
          if (!record) throw new Error(`Missing node ${op.id}`)
          const kind = op.kind ?? 'constant'
          const measure = MEASURE_KINDS[kind]
          if (!measure) throw new Error(`Unknown measure kind ${kind}`)
          record.node.setMeasureFunc((width, widthMode, height, heightMode) => {
            measureCalls.push([op.id, width, widthMode, height, heightMode])
            return measure(width, height)
          })
          results.push({ ok: op.id })
          break
        }
        case 'calculate': {
          if (!op.root) throw new Error('calculate needs a root')
          const record = nodes.get(op.root)
          if (!record) throw new Error(`Missing node ${op.root}`)
          record.node.calculateLayout(
            op.availableWidth === undefined ? undefined : ensureNumber('availableWidth', op.availableWidth),
            op.availableHeight === undefined ? undefined : ensureNumber('availableHeight', op.availableHeight),
            op.direction === undefined ? undefined : ensureNumber('direction', op.direction)
          )
          results.push({ ok: op.root })
          break
        }
        case 'layout': {
          if (!op.id) throw new Error('layout needs an id')
          const record = nodes.get(op.id)
          if (!record) throw new Error(`Missing node ${op.id}`)
          const layout = record.node.getComputedLayout()
          results.push({ ok: { ...layout } })
          break
        }
        case 'free': {
          for (const record of nodes.values()) record.node.free()
          nodes.clear()
          results.push({ ok: true })
          break
        }
        default:
          throw new Error(`Unknown op ${op.op}`)
      }
    }
  } catch (error) {
    const message =
      typeof error === 'object' && error !== null && 'message' in error
        ? String((error as { message: unknown }).message)
        : String(error)
    // An assertion inside the wasm build aborts with Emscripten's text; the Rust port catches a
    // panic at the same place and reports the same marker, so both sides agree on the outcome.
    results.push({ err: message.includes('Aborted(') ? 'Yoga aborted' : message })
  }
  return JSON.stringify({ results, measureCalls })
}


export type { ScriptOp, StyleOp }
