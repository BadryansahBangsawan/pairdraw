/**
 * Parity driver for slice S5 part 1 of the Rust SceneGraph: the graph- and node-taking exports of
 * `plugin-data/`, `statuses/`, `design-memory/`, `behaviours/`, `icons/`, `color/okhcl.ts` and
 * `figjam/`, and of part 2: `layout/` (aspect ratio and sizing), `connectors/` (which connectors
 * an edit touches, sublayers, line style), `polygon.ts`, `shared-styles.ts`, the OkHCL writers and
 * preview resolvers, the FigJam field builders and `plugin-data/citation.ts`, as ops on top of
 * every S1 op (`runGraphScriptWith` in `core.ts`).
 *
 * - A node argument is a node id (`id`); a missing node fails the op with `InvalidOp`.
 * - A plugin-data field is named by its `PAIRDRAW_PLUGIN_DATA` key (`field`); only the fields in
 *   `FIELDS` are offered, the others fail with `InvalidOp` until their schemas are ported.
 * - Values handed to a write (`value`, `values`, `workflow`, `memory`, `behaviour`, `icon`,
 *   `paints`) are the script's plain JSON, without the codec markers.
 * - Plugin-data entries come back as `{key, pluginId, value}` objects, the order the canonical
 *   node text uses.
 *
 * The Rust counterpart is `rust/sg-features-rs` on `scene_graph::scene::{plugin_data, ...}`.
 */
import {
  behaviourOwner,
  behaviourProperties,
  missingBindings,
  readBehaviour,
  withBehaviour
} from '../../../packages/scene-graph/src/behaviours/model.ts'
import { findLayerByPath, hasBehaviour, layerPath } from '../../../packages/scene-graph/src/behaviours/layers.ts'
import {
  cachedDesignMemory,
  readDesignMemory,
  writeDesignMemory
} from '../../../packages/scene-graph/src/design-memory/model.ts'
import {
  clearNodeFillOkHCL,
  clearNodeStrokeOkHCL,
  getFillOkHCL,
  getNodeOkHCLPayloads,
  getStrokeOkHCL,
  setNodeFillOkHCL,
  setNodeStrokeOkHCL,
  type OkHCLColor,
  type OkHCLColorSpace
} from '../../../packages/scene-graph/src/color/okhcl.ts'
import {
  resolveNodeFillColor,
  resolveNodeStrokeColor,
  type ColorPreviewOptions
} from '../../../packages/scene-graph/src/color/management.ts'
import {
  attachedConnectors,
  connectorsAffectedBy
} from '../../../packages/scene-graph/src/connectors/layout.ts'
import {
  connectorLineStyle,
  connectorSublayers,
  labelledConnector
} from '../../../packages/scene-graph/src/connectors/sublayers.ts'
import {
  FIGJAM_COLOR_NAMES,
  figJamLineColorFields,
  figJamLineStyle,
  figJamLineStyleFields,
  figJamShapePaint,
  type FigJamColorName,
  type FigJamFillMode,
  type FigJamLineStyle
} from '../../../packages/scene-graph/src/figjam/palette.ts'
import {
  FIGJAM_TEXT_SIZES,
  figJamTextSize,
  figJamTextSizeFields,
  figJamTypeface,
  figJamTypefaceFields,
  isFigJamTypeface,
  type FigJamTextSize
} from '../../../packages/scene-graph/src/figjam/text.ts'
import {
  aspectRatioLockEditable,
  enforcedAspectRatio,
  recapturedAspectRatio
} from '../../../packages/scene-graph/src/layout/aspect-ratio.ts'
import {
  layoutSizing,
  layoutSizingError,
  layoutSizingOptions,
  layoutSizingUpdates,
  type LayoutSizingAxis
} from '../../../packages/scene-graph/src/layout/sizing.ts'
import { readWebCitation, withWebCitation } from '../../../packages/scene-graph/src/plugin-data/citation.ts'
import { createConnector } from '../../../packages/scene-graph/src/connectors/create.ts'
import { hitsConnectorLine } from '../../../packages/scene-graph/src/connectors/hit.ts'
import { connectorRoute, layoutConnector } from '../../../packages/scene-graph/src/connectors/layout.ts'
import type { ConnectorPiece } from '../../../packages/scene-graph/src/connectors/pieces.ts'
import { routeConnector } from '../../../packages/scene-graph/src/connectors/route.ts'
import { iconGlyph, isIconModified } from '../../../packages/scene-graph/src/icons/glyph.ts'
import type { ConnectorRouteEnd } from '../../../packages/scene-graph/src/connectors/sides.ts'
import {
  layoutGridCount,
  layoutGuideLines,
  layoutGuideSections
} from '../../../packages/scene-graph/src/layout/guides.ts'
import { outlineSVGPath, polygonCorners, polygonOutline } from '../../../packages/scene-graph/src/polygon.ts'
import {
  collectResizeDescendants,
  computeConstrainedResizeChanges,
  createResizeSnapshot,
  shapeGeometryChanges
} from '../../../packages/scene-graph/src/resize.ts'
import { scaleNodeChanges } from '../../../packages/scene-graph/src/scaling/node.ts'
import {
  assertRescaleFactor,
  isRescalable,
  rescaleNodeTree,
  rescaleNodeTreeChanges,
  rescaleSubtree
} from '../../../packages/scene-graph/src/scaling/tree.ts'
import {
  getSharedStyles,
  rangeFontStyle,
  sharedStyleLayers,
  sharedStyleRefKey,
  styleDetachmentChanges
} from '../../../packages/scene-graph/src/shared-styles.ts'
import {
  acceptsContent,
  iconNames,
  readIcon,
  readIconTint,
  withIcon,
  withIconTint
} from '../../../packages/scene-graph/src/icons/model.ts'
import {
  hasPluginData,
  readAllPluginData,
  readPluginData,
  withAllPluginData,
  withPluginData,
  withoutPluginData,
  type PluginDataField
} from '../../../packages/scene-graph/src/plugin-data/field.ts'
import { PAIRDRAW_PLUGIN_DATA } from '../../../packages/scene-graph/src/plugin-data/fields.ts'
import { effectiveStatus, statusPlacement } from '../../../packages/scene-graph/src/statuses/node.ts'
import {
  cachedStatusWorkflow,
  readStatusWorkflow,
  readStoredStatusWorkflow,
  shownStatusState,
  writeStatusWorkflow
} from '../../../packages/scene-graph/src/statuses/workflow.ts'
import type {
  ConnectorLineType,
  LayoutGrid,
  LayoutSizing,
  PluginDataEntry,
  SceneNode,
  SharedStyleKind
} from '../../../packages/scene-graph/src/types.ts'
import type { Vector } from '../../../packages/scene-graph/src/primitives/index.ts'
import type { ConnectorContent } from '../../../packages/scene-graph/src/connectors/create.ts'
import { encode } from './core/codec.ts'
import {
  InvalidOpError,
  nodeFields,
  num,
  optionalBool,
  runGraphScriptWith,
  text,
  textList,
  type ExtraOps,
  type Op
} from './core.ts'
import { canonicalNodeFields } from './types/check.ts'

/** The fields this slice ports, by their `PAIRDRAW_PLUGIN_DATA` key. */
const FIELDS = [
  'textDirection',
  'layoutDirection',
  'primaryAxisAlign',
  'nodeType',
  'figCompression',
  'statuses',
  'designMemory',
  'status',
  'okhcl',
  'behaviour',
  'icon',
  'iconTint',
  'webCitation'
] as const
type FieldName = (typeof FIELDS)[number]

function isFieldName(name: string): name is FieldName {
  return (FIELDS as readonly string[]).includes(name)
}

// The table's fields have different value types; the driver passes values through untyped.
function field(name: string): PluginDataField<unknown> {
  if (!isFieldName(name)) throw new InvalidOpError(`unknown plugin-data field "${name}"`)
  const known: PluginDataField<unknown> = PAIRDRAW_PLUGIN_DATA[name]
  return known
}

function node(op: Op, run: { graph: { getNode(id: string): SceneNode | undefined } }): SceneNode {
  const id = text(op, 'id')
  const found = run.graph.getNode(id)
  if (!found) throw new InvalidOpError(`no node "${id}"`)
  return found
}

function entries(list: readonly PluginDataEntry[]): string {
  return encode(list.map((entry) => ({ key: entry.key, pluginId: entry.pluginId, value: entry.value })))
}

/** Fields that store one of a fixed set of strings (`textPluginDataField`). */
const TEXT_FIELDS: ReadonlySet<string> = new Set<FieldName>([
  'textDirection',
  'layoutDirection',
  'primaryAxisAlign',
  'nodeType',
  'figCompression'
])

/** A value for field `name`: a text field takes only strings, as its `encode` passes them on. */
function fieldValue(name: string, value: unknown): unknown {
  field(name)
  if (TEXT_FIELDS.has(name) && value !== undefined && typeof value !== 'string')
    throw new InvalidOpError(`"${name}" stores strings`)
  return value
}

/**
 * The script's own JSON for a write: the TS functions store whatever value they are given, so the
 * driver passes it through as the parameter's type.
 */
function given<T>(op: Op, key: string): T {
  // A write stores any value unchecked; the decoders are what the reads compare.
  return op[key] as T
}

function list(op: Op, key: string): unknown[] {
  const value = op[key]
  if (!Array.isArray(value)) throw new InvalidOpError(`"${key}" must be a list`)
  return value
}

/** One of `options`, the op's text `key`. */
function oneOf<T extends string>(op: Op, key: string, options: readonly T[]): T {
  const value = text(op, key)
  const found = options.find((option) => option === value)
  if (found === undefined) throw new InvalidOpError(`"${key}" must be one of ${options.join(', ')}`)
  return found
}

const AXES = ['HORIZONTAL', 'VERTICAL'] as const satisfies readonly LayoutSizingAxis[]
const SIZINGS = ['FIXED', 'HUG', 'FILL'] as const satisfies readonly LayoutSizing[]
const STYLE_KINDS = ['fill', 'stroke', 'text', 'effect', 'grid'] as const satisfies readonly SharedStyleKind[]
const COLOR_SPACES = ['srgb', 'display-p3'] as const satisfies readonly OkHCLColorSpace[]
const FILL_MODES = ['fill', 'transparent', 'none'] as const satisfies readonly FigJamFillMode[]
const LINE_STYLES = ['solid', 'dashed', 'none'] as const satisfies readonly FigJamLineStyle[]
const TEXT_SIZES = Object.keys(FIGJAM_TEXT_SIZES).filter(
  (size): size is FigJamTextSize => size in FIGJAM_TEXT_SIZES
)

function typeface(op: Op, key: string) {
  const value = text(op, key)
  if (!isFigJamTypeface(value)) throw new InvalidOpError(`"${key}" must be a FigJam typeface`)
  return value
}

function colorName(op: Op): FigJamColorName {
  return oneOf(op, 'color', FIGJAM_COLOR_NAMES)
}

/** An integer paint index. */
function paintIndex(op: Op): number {
  const index = num(op, 'index')
  if (!Number.isInteger(index)) throw new InvalidOpError('"index" must be an integer')
  return index
}

/** `{h, c, l, a?}` with numbers. */
function okhcl(op: Op): OkHCLColor {
  const value = op.color
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new InvalidOpError('"color" must be an object')
  const part = (key: string): unknown => Object.getOwnPropertyDescriptor(value, key)?.value
  const [h, c, l, a] = [part('h'), part('c'), part('l'), part('a')]
  if (typeof h !== 'number' || typeof c !== 'number' || typeof l !== 'number')
    throw new InvalidOpError('"color" needs numbers h, c and l')
  if (a !== undefined && typeof a !== 'number') throw new InvalidOpError('"color.a" must be a number')
  return a === undefined ? { h, c, l } : { h, c, l, a }
}

/** `{colorSpace?, documentColorSpace?}` from the op. */
function previewOptions(op: Op): ColorPreviewOptions {
  const options: ColorPreviewOptions = {}
  if (op.colorSpace !== undefined) options.colorSpace = oneOf(op, 'colorSpace', COLOR_SPACES)
  if (op.documentColorSpace !== undefined)
    options.documentColorSpace = oneOf(op, 'documentColorSpace', COLOR_SPACES)
  return options
}

const LINE_TYPES = ['STRAIGHT', 'ELBOWED', 'CURVED'] as const satisfies readonly ConnectorLineType[]

/** The node's layout grid `grid`, by index. */
function layoutGrid(op: Op, target: SceneNode): LayoutGrid {
  const index = num(op, 'grid')
  const grid = Number.isInteger(index) ? target.layoutGrids.at(index) : undefined
  if (index < 0 || !grid) throw new InvalidOpError(`no layout grid ${index}`)
  return grid
}

const xy = (point: Vector) => ({ x: point.x, y: point.y })

function pieces(list: ConnectorPiece[]): string {
  return encode(
    list.map((piece) => ({
      from: xy(piece.from),
      to: xy(piece.to),
      handleFrom: xy(piece.handleFrom),
      handleTo: xy(piece.handleTo)
    }))
  )
}

function routeEnd(end: ConnectorRouteEnd) {
  const box = end.box && { x: end.box.x, y: end.box.y, width: end.box.width, height: end.box.height }
  return { box, point: xy(end.point), magnet: end.magnet, cap: end.cap, outline: end.outline }
}

function nodeAt(run: { graph: { getNode(id: string): SceneNode | undefined } }, id: string) {
  return node({ id }, run)
}

// eslint-disable-next-line complexity -- one case per operation
const featureOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    // plugin-data/field.ts
    case 'readPluginData':
      return encode(readPluginData(g.getNode(text(op, 'id'))?.pluginData, field(text(op, 'field'))))
    case 'readAllPluginData':
      return encode(
        readAllPluginData(g.getNode(text(op, 'id'))?.pluginData, field(text(op, 'field')))
      )
    case 'hasPluginData':
      return encode(hasPluginData(g.getNode(text(op, 'id'))?.pluginData, field(text(op, 'field'))))
    case 'withPluginData': {
      const name = text(op, 'field')
      return entries(withPluginData(node(op, run).pluginData, field(name), fieldValue(name, op.value)))
    }
    case 'withAllPluginData': {
      const name = text(op, 'field')
      const values = list(op, 'values').map((value) => fieldValue(name, value))
      return entries(withAllPluginData(node(op, run).pluginData, field(name), values))
    }
    case 'withoutPluginData':
      return entries(withoutPluginData(node(op, run).pluginData, textList(op, 'fields').map(field)))
    // statuses/
    case 'readStatusWorkflow':
      return encode(readStatusWorkflow(g))
    case 'readStoredStatusWorkflow':
      return encode(readStoredStatusWorkflow(g))
    case 'cachedStatusWorkflow':
      return encode(cachedStatusWorkflow(g))
    case 'writeStatusWorkflow': {
      // The script's own JSON: a write stores whatever value it is given.
      const workflow: Parameters<typeof writeStatusWorkflow>[1] = given(op, 'workflow')
      writeStatusWorkflow(g, workflow)
      return encode(undefined)
    }
    case 'shownStatusState':
      return encode(shownStatusState(g, node(op, run)))
    case 'statusPlacement':
      return encode(statusPlacement(g, node(op, run)))
    case 'effectiveStatus':
      return encode(effectiveStatus(g, node(op, run)))
    // design-memory/
    case 'readDesignMemory':
      return encode(readDesignMemory(g))
    case 'cachedDesignMemory':
      return encode(cachedDesignMemory(g))
    case 'writeDesignMemory': {
      const memory: Parameters<typeof writeDesignMemory>[1] = given(op, 'memory')
      writeDesignMemory(g, memory)
      return encode(undefined)
    }
    // behaviours/
    case 'hasBehaviour':
      return encode(hasBehaviour(g, node(op, run)))
    case 'layerPath':
      return encode(layerPath(g, text(op, 'rootId'), text(op, 'id')))
    case 'findLayerByPath':
      return encode(findLayerByPath(g, text(op, 'rootId'), text(op, 'path'))?.id)
    case 'behaviourOwner':
      return encode(behaviourOwner(g, node(op, run))?.id)
    case 'readBehaviour':
      return encode(readBehaviour(node(op, run)))
    case 'withBehaviour': {
      const behaviour: Parameters<typeof withBehaviour>[1] = given(op, 'behaviour')
      return entries(withBehaviour(node(op, run), behaviour))
    }
    // icons/
    case 'readIcon':
      return encode(readIcon(node(op, run)))
    case 'acceptsContent':
      return encode(acceptsContent(node(op, run)))
    case 'withIcon': {
      const icon: Parameters<typeof withIcon>[1] = given(op, 'icon')
      return entries(withIcon(node(op, run), icon))
    }
    case 'iconNames': {
      const ids = op.ids === undefined ? [...g.getAllNodes()].map((n) => n.id) : textList(op, 'ids')
      return encode(iconNames(ids.map((id) => node({ id }, run))))
    }
    case 'readIconTint':
      return encode(readIconTint(node(op, run)))
    case 'withIconTint': {
      const paints = list(op, 'paints').map((paint) => {
        if (paint !== 'fill' && paint !== 'stroke')
          throw new InvalidOpError('"paints" must list "fill" and "stroke"')
        return paint
      })
      return entries(withIconTint(node(op, run), paints))
    }
    // color/okhcl.ts
    case 'getNodeOkHCLPayloads':
      return encode(getNodeOkHCLPayloads(node(op, run)))
    case 'getFillOkHCL':
      return encode(getFillOkHCL(node(op, run), num(op, 'index')))
    case 'getStrokeOkHCL':
      return encode(getStrokeOkHCL(node(op, run), num(op, 'index')))
    case 'clearNodeFillOkHCL':
      return entries(clearNodeFillOkHCL(node(op, run), num(op, 'index')).pluginData ?? [])
    case 'clearNodeStrokeOkHCL':
      return entries(clearNodeStrokeOkHCL(node(op, run), num(op, 'index')).pluginData ?? [])
    // figjam/
    case 'figJamTextSize':
      return encode(figJamTextSize(node(op, run)))
    case 'figJamTypeface':
      return encode(figJamTypeface(node(op, run)))
    case 'figJamLineStyle':
      return encode(figJamLineStyle(node(op, run)))
    case 'figJamTextSizeFields':
      return canonicalNodeFields(
        figJamTextSizeFields(oneOf(op, 'size', TEXT_SIZES), op.typeface === undefined ? undefined : typeface(op, 'typeface'))
      )
    case 'figJamTypefaceFields':
      return canonicalNodeFields(figJamTypefaceFields(typeface(op, 'typeface'), node(op, run)))
    case 'figJamLineStyleFields':
      return canonicalNodeFields(figJamLineStyleFields(node(op, run), oneOf(op, 'style', LINE_STYLES)))
    case 'figJamLineColorFields':
      return canonicalNodeFields(figJamLineColorFields(node(op, run), colorName(op)))
    case 'figJamShapePaint': {
      const shape = node(op, run)
      const label = op.labelId === undefined ? null : nodeAt(run, text(op, 'labelId'))
      const paint = figJamShapePaint(shape, label, colorName(op), oneOf(op, 'mode', FILL_MODES))
      return `{"shape":${canonicalNodeFields(paint.shape)},"label":${canonicalNodeFields(paint.label)}}`
    }
    // color/okhcl.ts writers and color/management.ts resolvers
    case 'setNodeFillOkHCL':
    case 'setNodeStrokeOkHCL': {
      const target = node(op, run)
      const index = paintIndex(op)
      const color = okhcl(op)
      const space = op.colorSpace === undefined ? undefined : oneOf(op, 'colorSpace', COLOR_SPACES)
      const set = name === 'setNodeFillOkHCL' ? setNodeFillOkHCL : setNodeStrokeOkHCL
      return canonicalNodeFields(set(target, index, color, space))
    }
    case 'resolveNodeFillColor': {
      const target = node(op, run)
      const index = paintIndex(op)
      return encode(resolveNodeFillColor(target.fills[index], index, target, previewOptions(op)))
    }
    case 'resolveNodeStrokeColor': {
      const target = node(op, run)
      const index = paintIndex(op)
      return encode(resolveNodeStrokeColor(target.strokes[index], index, target, previewOptions(op)))
    }
    // plugin-data/citation.ts
    case 'readWebCitation':
      return encode(readWebCitation(node(op, run)))
    case 'withWebCitation': {
      const target = node(op, run)
      // The script's own JSON: an invalid citation is what the schema check is for.
      const citation: Parameters<typeof withWebCitation>[1] = given(op, 'citation')
      const result = withWebCitation(target, citation)
      return result === null ? encode(null) : entries(result)
    }
    // layout/
    case 'aspectRatioLockEditable':
      return encode(aspectRatioLockEditable(g, node(op, run)))
    case 'enforcedAspectRatio':
      return encode(enforcedAspectRatio(node(op, run)))
    case 'recapturedAspectRatio':
      return canonicalNodeFields(recapturedAspectRatio(node(op, run), num(op, 'width'), num(op, 'height')))
    case 'layoutSizing':
      return encode(layoutSizing(g, node(op, run), oneOf(op, 'axis', AXES)))
    case 'layoutSizingOptions':
      return encode(layoutSizingOptions(g, node(op, run)))
    case 'layoutSizingError':
      return encode(layoutSizingError(g, node(op, run), oneOf(op, 'value', SIZINGS)))
    case 'layoutSizingUpdates': {
      const target = node(op, run)
      return canonicalNodeFields(
        layoutSizingUpdates(g, target, oneOf(op, 'axis', AXES), oneOf(op, 'value', SIZINGS))
      )
    }
    // connectors/
    case 'attachedConnectors':
      return encode(attachedConnectors(g, textList(op, 'ids')).map((n) => n.id))
    case 'connectorsAffectedBy':
      return encode(connectorsAffectedBy(g, new Set(textList(op, 'ids'))).map((n) => n.id))
    case 'connectorSublayers': {
      const layers = connectorSublayers(g, node(op, run))
      return encode(
        layers && { line: layers.line.id, labelBackground: layers.labelBackground.id, label: layers.label.id }
      )
    }
    case 'labelledConnector':
      return encode(labelledConnector(g, node(op, run))?.id ?? null)
    case 'connectorLineStyle': {
      const { color, weight, dashed } = connectorLineStyle(node(op, run))
      return encode({ color: { r: color.r, g: color.g, b: color.b, a: color.a }, weight, dashed })
    }
    // polygon.ts
    // layout/guides.ts
    case 'layoutGridCount':
      return encode(layoutGridCount(layoutGrid(op, node(op, run))))
    case 'layoutGuideSections': {
      const target = node(op, run)
      return encode(layoutGuideSections(target, layoutGrid(op, target)))
    }
    case 'layoutGuideLines': {
      const target = node(op, run)
      return encode(layoutGuideLines(target, layoutGrid(op, target)))
    }
    // icons/glyph.ts
    case 'iconGlyph':
      return encode(iconGlyph(g, node(op, run)))
    case 'isIconModified':
      return encode(isIconModified(g, node(op, run)))
    case 'stampIconGlyph': {
      const target = node(op, run)
      const icon = readIcon(target)
      if (!icon) throw new InvalidOpError('not an icon')
      g.updateNode(target.id, { pluginData: withIcon(target, { ...icon, glyph: iconGlyph(g, target) }) })
      return encode(null)
    }
    // connectors/
    case 'createConnector': {
      const ends = nodeFields(op, 'ends')
      const { connectorStart: start, connectorEnd: end } = ends
      if (!start || !end) throw new InvalidOpError('"ends" needs connectorStart and connectorEnd')
      const content: ConnectorContent = { start, end }
      if (ends.connectorLineType) content.lineType = ends.connectorLineType
      if (ends.connectorStartCap) content.startCap = ends.connectorStartCap
      if (ends.connectorEndCap) content.endCap = ends.connectorEndCap
      if (op.text !== undefined) content.text = text(op, 'text')
      const props = op.fields === undefined ? {} : nodeFields(op, 'fields')
      return encode(createConnector(g, text(op, 'parentId'), content, props).id)
    }
    case 'layoutConnector': {
      const options = { keepBox: optionalBool(op, 'keepBox') ?? false, capture: optionalBool(op, 'capture') ?? false }
      return encode(layoutConnector(g, node(op, run), undefined, options))
    }
    case 'connectorRoute': {
      const route = connectorRoute(g, node(op, run))
      if (!route) return encode(null)
      return `{"sides":${encode(route.sides)},"start":${encode(routeEnd(route.start))},"end":${encode(routeEnd(route.end))},"pieces":${pieces(route.pieces)}}`
    }
    case 'routeConnector': {
      const route = connectorRoute(g, node(op, run))
      if (!route) return encode(null)
      const lineType = oneOf(op, 'lineType', LINE_TYPES)
      return pieces(routeConnector(lineType, route.start, route.end, num(op, 'strokeWeight'), route.controls))
    }
    case 'hitsConnectorLine': {
      const target = node(op, run)
      const pad = op.pad === undefined ? 0 : num(op, 'pad')
      return encode(hitsConnectorLine(g, target, num(op, 'x'), num(op, 'y'), pad))
    }
    case 'polygonCorners':
      return encode(polygonCorners(node(op, run)))
    case 'polygonOutline':
      return encode(polygonOutline(node(op, run)))
    case 'outlineSVGPath':
      return encode(outlineSVGPath(polygonOutline(node(op, run))))
    // shared-styles.ts
    case 'sharedStyleRefKey':
      return encode(sharedStyleRefKey(oneOf(op, 'kind', STYLE_KINDS)))
    case 'sharedStyleLayers':
      return encode([...sharedStyleLayers(g)].map(([source, layer]) => [source, layer.id]))
    case 'getSharedStyles':
      return encode(getSharedStyles(g, oneOf(op, 'kind', STYLE_KINDS)))
    case 'rangeFontStyle': {
      const target = node(op, run)
      const runs = target.styleRuns
      const at = num(op, 'run')
      const styleRun = Number.isInteger(at) ? runs.at(at) : undefined
      if (at < 0 || !styleRun) throw new InvalidOpError(`no style run ${at}`)
      return encode(rangeFontStyle(target, styleRun.style))
    }
    // resize.ts
    case 'createResizeSnapshot':
      return canonicalNodeFields(createResizeSnapshot(node(op, run)))
    case 'collectResizeDescendants': {
      const snapshots = collectResizeDescendants(g, text(op, 'rootId'))
      if (!snapshots) return encode(null)
      return `[${[...snapshots].map(([id, snapshot]) => `[${encode(id)},${canonicalNodeFields(snapshot)}]`).join(',')}]`
    }
    case 'computeConstrainedResizeChanges': {
      const rootId = text(op, 'rootId')
      const root = nodeAt(run, rootId)
      const after = { width: num(op, 'width'), height: num(op, 'height') }
      const originals = collectResizeDescendants(g, rootId) ?? new Map()
      const changes = computeConstrainedResizeChanges(g, rootId, root, after, originals)
      return `[${[...changes].map(([id, fields]) => `[${encode(id)},${canonicalNodeFields(fields)}]`).join(',')}]`
    }
    case 'shapeGeometryChanges': {
      const target = node(op, run)
      return canonicalNodeFields(shapeGeometryChanges(target, num(op, 'width'), num(op, 'height')))
    }
    // scaling/
    case 'isRescalable':
      return encode(isRescalable(node(op, run)))
    case 'rescaleSubtree':
      return encode(rescaleSubtree(g, node(op, run)).map((layer) => layer.id))
    case 'scaleNodeChanges': {
      const target = node(op, run)
      return canonicalNodeFields(scaleNodeChanges(target, num(op, 'scale'), optionalBool(op, 'scalePosition') ?? false))
    }
    case 'rescaleNodeTreeChanges': {
      const root = node(op, run)
      const changes = rescaleNodeTreeChanges(g, rescaleSubtree(g, root), root.id, num(op, 'scale'))
      return `[${[...changes].map(([id, fields]) => `[${encode(id)},${canonicalNodeFields(fields)}]`).join(',')}]`
    }
    case 'assertRescaleFactor':
      assertRescaleFactor(num(op, 'scale'))
      return encode(undefined)
    case 'rescaleNodeTree':
      rescaleNodeTree(g, text(op, 'rootId'), num(op, 'scale'))
      return encode(undefined)
    // behaviours/model.ts
    case 'behaviourProperties':
      return encode(behaviourProperties(g, node(op, run)).map((definition) => definition.id))
    case 'missingBindings': {
      const owner = node(op, run)
      const behaviour = readBehaviour(owner)
      return encode(behaviour && missingBindings(g, owner, behaviour))
    }
    case 'styleDetachmentChanges': {
      const target = node(op, run)
      return canonicalNodeFields(styleDetachmentChanges(target, nodeFields(op, 'changes')))
    }
    default:
      return undefined
  }
}

/** Runs `script` with every S1 op plus this slice's; see the file comment and `core.ts`. */
export function runFeaturesScript(script: string): string {
  return runGraphScriptWith(script, featureOps)
}
