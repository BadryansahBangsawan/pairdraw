/**
 * Parity driver for the canvas input logic of `packages/vue/src/shared/input/**` and
 * `packages/vue/src/canvas/**` (lane U10, milestone 4).
 *
 * One sync entry `runCanvasInputScript(script)` takes a JSON script and returns a JSON result.
 * Each op calls the TS function at `003ed1ce49` with fake editor/text-editor objects that record
 * the calls it makes, in the same fields and order the Rust port reads. The Rust counterpart is
 * `rust/canvas-input-rs` over `rust/shared/canvas-input`.
 */
// @ts-nocheck
import { makeCanvas, setNow, useVirtualTimers, windowTarget } from './gesture-globals.mjs'
import { DECODER_ENUMS, ENUM_VALUES } from './generated-enums.ts'
import { effectScope, nextTick, ref } from 'vue'
import { createEditor } from '../../../packages/core/src/editor/create.ts'
import { opacityFromBuffer } from '../../../packages/core/src/editor/nodes.ts'
import { generatedFrameText } from '../../../packages/scene-graph/src/generated/index.ts'
import { useCanvasInput } from '../../../packages/vue/src/canvas/useCanvasInput.ts'
import { canonicalNode } from '../scene-graph/types/check.ts'
import { createClickCounter } from '../../../packages/vue/src/shared/input/click-count.ts'
import { isPastPointerDragThreshold } from '../../../packages/vue/src/shared/input/drag-threshold.ts'
import { createTextKeyDownHandler } from '../../../packages/vue/src/canvas/text-edit/keyboard.ts'
import {
  extendSelectionForDeletion,
  handleNavigationKey
} from '../../../packages/vue/src/canvas/text-edit/navigation.ts'
import {
  createTextListActions,
  listTypeOf,
  paragraphSpacingChanges,
  paragraphSpacingOf
} from '../../../packages/vue/src/canvas/text-edit/paragraphs.ts'
import {
  autoLayoutInsertIndex,
  computeAutoLayoutIndicatorForFrame
} from '../../../packages/vue/src/shared/input/auto-layout/index.ts'
import {
  autoLayoutValueAnchor,
  autoLayoutValueField,
  resolveAutoLayoutHover
} from '../../../packages/vue/src/shared/input/auto-layout/hover.ts'
import {
  autoLayoutDragChanges,
  hitAutoLayoutHandle,
  measureAutoLayoutHandles
} from '../../../packages/core/src/layout/auto-layout-handles.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import {
  collectFlowDrags,
  flowBlockBounds,
  flowOrder,
  flowSlot
} from '../../../packages/vue/src/shared/input/flow-reorder.ts'
import {
  cycleSafeTarget,
  findMoveDropTarget,
  reparentDroppedNodes
} from '../../../packages/vue/src/shared/input/drop-target.ts'
import { resolveShapeHandleHover } from '../../../packages/vue/src/shared/input/shape-handles.ts'
import {
  buildResizeCursor,
  buildRotationCursor,
  MOVE_CURSOR
} from '../../../packages/vue/src/shared/input/geometry.ts'
import {
  pressesTinyLayer,
  transformZoneAt
} from '../../../packages/core/src/geometry/transform-zones.ts'
import {
  cornerRadiusAtPoint,
  cornerRadiusChanges,
  dragsSingleCorner,
  pointCountAtPoint,
  starRatioAtPoint
} from '../../../packages/core/src/geometry/handles/shape.ts'
import {
  arcChanges,
  arcHandles
} from '../../../packages/core/src/geometry/handles/arc.ts'
import {
  computePixelGridSnap,
  resolveVertexSnap
} from '../../../packages/vue/src/shared/input/snap.ts'
import { selectedTopLevelGuideFrameId } from '../../../packages/vue/src/canvas/guides/input.ts'
import { hitTestGuides } from '../../../packages/core/src/canvas/guides/hit-test.ts'
import { computeGuideRedline } from '../../../packages/core/src/canvas/guides/redlines.ts'
import {
  editVerticesInRect,
  hitTestEditHandle,
  hitTestEditRegion,
  hitTestEditSegment,
  hitTestEditVertex,
  isEndpoint
} from '../../../packages/vue/src/shared/input/vector/hit-test.ts'
import { handleNodeEditDoubleClick } from '../../../packages/vue/src/canvas/vector-input/double-click.ts'
import { updateNodeEditHover } from '../../../packages/vue/src/canvas/vector-input/input.ts'
import { handleBendHandleMove } from '../../../packages/vue/src/canvas/vector-input/bend.ts'
import { createVectorEditActions } from '../../../src/app/editor/vector/create.ts'
import { createPenActions } from '../../../src/app/editor/pen/create.ts'
import { editedGradientLayout } from '../../../packages/core/src/editor/gradient-edit.ts'
import { editedImageLayout } from '../../../packages/core/src/editor/image-edit.ts'
import {
  connectorRouteHandles,
  connectorScreenEnds
} from '../../../packages/core/src/geometry/connectors.ts'
import {
  buildConnectorSublayers,
  layoutConnector
} from '../../../packages/scene-graph/src/connectors/index.ts'

import { runNodeEditKey } from '../../../src/app/shell/keyboard/node-edit.ts'

const asObject = (value) =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? value : null
const text = (value) => (typeof value === 'string' ? value : '')
const num = (value) => (typeof value === 'number' ? value : 0)
const flag = (value, fallback) => (typeof value === 'boolean' ? value : fallback)

function keyEvent(op) {
  return {
    code: text(op.code),
    shiftKey: flag(op.shift, false),
    altKey: flag(op.alt, false),
    metaKey: flag(op.meta, false),
    ctrlKey: flag(op.ctrl, false)
  }
}

function fakeTextEditor(actions) {
  const rec = (name) => (...args) => {
    if (args.length === 0) actions.push(name)
    else actions.push(`${name}(${args.map((a) => String(a)).join(',')})`)
  }
  return {
    selectAll: rec('selectAll'),
    moveLeft: rec('moveLeft'),
    moveRight: rec('moveRight'),
    moveWordLeft: rec('moveWordLeft'),
    moveWordRight: rec('moveWordRight'),
    moveToLineStart: rec('moveToLineStart'),
    moveToLineEnd: rec('moveToLineEnd'),
    moveUp: rec('moveUp'),
    moveDown: rec('moveDown')
  }
}

const LIST_TYPES = new Set(['NONE', 'UNORDERED', 'ORDERED'])

function readStyle(raw) {
  const src = asObject(raw) ?? {}
  const style = {
    listType: LIST_TYPES.has(text(src.listType)) ? text(src.listType) : 'NONE',
    indentation: num(src.indentation)
  }
  for (const field of ['listSpacing', 'paragraphSpacing', 'paragraphIndent']) {
    if (typeof src[field] === 'number') style[field] = src[field]
  }
  return style
}

function serializeStyle(style) {
  const out = { listType: text(style.listType) || 'NONE', indentation: num(style.indentation) }
  for (const field of ['listSpacing', 'paragraphSpacing', 'paragraphIndent']) {
    if (typeof style[field] === 'number') out[field] = style[field]
  }
  return out
}

function serializeStyles(styles) {
  return (Array.isArray(styles) ? styles : []).map(serializeStyle)
}

function readNode(raw) {
  const src = asObject(raw) ?? {}
  return {
    id: text(src.id),
    text: text(src.text),
    textParagraphs: Array.isArray(src.textParagraphs) ? src.textParagraphs.map(readStyle) : [],
    listSpacing: num(src.listSpacing),
    paragraphSpacing: num(src.paragraphSpacing),
    paragraphIndent: num(src.paragraphIndent)
  }
}

function readEditing(op, node) {
  const editing = flag(op.editing, true)
  const selection =
    Array.isArray(op.selection) && op.selection.length >= 2 &&
    typeof op.selection[0] === 'number' && typeof op.selection[1] === 'number'
      ? [op.selection[0], op.selection[1]]
      : null
  const cursor = num(op.cursor)
  const store = {
    state: { editingTextId: editing ? node.id : null },
    textEditor: editing
      ? {
          state: { cursor },
          getSelectionRange: () => selection,
          rebuildParagraph: () => {}
        }
      : null
  }
  return { store, editing, selection, cursor }
}

const NODE_TYPE_SET = new Set([
  'RECTANGLE',
  'POLYGON',
  'STAR',
  'ELLIPSE',
  'FRAME',
  'GROUP',
  'COMPONENT',
  'INSTANCE',
  'TEXT',
  'VECTOR',
  'LINE',
  'SLICE',
  'SECTION',
  'BOOLEAN_OPERATION',
  'COMPONENT_SET',
  'STICKY',
  'SHAPE_WITH_TEXT',
  'CONNECTOR',
  'ROUNDED_RECTANGLE',
  'SCRIPT',
  'CANVAS'
])
const NUMBER_PROPS = [
  'x', 'y', 'width', 'height', 'rotation', 'cornerRadius', 'topLeftRadius',
  'topRightRadius', 'bottomRightRadius', 'bottomLeftRadius', 'pointCount',
  'starInnerRadius', 'itemSpacing', 'counterAxisSpacing', 'paddingTop', 'paddingRight',
  'paddingBottom', 'paddingLeft', 'cornerSmoothing', 'minWidth', 'minHeight', 'maxWidth',
  'maxHeight'
]
const BOOL_PROPS = [
  'independentCorners', 'visible', 'locked', 'flipX', 'flipY', 'clipsContent',
  'autoRename', 'hangingList'
]
const ENUM_PROPS = {
  layoutMode: ['HORIZONTAL', 'VERTICAL', 'NONE'],
  layoutWrap: ['NO_WRAP', 'WRAP'],
  primaryAxisAlign: ['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN'],
  counterAxisAlign: ['MIN', 'CENTER', 'MAX', 'BASELINE'],
  layoutPositioning: ['AUTO', 'ABSOLUTE'],
  layoutDirection: ['AUTO', 'LTR', 'RTL']
}

const IMAGE_BYTES = Uint8Array.from(
  atob('iVBORw0KGgoAAAANSUhEUgAAAAQAAAAGCAIAAABrW6giAAAAEElEQVR4nGM4kWIERwyUcgAOWSDR5Wg07AAAAABJRU5ErkJggg=='),
  (c) => c.charCodeAt(0)
)
const FILL_TYPES = ['SOLID', 'IMAGE', 'GRADIENT_LINEAR', 'GRADIENT_RADIAL', 'GRADIENT_ANGULAR', 'GRADIENT_DIAMOND']
const IMAGE_MODES = ['FILL', 'FIT', 'CROP', 'TILE']
const MAGNETS = ['NONE', 'AUTO', 'AUTO_HORIZONTAL', 'TOP', 'RIGHT', 'BOTTOM', 'LEFT', 'CENTER', 'EDGE', 'ABSOLUTE']
const LINE_TYPES = ['ELBOWED', 'STRAIGHT', 'CURVED']
const CAPS = ['NONE', 'ROUND', 'SQUARE', 'ARROW_LINES', 'ARROW_EQUILATERAL', 'TRIANGLE_FILLED', 'DIAMOND_FILLED', 'CIRCLE_FILLED']

function finite(value) {
  return typeof value === 'number' && Number.isFinite(value)
}


function invalidEnum(where, value) {
  throw new Error(`invalid enum ${where}: ${String(value)}`)
}

/** Refuse a string outside the enum generated types name for `field`. */
function checkEnumFields(obj, fields, where) {
  if (!obj || typeof obj !== 'object' || Array.isArray(obj)) return
  for (const key of Object.keys(fields)) {
    if (!Object.hasOwn(obj, key)) continue
    const allowed = fields[key]
    const value = obj[key]
    if (typeof value !== 'string' || !allowed.includes(value)) invalidEnum(`${where}.${key}`, value)
  }
}

function checkEnumArray(value, fields, where) {
  if (!Array.isArray(value)) return
  value.forEach((item, index) => checkEnumFields(item, fields, `${where}[${index}]`))
}

const EFFECT_TYPE_VALUES = [
  ...ENUM_VALUES.NoiseEffectType,
  ...ENUM_VALUES.ShadowEffectType,
  ...ENUM_VALUES.ShaderEffectType,
  ...ENUM_VALUES.TextureEffectType
]

/**
 * The Rust port decodes a `restyle` patch into the generated enum types; refuse a field value
 * outside the matching enum at the same point, taken from the generated decode tables.
 */
function validatePatchEnums(changes, prefix = 'changes') {
  if (!changes || typeof changes !== 'object' || Array.isArray(changes)) return
  const D = DECODER_ENUMS
  checkEnumFields(changes, D.decode_node_patch, prefix)
  checkEnumArray(changes.strokes, D.decode_stroke, `${prefix}.strokes`)
  checkEnumArray(changes.fills, D.decode_fill, `${prefix}.fills`)
  checkEnumArray(changes.connectorControlPoints, D.decode_connector_control_point, `${prefix}.connectorControlPoints`)
  checkEnumArray(changes.guides, D.decode_canvas_guide, `${prefix}.guides`)
  checkEnumArray(changes.layoutGrids, D.decode_layout_grid, `${prefix}.layoutGrids`)
  checkEnumArray(changes.gridTemplateRows, D.decode_grid_track, `${prefix}.gridTemplateRows`)
  checkEnumArray(changes.gridTemplateColumns, D.decode_grid_track, `${prefix}.gridTemplateColumns`)
  checkEnumArray(changes.textParagraphs, D.decode_text_paragraph_style, `${prefix}.textParagraphs`)
  checkEnumArray(changes.measurements, D.decode_annotation_measurement, `${prefix}.measurements`)
  checkEnumArray(changes.componentPropertyDefinitions, D.decode_component_property_definition, `${prefix}.componentPropertyDefinitions`)
  checkEnumArray(changes.componentPropertyReferences, D.decode_component_property_reference, `${prefix}.componentPropertyReferences`)
  for (const key of ['connectorStart', 'connectorEnd']) {
    checkEnumFields(changes[key], D.decode_connector_endpoint, `${prefix}.${key}`)
  }
  checkEnumFields(changes.connectorLabelPosition, D.decode_connector_label_position, `${prefix}.connectorLabelPosition`)
  const network = asObject(changes.vectorNetwork)
  if (network) {
    checkEnumArray(network.vertices, D.decode_vector_vertex, `${prefix}.vectorNetwork.vertices`)
    checkEnumArray(network.regions, D.decode_vector_region, `${prefix}.vectorNetwork.regions`)
  }
  if (Array.isArray(changes.effects)) {
    changes.effects.forEach((effect, index) => {
      const item = asObject(effect)
      if (!item) return
      const where = `${prefix}.effects[${index}]`
      if ('type' in item && (typeof item.type !== 'string' || !EFFECT_TYPE_VALUES.includes(item.type))) invalidEnum(`${where}.type`, item.type)
      if ('blendMode' in item && (typeof item.blendMode !== 'string' || !ENUM_VALUES.BlendMode.includes(item.blendMode))) invalidEnum(`${where}.blendMode`, item.blendMode)
      if ('noiseType' in item && (typeof item.noiseType !== 'string' || !ENUM_VALUES.NoiseType.includes(item.noiseType))) invalidEnum(`${where}.noiseType`, item.noiseType)
    })
  }
  checkEnumArray(changes.exportSettings, D.decode_export_setting, `${prefix}.exportSettings`)
  for (const key of ['fillGeometry', 'strokeGeometry']) {
    const list = changes[key]
    if (!Array.isArray(list)) continue
    checkEnumArray(list, D.decode_geometry_path, `${prefix}.${key}`)
    list.forEach((path, index) => {
      const item = asObject(path)
      if (item) checkEnumArray(item.fills, D.decode_fill, `${prefix}.${key}[${index}].fills`)
    })
  }
  for (const key of ['letterSpacing', 'lineHeight']) {
    if (changes[key] && typeof changes[key] === 'object' && !Array.isArray(changes[key])) {
      checkEnumFields(changes[key], D.decode_text_length, `${prefix}.${key}`)
    }
  }
  if (Array.isArray(changes.styleRuns)) {
    changes.styleRuns.forEach((run, index) => {
      const style = asObject(asObject(run)?.style)
      const where = `${prefix}.styleRuns[${index}].style`
      checkEnumFields(style, D.decode_character_style_override, where)
      if (style) {
        checkEnumArray(style.fills, D.decode_fill, `${where}.fills`)
        checkEnumFields(style.hyperlink, D.decode_hyperlink_target, `${where}.hyperlink`)
      }
    })
  }
}

function sanitizeColor(raw) {
  const src = asObject(raw)
  if (!src) return null
  if (!finite(src.r) || !finite(src.g) || !finite(src.b) || !finite(src.a)) return null
  return { r: src.r, g: src.g, b: src.b, a: src.a }
}

function sanitizeMatrix(raw) {
  const src = asObject(raw)
  if (!src) return null
  for (const key of ['m00', 'm01', 'm02', 'm10', 'm11', 'm12']) if (!finite(src[key])) return null
  return { m00: src.m00, m01: src.m01, m02: src.m02, m10: src.m10, m11: src.m11, m12: src.m12 }
}

function sanitizeFills(raw) {
  if (!Array.isArray(raw)) return null
  const out = []
  for (const item of raw) {
    const src = asObject(item)
    if (!src) continue
    const type = FILL_TYPES.includes(src.type) ? src.type : 'SOLID'
    const color = sanitizeColor(src.color) ?? { r: 0, g: 0, b: 0, a: 1 }
    const opacity = finite(src.opacity) ? src.opacity : 1
    const visible = typeof src.visible === 'boolean' ? src.visible : true
    const fill = { type, color, opacity, visible }
    if (Array.isArray(src.gradientStops)) {
      const stops = []
      for (const entry of src.gradientStops) {
        const stop = asObject(entry)
        const stopColor = stop && sanitizeColor(stop.color)
        if (!stop || !stopColor || !finite(stop.position)) continue
        stops.push({ color: stopColor, position: stop.position })
      }
      fill.gradientStops = stops
    }
    if (src.gradientTransform) {
      const t = sanitizeMatrix(src.gradientTransform)
      if (t) fill.gradientTransform = t
    }
    if (typeof src.imageHash === 'string') fill.imageHash = src.imageHash
    if (IMAGE_MODES.includes(src.imageScaleMode)) fill.imageScaleMode = src.imageScaleMode
    if (src.imageTransform) {
      const t = sanitizeMatrix(src.imageTransform)
      if (t) fill.imageTransform = t
    }
    if (finite(src.imageRotation)) fill.imageRotation = src.imageRotation
    if (finite(src.scale)) fill.scale = src.scale
    out.push(fill)
  }
  return out
}

function sanitizeEndpoint(raw) {
  const src = asObject(raw)
  if (!src) return null
  const magnet = MAGNETS.includes(src.magnet) ? src.magnet : 'AUTO'
  const pos = asObject(src.position)
  const position = pos && finite(pos.x) && finite(pos.y) ? { x: pos.x, y: pos.y } : { x: 0, y: 0 }
  const nodeId = typeof src.nodeId === 'string' ? src.nodeId : null
  return { magnet, nodeId, position }
}

function sanitizeProps(raw) {
  validatePatchEnums(raw, 'props')
  const src = asObject(raw) ?? {}
  const out = {}
  for (const key of NUMBER_PROPS) {
    if (typeof src[key] === 'number' && Number.isFinite(src[key])) out[key] = src[key]
  }
  for (const key of BOOL_PROPS) {
    if (typeof src[key] === 'boolean') out[key] = src[key]
  }
  for (const [key, allowed] of Object.entries(ENUM_PROPS)) {
    if (typeof src[key] === 'string' && allowed.includes(src[key])) out[key] = src[key]
  }
  if (typeof src.name === 'string') out.name = src.name
  if (typeof src.text === 'string') out.text = src.text
  if (Array.isArray(src.guides)) {
    const guides = []
    for (const item of src.guides) {
      const guide = asObject(item)
      if (!guide) continue
      const axis = text(guide.axis)
      if (axis !== 'x' && axis !== 'y') continue
      if (typeof guide.position !== 'number' || !Number.isFinite(guide.position)) continue
      guides.push({
        axis,
        id: typeof guide.id === 'string' ? guide.id : '',
        position: guide.position
      })
    }
    out.guides = guides
  }
  const network = asObject(src.vectorNetwork)
  if (network) {
    const verticesRaw = Array.isArray(network.vertices) ? network.vertices : []
    const segmentsRaw = Array.isArray(network.segments) ? network.segments : []
    const regionsRaw = Array.isArray(network.regions) ? network.regions : []
    const vertices = []
    let valid = verticesRaw.length > 0 || (segmentsRaw.length === 0 && regionsRaw.length === 0)
    for (const item of verticesRaw) {
      const v = asObject(item)
      if (!v || typeof v.x !== 'number' || !Number.isFinite(v.x) || typeof v.y !== 'number' || !Number.isFinite(v.y)) {
        valid = false
        break
      }
      const kept = { x: v.x, y: v.y }
      if (typeof v.strokeCap === 'string') kept.strokeCap = v.strokeCap
      if (typeof v.strokeJoin === 'string') kept.strokeJoin = v.strokeJoin
      if (typeof v.cornerRadius === 'number' && Number.isFinite(v.cornerRadius)) kept.cornerRadius = v.cornerRadius
      if (['NONE', 'ANGLE', 'ANGLE_AND_LENGTH'].includes(v.handleMirroring)) kept.handleMirroring = v.handleMirroring
      vertices.push(kept)
    }
    const segments = []
    const inRange = (n) => typeof n === 'number' && Number.isInteger(n) && n >= 0 && n < vertices.length
    if (valid) {
      for (const item of segmentsRaw) {
        const seg = asObject(item)
        const ts = seg && asObject(seg.tangentStart)
        const te = seg && asObject(seg.tangentEnd)
        if (
          !seg || !ts || !te || !inRange(seg.start) || !inRange(seg.end) ||
          typeof ts.x !== 'number' || !Number.isFinite(ts.x) ||
          typeof ts.y !== 'number' || !Number.isFinite(ts.y) ||
          typeof te.x !== 'number' || !Number.isFinite(te.x) ||
          typeof te.y !== 'number' || !Number.isFinite(te.y)
        ) {
          valid = false
          break
        }
        segments.push({
          start: seg.start,
          end: seg.end,
          tangentStart: { x: ts.x, y: ts.y },
          tangentEnd: { x: te.x, y: te.y }
        })
      }
    }
    const regions = []
    if (valid) {
      for (const item of regionsRaw) {
        const r = asObject(item)
        if (!r || (r.windingRule !== 'NONZERO' && r.windingRule !== 'EVENODD') || !Array.isArray(r.loops)) {
          valid = false
          break
        }
        const loops = []
        for (const loopRaw of r.loops) {
          if (!Array.isArray(loopRaw)) { valid = false; break }
          const loop = []
          for (const idx of loopRaw) {
            if (typeof idx !== 'number' || !Number.isInteger(idx) || idx < 0 || idx >= segments.length) {
              valid = false
              break
            }
            loop.push(idx)
          }
          if (!valid) break
          loops.push(loop)
        }
        if (!valid) break
        regions.push({ windingRule: r.windingRule, loops })
      }
    }
    if (valid) out.vectorNetwork = { vertices, segments, regions }
  }
  const arc = asObject(src.arcData)
  if (
    arc &&
    typeof arc.startingAngle === 'number' && Number.isFinite(arc.startingAngle) &&
    typeof arc.endingAngle === 'number' && Number.isFinite(arc.endingAngle) &&
    typeof arc.innerRadius === 'number' && Number.isFinite(arc.innerRadius)
  ) {
    out.arcData = {
      startingAngle: arc.startingAngle,
      endingAngle: arc.endingAngle,
      innerRadius: arc.innerRadius
    }
  }
  const fills = sanitizeFills(src.fills)
  if (fills) out.fills = fills
  const start = sanitizeEndpoint(src.connectorStart)
  if (start) out.connectorStart = start
  const end = sanitizeEndpoint(src.connectorEnd)
  if (end) out.connectorEnd = end
  if (LINE_TYPES.includes(src.connectorLineType)) out.connectorLineType = src.connectorLineType
  if (CAPS.includes(src.connectorStartCap)) out.connectorStartCap = src.connectorStartCap
  if (CAPS.includes(src.connectorEndCap)) out.connectorEndCap = src.connectorEndCap
  return out
}

function buildGraph(rawNodes) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  for (const raw of Array.isArray(rawNodes) ? rawNodes : []) {
    const spec = asObject(raw) ?? {}
    validatePatchEnums(spec, 'node')
    const id = text(spec.id)
    const rawType = text(spec.type)
    const type = NODE_TYPE_SET.has(rawType) ? rawType : 'RECTANGLE'
    const parentRaw = spec.parentId
    const parentId =
      typeof parentRaw === 'string'
        ? parentRaw === '$page'
          ? page
          : parentRaw
        : page
    graph.createNodeWithId(id, type, parentId, sanitizeProps(spec.props))
  }
  return { graph, page }
}

function stringList(value) {
  return Array.isArray(value) ? value.filter((item) => typeof item === 'string') : []
}

function indicatorJson(value) {
  if (!value) return null
  return {
    parentId: text(value.parentId),
    index: num(value.index),
    x: num(value.x),
    y: num(value.y),
    length: num(value.length),
    direction: text(value.direction)
  }
}

function hitJson(hit) {
  if (!hit) return null
  if (text(hit.kind) === 'padding') return { kind: 'padding', side: text(hit.side) }
  if (text(hit.kind) === 'gap') {
    return { kind: 'gap', axis: text(hit.axis), index: num(hit.index) }
  }
  return null
}

function hoverJson(hover) {
  if (!hover) return null
  const kind = text(hover.kind)
  if (kind === 'padding' || kind === 'padding-value') {
    return { nodeId: text(hover.nodeId), kind, side: text(hover.side) }
  }
  if (kind === 'spacing' || kind === 'spacing-value') {
    return {
      nodeId: text(hover.nodeId),
      kind,
      axis: text(hover.axis),
      index: num(hover.index)
    }
  }
  if (kind === 'children') return { nodeId: text(hover.nodeId), kind, index: num(hover.index) }
  return { nodeId: text(hover.nodeId), kind }
}

const NODE_KINDS = new Set([
  'RECTANGLE',
  'POLYGON',
  'STAR',
  'ELLIPSE',
  'FRAME',
  'GROUP',
  'COMPONENT',
  'INSTANCE',
  'TEXT',
  'VECTOR',
  'LINE',
  'SLICE',
  'SECTION',
  'BOOLEAN_OPERATION',
  'COMPONENT_SET',
  'STICKY',
  'SHAPE_WITH_TEXT',
  'CONNECTOR'
])

function readHandleNode(raw, fallbackId) {
  validatePatchEnums(raw, 'node')
  const src = asObject(raw) ?? {}
  const rawType = text(src.type)
  const rawMode = text(src.layoutMode)
  const rawWrap = text(src.layoutWrap)
  const rawAlign = text(src.primaryAxisAlign)
  const rawPositioning = text(src.layoutPositioning)
  const node = {
    id: typeof src.id === 'string' ? src.id : fallbackId,
    type: NODE_KINDS.has(rawType) ? rawType : 'RECTANGLE',
    x: num(src.x),
    y: num(src.y),
    width: num(src.width),
    height: num(src.height),
    layoutMode: rawMode === 'HORIZONTAL' || rawMode === 'VERTICAL' ? rawMode : 'NONE',
    layoutWrap: rawWrap === 'WRAP' ? 'WRAP' : 'NO_WRAP',
    primaryAxisAlign:
      rawAlign === 'CENTER' || rawAlign === 'MAX' || rawAlign === 'SPACE_BETWEEN'
        ? rawAlign
        : 'MIN',
    layoutPositioning: rawPositioning === 'ABSOLUTE' ? 'ABSOLUTE' : 'AUTO',
    visible: typeof src.visible === 'boolean' ? src.visible : true,
    itemSpacing: num(src.itemSpacing),
    counterAxisSpacing: num(src.counterAxisSpacing),
    paddingTop: num(src.paddingTop),
    paddingRight: num(src.paddingRight),
    paddingBottom: num(src.paddingBottom),
    paddingLeft: num(src.paddingLeft)
  }
  return node
}

function readFlow(raw) {
  const src = asObject(raw) ?? {}
  return {
    parentId: text(src.parentId),
    ids: stringList(src.ids),
    others: stringList(src.others),
    start: Math.trunc(num(src.start))
  }
}

function fakeDropEditor(graph, page, exclude) {
  return {
    graph,
    state: { currentPageId: page, selectedIds: new Set(exclude) },
    acceptingParent(id) {
      let current = id
      for (;;) {
        const node = graph.getNode(current)
        if (node?.type === 'SLICE' && node.parentId) {
          current = node.parentId
          continue
        }
        return current
      }
    },
    acceptsChildren(id) {
      return graph.getNode(id)?.type !== 'SLICE'
    }
  }
}

function flowJson(flow) {
  if (!flow) return null
  return {
    parentId: text(flow.parentId),
    ids: stringList(flow.ids),
    others: stringList(flow.others),
    start: num(flow.start)
  }
}

function shapeState(op, nodeId) {
  const selectedRaw = op.selectedIds
  const selected = Array.isArray(selectedRaw) ? stringList(selectedRaw) : nodeId ? [nodeId] : []
  return {
    activeTool: text(op.activeTool) || 'SELECT',
    selectedIds: new Set(selected),
    editingTextId: flag(op.editingText, false) ? 'editing' : null,
    nodeEditState: flag(op.nodeEdit, false) ? {} : null,
    penState: flag(op.pen, false) ? {} : null,
    gradientEdit: flag(op.gradient, false) ? {} : null,
    zoom: num(op.zoom),
    panX: num(op.panX),
    panY: num(op.panY),
    rotationPreview: null
  }
}

function nodeWorld(op) {
  const spec = asObject(op.node) ?? {}
  const id = text(spec.id) || 'n'
  const type = text(spec.type) || 'RECTANGLE'
  const props = asObject(spec.props) ?? {}
  const { graph, page } = buildGraph([
    { id, type, parentId: '$page', props },
    ...(Array.isArray(op.extraNodes) ? op.extraNodes : [])
  ])
  return { graph, page, node: graph.getNode(id), id }
}

function changesJson(changes) {
  const out = {}
  for (const [key, value] of Object.entries(changes)) {
    if (typeof value === 'boolean') out[key] = value
    else if (typeof value === 'number') out[key] = value
  }
  return out
}

function arcJson(arc) {
  return {
    startingAngle: num(arc?.startingAngle),
    endingAngle: num(arc?.endingAngle),
    innerRadius: num(arc?.innerRadius)
  }
}

function guideJson(guide) {
  if (!guide) return null
  return {
    axis: text(guide.axis),
    position: num(guide.position),
    from: num(guide.from),
    to: num(guide.to),
    marks: Array.isArray(guide.marks) ? guide.marks.map(num) : undefined
  }
}

function redlineJson(redline) {
  if (!redline) return null
  const segment = asObject(redline.segment) ?? {}
  return {
    segment: {
      axis: text(segment.axis),
      from: num(segment.from),
      to: num(segment.to),
      value: num(segment.value),
      cross: num(segment.cross)
    },
    targetId: text(redline.targetId)
  }
}

const EDIT_NUMBER_LISTS = ['selectedVertexIndices', 'selectedSegmentIndices', 'selectedHandles', 'selectedRegions']

function readEditState(raw) {
  const src = asObject(raw)
  if (!src) return null
  const vec = (value) => {
    const entry = asObject(value) ?? {}
    return { x: num(entry.x), y: num(entry.y) }
  }
  const vertices = (Array.isArray(src.vertices) ? src.vertices : []).map(vec)
  const segments = (Array.isArray(src.segments) ? src.segments : []).map((rawSegment) => {
    const segment = asObject(rawSegment) ?? {}
    return {
      start: num(segment.start),
      end: num(segment.end),
      tangentStart: vec(segment.tangentStart),
      tangentEnd: vec(segment.tangentEnd)
    }
  })
  const regions = Array.isArray(src.regions) ? src.regions : []
  const numbers = (value) =>
    Array.isArray(value) ? value.filter((item) => typeof item === 'number' && Number.isFinite(item)) : []
  const infoRaw = asObject(src.hoveredHandleInfo)
  const hoveredHandleInfo = infoRaw
    ? { segmentIndex: num(infoRaw.segmentIndex), tangentField: text(infoRaw.tangentField) }
    : null
  const hoveredRegion =
    typeof src.hoveredRegion === 'number' && Number.isFinite(src.hoveredRegion)
      ? src.hoveredRegion
      : null
  const state = {
    nodeId: text(src.nodeId),
    vertices,
    segments,
    regions,
    selectedVertexIndices: new Set(numbers(src.selectedVertexIndices)),
    selectedSegmentIndices: new Set(numbers(src.selectedSegmentIndices)),
    selectedHandles: new Set(numbers(src.selectedHandles)),
    selectedRegions: new Set(numbers(src.selectedRegions)),
    cutTool: flag(src.cutTool, false),
    hoveredHandleInfo,
    hoveredRegion
  }
  return state
}

function editEditor(state, zoom, extra = {}) {
  return {
    graph: null,
    state: { nodeEditState: state, zoom, activeTool: text(extra.activeTool) || 'SELECT' },
    requestRepaint: extra.requestRepaint ?? (() => {}),
    ...(extra.methods ?? {})
  }
}

function hitHandleJson(hit) {
  if (!hit) return null
  return {
    segmentIndex: num(hit.segmentIndex),
    tangentField: text(hit.tangentField),
    vertexIndex: num(hit.vertexIndex)
  }
}

function gestureNode(node) {
  return { id: node.id, canonical: canonicalNode(node) }
}

function gestureDrag(drag) {
  if (!drag) return null
  if (drag.type === 'move') {
    return {
      type: 'move',
      startX: drag.startX,
      startY: drag.startY,
      currentX: drag.currentX,
      currentY: drag.currentY,
      appliedDx: drag.appliedDx,
      appliedDy: drag.appliedDy,
      dragStarted: !!drag.dragStarted,
      duplicated: !!drag.duplicated,
      keepParents: !!drag.keepParents,
      originals: [...drag.originals].map(([id, o]) => [id, o.x, o.y, o.parentId]),
      clickDeselectsId: drag.clickDeselectsId ?? null,
      selectOnClick: drag.selectOnClick ?? null,
      autoLayoutParentId: drag.autoLayoutParentId ?? null,
      brokeFromAutoLayout: !!drag.brokeFromAutoLayout,
      flowSlots: Array.isArray(drag.flowSlots) ? [...drag.flowSlots] : null
    }
  }
  return { type: drag.type }
}

const TEXT_CHAR_WIDTH = 10
const TEXT_LINE_HEIGHT = 20

function fakeParagraph(text) {
  const lines = []
  let start = 0
  for (let i = 0; i <= text.length; i++) {
    if (i === text.length || text.charCodeAt(i) === 10) {
      lines.push({ start, end: i })
      start = i + 1
    }
  }
  const metrics = (line) => {
    let end = line.end
    while (end > line.start && /\s/.test(text[end - 1])) end--
    return { startIndex: line.start, endExcludingWhitespaces: end, height: TEXT_LINE_HEIGHT }
  }
  return {
    delete() {},
    getHeight() {
      return lines.length * TEXT_LINE_HEIGHT
    },
    getGlyphPositionAtCoordinate(x, y) {
      const index = Math.max(
        0,
        Math.min(lines.length - 1, Math.floor(y / TEXT_LINE_HEIGHT))
      )
      const line = lines[index]
      let relative = Math.floor(x / TEXT_CHAR_WIDTH + 0.5)
      if (!(relative >= 0)) relative = 0
      relative = Math.min(relative, line.end - line.start)
      return { pos: line.start + relative }
    },
    getLineNumberAt(pos) {
      let current = 0
      for (let i = 0; i < lines.length; i++) if (pos >= lines[i].start) current = i
      return current
    },
    getLineMetricsAt(index) {
      const line = lines[index]
      return line ? metrics(line) : null
    },
    getLineMetrics() {
      return lines.map(metrics)
    }
  }
}

function gestureSnapshot(editor, graph, input) {
  let depth = 0
  while (editor.undo.peekUndo(depth) !== undefined) depth++
  const state = editor.state
  const indicator = state.layoutInsertIndicator
  const rotation = state.rotationPreview
  const hover = state.autoLayoutHover
  const shapeHover = state.shapeHandleHover
  const guides = Array.isArray(state.snapGuides) ? state.snapGuides : []
  const gradientLayoutRaw = editedGradientLayout(graph, state.gradientEdit ?? null, state)
  const gradientLayout = gradientLayoutRaw
    ? {
        type: gradientLayoutRaw.type,
        dots: gradientLayoutRaw.dots.map((d) => ({ handle: d.handle, point: d.point })),
        line: gradientLayoutRaw.line,
        ellipse: gradientLayoutRaw.ellipse ?? null,
        stops: gradientLayoutRaw.stops
      }
    : null
  const imageCropLayout = editedImageLayout(graph, state.imageEdit ?? null, state) ?? null
  const onlySelected =
    state.selectedIds.size === 1 ? graph.getNode([...state.selectedIds][0]) : null
  const connector =
    onlySelected?.type === 'CONNECTOR' ? onlySelected : null
  const connectorEnds = connector
    ? connectorScreenEnds(graph, connector, state, state.rotationPreview ?? null)
    : null
  const routeHandles = connector
    ? connectorRouteHandles(graph, connector, state, state.rotationPreview ?? null)
    : null
  return {
    gradientEdit: state.gradientEdit
      ? {
          nodeId: text(state.gradientEdit.nodeId),
          paint: text(state.gradientEdit.paint) || 'fills',
          index: num(state.gradientEdit.index),
          stop: num(state.gradientEdit.stop)
        }
      : null,
    gradientLayout,
    imageEdit: state.imageEdit
      ? { nodeId: text(state.imageEdit.nodeId), index: num(state.imageEdit.index) }
      : null,
    imageCropLayout: imageCropLayout
      ? {
          frame: imageCropLayout.frame.map((p) => ({ x: p.x, y: p.y })),
          image: imageCropLayout.image.map((p) => ({ x: p.x, y: p.y })),
          croppable: !!imageCropLayout.croppable
        }
      : null,
    connectorScreenEnds: connectorEnds
      ? { start: connectorEnds.start, end: connectorEnds.end }
      : null,
    connectorRouteHandles: routeHandles
      ? routeHandles.map((h) =>
          h.kind === 'curve'
            ? { kind: 'curve', at: h.at }
            : { kind: 'segment', index: h.index, at: h.at, vertical: h.vertical, length: h.length }
        )
      : null,
    connectorTarget: state.connectorTarget
      ? { nodeId: state.connectorTarget.nodeId, magnet: state.connectorTarget.magnet }
      : null,
    nodes: [...graph.getAllNodes()]
      .map((node) => gestureNode(node))
      .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)),
    selectedIds: [...state.selectedIds],
    enteredContainerId: state.enteredContainerId ?? null,
    editingTextId: state.editingTextId ?? null,
    textEdit: editor.textEditor?.state
      ? {
          nodeId: editor.textEditor.state.nodeId,
          text: editor.textEditor.state.text,
          cursor: editor.textEditor.state.cursor,
          selectionAnchor: editor.textEditor.state.selectionAnchor ?? null
        }
      : null,
    pencil: state.pencilState
      ? {
          points: structuredClone(state.pencilState.points),
          preview: {
            color: structuredClone(state.pencilState.preview.color),
            weight: state.pencilState.preview.weight
          }
        }
      : null,
    autoLayoutValueEdit: input.autoLayoutValueEdit?.value
      ? {
          nodeId: input.autoLayoutValueEdit.value.nodeId,
          field: input.autoLayoutValueEdit.value.field,
          gap: input.autoLayoutValueEdit.value.gap,
          value: input.autoLayoutValueEdit.value.value
        }
      : null,
    cursor: input.cursorOverride.value ?? null,
    drag: gestureDrag(input.drag.value),
    snapGuides: guides.map((guide) => ({
      axis: text(guide.axis),
      position: guide.position,
      from: guide.from,
      to: guide.to,
      marks: Array.isArray(guide.marks) ? [...guide.marks] : null,
      spacing: guide.spacing === true
    })),
    guides: {
      preview: state.guides.preview
        ? {
            ownerId: state.guides.preview.ownerId,
            axis: text(state.guides.preview.axis),
            position: state.guides.preview.position,
            ...(state.guides.preview.source
              ? {
                  source: {
                    ownerId: state.guides.preview.source.ownerId,
                    guideId: state.guides.preview.source.guideId
                  }
                }
              : {})
          }
        : null,
      hovered: state.guides.hovered
        ? { ownerId: state.guides.hovered.ownerId, guideId: state.guides.hovered.guideId }
        : null,
      selected: state.guides.selected
        ? { ownerId: state.guides.selected.ownerId, guideId: state.guides.selected.guideId }
        : null,
      redline: redlineJson(state.guides.redline ?? null)
    },
    dropTargetId: state.dropTargetId ?? null,
    layoutInsertIndicator: indicator
      ? {
          parentId: indicator.parentId,
          index: indicator.index,
          x: indicator.x,
          y: indicator.y,
          length: indicator.length,
          direction: indicator.direction
        }
      : null,
    rotationPreview: rotation ? { nodeId: rotation.nodeId, angle: rotation.angle } : null,
    hoveredNodeId: state.hoveredNodeId ?? null,
    autoLayoutHover: hover
      ? {
          nodeId: hover.nodeId,
          kind: hover.kind,
          axis: hover.axis ?? null,
          index: hover.index ?? null,
          side: hover.side ?? null
        }
      : null,
    pen: state.penState
      ? {
          count: state.penState.vertices.length,
          first: state.penState.vertices[0]
            ? { x: state.penState.vertices[0].x, y: state.penState.vertices[0].y }
            : null,
          pendingClose: !!state.penState.pendingClose,
          snapVertices: [
            ...(state.penState.resumedPath?.network.vertices ?? []),
            ...state.penState.vertices
          ].map((v) => ({ x: v.x, y: v.y }))
        }
      : null,
    nodeEditState: state.nodeEditState
      ? {
          nodeId: state.nodeEditState.nodeId,
          vertices: structuredClone(state.nodeEditState.vertices),
          segments: structuredClone(state.nodeEditState.segments),
          regions: structuredClone(state.nodeEditState.regions),
          selectedVertexIndices: [...state.nodeEditState.selectedVertexIndices],
          selectedSegmentIndices: [...state.nodeEditState.selectedSegmentIndices],
          selectedHandles: [...state.nodeEditState.selectedHandles],
          selectedRegions: [...(state.nodeEditState.selectedRegions ?? [])],
          hoveredHandleInfo: state.nodeEditState.hoveredHandleInfo
            ? {
                segmentIndex: state.nodeEditState.hoveredHandleInfo.segmentIndex,
                tangentField: state.nodeEditState.hoveredHandleInfo.tangentField
              }
            : null,
          hoveredRegion: state.nodeEditState.hoveredRegion ?? null,
          cutTool: !!state.nodeEditState.cutTool,
          transformBox: state.nodeEditState.transformBox
            ? structuredClone(state.nodeEditState.transformBox.map((p) => ({ x: p.x, y: p.y })))
            : null,
          historyLength: state.nodeEditState.history.length,
          futureLength: state.nodeEditState.future.length
        }
      : null,
    shapeHandleHover: shapeHover
      ? {
          nodeId: shapeHover.nodeId,
          single: !!shapeHover.single,
          handle: shapeHover.handle ?? null,
          label: text(shapeHover.label),
          pointer: { x: shapeHover.pointer.x, y: shapeHover.pointer.y }
        }
      : null,
    transforming: state.transforming === true,
    measurementMode: text(state.measurementMode) || 'off',
    marquee: state.marquee
      ? { x: state.marquee.x, y: state.marquee.y, width: state.marquee.width, height: state.marquee.height }
      : null,
    undo: {
      depth,
      canUndo: editor.undo.canUndo,
      canRedo: editor.undo.canRedo,
      undoLabel: editor.undo.undoLabel ?? null,
      redoLabel: editor.undo.redoLabel ?? null
    }
  }
}

function buildGestureGraph(rawNodes) {
  let seq = 0
  const graph = new SceneGraph(() => `__gen_${++seq}`)
  const page = graph.getPages()[0].id
  const connectors = []
  for (const raw of Array.isArray(rawNodes) ? rawNodes : []) {
    const spec = asObject(raw) ?? {}
    validatePatchEnums(spec, 'node')
    const id = text(spec.id)
    if (!id) continue
    const rawType = text(spec.type)
    const type = NODE_TYPE_SET.has(rawType) ? rawType : 'RECTANGLE'
    const parentRaw = spec.parentId
    const parentId =
      typeof parentRaw === 'string'
        ? parentRaw === '$page'
          ? page
          : parentRaw
        : page
    const node = graph.createNodeWithId(id, type, parentId, sanitizeProps(spec.props))
    if (type === 'CONNECTOR') connectors.push(node)
    for (const fill of node.fills ?? []) {
      if (fill?.type === 'IMAGE' && fill.imageHash && !graph.images.has(fill.imageHash)) {
        graph.images.set(fill.imageHash, IMAGE_BYTES)
      }
    }
  }
  for (const connector of connectors) {
    if (connector.childIds.length === 0) {
      buildConnectorSublayers(graph, connector)
      layoutConnector(graph, connector)
    }
  }
  return { graph, page }
}

function gestureEvent(raw) {
  const spec = asObject(raw) ?? {}
  const event = {
    clientX: num(spec.sx),
    clientY: num(spec.sy),
    button: typeof spec.button === 'number' ? spec.button : 0,
    buttons: typeof spec.button === 'number' ? spec.button : 0,
    shiftKey: flag(spec.shift, false),
    altKey: flag(spec.alt, false),
    metaKey: flag(spec.meta, false),
    ctrlKey: flag(spec.ctrl, false),
    code: text(spec.code),
    key: text(spec.key),
    pointerId: num(spec.pointerId),
    pointerType: text(spec.pointerType) || 'mouse',
    isComposing: flag(spec.isComposing, false),
    deltaY: num(spec.deltaY),
    deltaX: num(spec.deltaX),
    preventDefault() {},
    stopPropagation() {}
  }
  return event
}

async function runGesture(op) {
  const { graph } = buildGestureGraph(op.nodes)
  const editor = createEditor({ graph })
  editor.setCanvasKit(
    {},
    {
      get zoom() {
        return editor.state.zoom
      },
      fontGeneration: 0,
      invalidateVectorPath() {},
      invalidateNodePicture() {},
      tiledScene: { invalidateStructure() {}, invalidateNode() {} },
      buildParagraph(node) {
        return fakeParagraph(typeof node.text === 'string' ? node.text : '')
      }
    }
  )
  const viewport = asObject(op.viewport)
  if (viewport) {
    if (typeof viewport.zoom === 'number') editor.state.zoom = viewport.zoom
    if (typeof viewport.panX === 'number') editor.state.panX = viewport.panX
    if (typeof viewport.panY === 'number') editor.state.panY = viewport.panY
  }
  if (flag(op.rulers, false)) editor.state.showRulers = true
  if (typeof op.tool === 'string') editor.state.activeTool = op.tool
  if (Array.isArray(op.selection) && op.selection.length > 0) {
    editor.select(stringList(op.selection))
  }
  if (op.gradientEdit) {
    const ge = asObject(op.gradientEdit) ?? {}
    editor.state.gradientEdit = {
      nodeId: text(ge.nodeId),
      paint: text(ge.paint) === 'strokes' ? 'strokes' : 'fills',
      index: Math.trunc(num(ge.index)),
      stop: Math.trunc(num(ge.stop))
    }
  }
  if (op.imageEdit) {
    const ie = asObject(op.imageEdit) ?? {}
    const nodeId = text(ie.nodeId)
    const index = ie.index
    const fills = graph.getNode(nodeId)?.fills
    const count = Array.isArray(fills) ? fills.length : 0
    if (typeof index !== 'number' || !Number.isFinite(index) || !Number.isInteger(index) || index < 0 || index >= count) {
      throw new Error('invalid imageEdit index')
    }
    editor.state.imageEdit = { nodeId, index }
  }
  if (op.pageColor) {
    const pc = asObject(op.pageColor) ?? {}
    editor.setPageColor({ r: num(pc.r), g: num(pc.g), b: num(pc.b), a: num(pc.a) })
  }
  Object.assign(editor, createVectorEditActions(editor, editor.state))
  const penActions = createPenActions(editor, editor.state)
  Object.assign(editor, {
    penResumeOnPath: penActions.penResumeOnPath,
    penResumeFromEndpoint: penActions.penResumeFromEndpoint,
    penStartPiece: penActions.penStartPiece
  })
  const canvas = makeCanvas()
  const scope = effectScope()
  let input
  scope.run(() => {
    input = useCanvasInput(ref(canvas), editor, () => null, () => null, () => null)
  })
  useVirtualTimers(true)
  const opacity = { buffer: '', selectionKey: '', coalesceKey: '', timer: null }
  function resetOpacity() {
    opacity.buffer = ''
    opacity.selectionKey = ''
    opacity.coalesceKey = ''
    clearTimeout(opacity.timer)
    opacity.timer = null
  }
  function opacityDigit(digit) {
    if (editor.state.selectedIds.size === 0) return
    const selectionKey = [...editor.state.selectedIds].sort().join('\0')
    if (selectionKey !== opacity.selectionKey) resetOpacity()
    if (!opacity.buffer) {
      opacity.selectionKey = selectionKey
      opacity.coalesceKey = crypto.randomUUID()
    }
    opacity.buffer += digit
    if (opacity.buffer.length > 3) opacity.buffer = opacity.buffer.slice(-3)
    editor.setOpacity(opacityFromBuffer(opacity.buffer), opacity.coalesceKey)
    clearTimeout(opacity.timer)
    opacity.timer = setTimeout(resetOpacity, 800)
  }
  function confirmOrEditSelection() {
    if (editor.state.imageEdit) {
      editor.endImageEdit()
      return
    }
    if (editor.state.nodeEditState) {
      editor.exitNodeEditMode?.(true)
      return
    }
    if (editor.state.penState) {
      editor.penCommit?.(false)
      return
    }
    const ids = [...editor.state.selectedIds]
    const node = ids.length === 1 ? graph.getNode(ids[0]) : undefined
    if (node?.type === 'VECTOR') {
      editor.enterNodeEditMode?.(node.id)
      return
    }
    if (node && node.childIds.length === 0 && editor.canEditImage?.(node.id)) {
      editor.startImageEdit(node.id)
      return
    }
    const textLayer = (node && generatedFrameText(graph, node)) ?? node
    if (textLayer?.type === 'TEXT') {
      editor.startTextEditing(textLayer.id)
      editor.textEditor?.selectAll()
      editor.requestRender()
      return
    }
    editor.selectChildren()
  }
  const NUDGE_DELTAS = {
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0]
  }
  function nodeEditKeyStore() {
    return {
      state: editor.state,
      nodeEditSetCutTool: (on) => editor.nodeEditSetCutTool(on),
      nodeEditJoinEndpoints: () => editor.nodeEditJoinEndpoints(),
      nodeEditNudgeSelected: (dx, dy, record) => editor.nodeEditNudgeSelected(dx, dy, record)
    }
  }
  function selectionKeyDown(event) {
    const es = editor.state.nodeEditState
    if (es && (event.code === 'Delete' || event.code === 'Backspace')) {
      if (
        es.selectedHandles.size > 0 ||
        es.selectedVertexIndices.size > 0 ||
        es.selectedSegmentIndices.size > 0
      ) {
        if (event.altKey) editor.nodeEditBreakAtVertex()
        else editor.nodeEditDeleteSelected()
        return
      }
    }
    if (event.code === 'Escape') {
      if (es && !input.drag.value) editor.exitNodeEditMode?.(true)
      return
    }
    const noMods = !event.metaKey && !event.ctrlKey && !event.altKey
    if (event.code === 'Enter' && event.shiftKey) {
      editor.selectParent()
      return
    }
    if (event.code === 'Backslash' && noMods && !event.shiftKey) {
      editor.selectParent()
      return
    }
    if (event.code === 'Tab' && noMods) {
      if (event.shiftKey) editor.selectPreviousSibling()
      else editor.selectNextSibling()
      return
    }
    if (event.code === 'Enter' && noMods && !event.shiftKey) {
      confirmOrEditSelection()
      return
    }
    if (/^[0-9]$/.test(event.key) && noMods && !event.shiftKey) {
      opacityDigit(event.key)
      return
    }
    if (event.code in NUDGE_DELTAS && noMods && !editor.state.editingTextId) {
      if (editor.state.selectedIds.size === 0) return
      const step = event.shiftKey ? 10 : 1
      const [dx, dy] = NUDGE_DELTAS[event.code]
      editor.nudgeSelected(dx * step, dy * step)
    }
  }
  const steps = [gestureSnapshot(editor, graph, input)]
  const baseNow = typeof op.startAt === 'number' ? op.startAt : 1_000_000
  const events = Array.isArray(op.events) ? op.events : []
  try {
    for (const [index, raw] of events.entries()) {
      const spec = asObject(raw) ?? {}
      setNow(typeof spec.at === 'number' ? spec.at : baseNow + index * 1000)
      const type = text(spec.type)
      if (type === 'viewport') {
        if (typeof spec.zoom === 'number') editor.state.zoom = spec.zoom
        if (typeof spec.panX === 'number') editor.state.panX = spec.panX
        if (typeof spec.panY === 'number') editor.state.panY = spec.panY
      } else if (type === 'tool') {
        editor.state.activeTool = text(spec.tool) || 'SELECT'
      } else if (type === 'select') {
        editor.select(stringList(spec.ids), flag(spec.additive, false))
      } else if (type === 'alignVertices') {
        editor.nodeEditAlignVertices(text(spec.axis) || 'horizontal', text(spec.mode) || 'min')
      } else if (type === 'pageColor') {
        editor.setPageColor({ r: num(spec.r), g: num(spec.g), b: num(spec.b), a: num(spec.a) })
      } else if (type === 'restyle') {
        const changes = asObject(spec.changes) ?? {}
        validatePatchEnums(changes)
        editor.updateNode(text(spec.id), changes)
      } else if (type === 'deleteNode') {
        graph.deleteNode(text(spec.id))
      } else if (type === 'valueEditUpdate') {
        input.updateAutoLayoutValueEdit(num(spec.value))
      } else if (type === 'valueEditCommit') {
        input.commitAutoLayoutValueEdit(num(spec.value))
      } else if (type === 'valueEditCancel') {
        input.cancelAutoLayoutValueEdit()
      } else {
        const event = gestureEvent(raw)
        if (type === 'down' || type === 'mousedown') canvas.dispatch('mousedown', event)
        else if (type === 'move' || type === 'mousemove') canvas.dispatch('mousemove', event)
        else if (type === 'up' || type === 'mouseup') windowTarget.dispatch('mouseup', event)
        else if (type === 'pointerdown') canvas.dispatch('pointerdown', event)
        else if (type === 'pointerup') canvas.dispatch('pointerup', event)
        else if (type === 'pointercancel') canvas.dispatch('pointercancel', event)
        else if (type === 'dblclick') canvas.dispatch('dblclick', event)
        else if (type === 'leave') canvas.dispatch('mouseleave', event)
        else if (type === 'blur') windowTarget.dispatch('blur', event)
        else if (type === 'keydown') {
          let nodeHandled = false
          if (editor.state.nodeEditState) {
            event.preventDefault = () => {}
            event.stopImmediatePropagation = () => {}
            nodeHandled = runNodeEditKey(nodeEditKeyStore(), event, true)
          }
          if (!nodeHandled) {
            windowTarget.dispatch('keydown', event)
            selectionKeyDown(event)
          }
        }
        else if (type === 'keyup') windowTarget.dispatch('keyup', event)
        else if (type === 'wheel') canvas.dispatch('wheel', event)
      }
      await nextTick()
      steps.push(gestureSnapshot(editor, graph, input))
    }
  } finally {
    scope.stop()
    useVirtualTimers(false)
  }
  return { steps }
}

async function runOp(op) {
  const kind = text(op.op)
  if (kind === 'gesture') return runGesture(op)
  if (kind === 'editHitVertex') {
    const state = readEditState(op.state)
    const editor = editEditor(state, num(op.zoom))
    return hitTestEditVertex(editor, num(op.cx), num(op.cy)) ?? null
  }
  if (kind === 'editHitSegment') {
    const state = readEditState(op.state)
    const editor = editEditor(state, num(op.zoom))
    return hitTestEditSegment(editor, num(op.cx), num(op.cy)) ?? null
  }
  if (kind === 'editHitRegion') {
    const state = readEditState(op.state)
    const editor = editEditor(state, num(op.zoom))
    return hitTestEditRegion(editor, num(op.cx), num(op.cy)) ?? null
  }
  if (kind === 'editHitHandle') {
    const state = readEditState(op.state)
    const editor = editEditor(state, num(op.zoom))
    return hitHandleJson(hitTestEditHandle(editor, num(op.cx), num(op.cy)))
  }
  if (kind === 'editIsEndpoint') {
    const state = readEditState(op.state)
    if (!state) return false
    return isEndpoint(num(op.vertexIndex), state.segments)
  }
  if (kind === 'editVerticesInRect') {
    const state = readEditState(op.state)
    const editor = editEditor(state, num(op.zoom))
    return editVerticesInRect(editor, {
      x: num(op.rx),
      y: num(op.ry),
      width: num(op.rw),
      height: num(op.rh)
    })
  }
  if (kind === 'nodeEditDoubleClick') {
    const state = readEditState(op.state)
    const calls = []
    const editor = editEditor(state, num(op.zoom), {
      activeTool: text(op.activeTool) || 'SELECT',
      methods: {
        nodeEditToggleVertexSmooth: (vertexIndex) =>
          calls.push(['nodeEditToggleVertexSmooth', vertexIndex]),
        nodeEditStraightenSegment: (segmentIndex) =>
          calls.push(['nodeEditStraightenSegment', segmentIndex])
      }
    })
    const result = handleNodeEditDoubleClick(
      { metaKey: flag(op.meta, false), ctrlKey: flag(op.ctrl, false) },
      num(op.cx),
      num(op.cy),
      editor
    )
    return { result: Boolean(result), calls }
  }
  if (kind === 'nodeEditHover') {
    const state = readEditState(op.state)
    let repaints = 0
    const editor = editEditor(state, num(op.zoom), {
      requestRepaint: () => {
        repaints += 1
      }
    })
    const result = updateNodeEditHover(editor, num(op.cx), num(op.cy))
    return {
      result: Boolean(result),
      hoveredHandleInfo: state?.hoveredHandleInfo
        ? {
            segmentIndex: num(state.hoveredHandleInfo.segmentIndex),
            tangentField: text(state.hoveredHandleInfo.tangentField)
          }
        : null,
      hoveredRegion:
        typeof state?.hoveredRegion === 'number' && Number.isFinite(state.hoveredRegion)
          ? state.hoveredRegion
          : null,
      repaints
    }
  }
  if (kind === 'bendHandleMove') {
    const state = readEditState(op.state)
    const calls = []
    const editor = editEditor(state, num(op.zoom), {
      methods: {
        nodeEditBendHandle: (...args) => calls.push(['nodeEditBendHandle', ...args])
      }
    })
    const rawDrag = asObject(op.drag) ?? {}
    const drag = {
      type: 'bend-handle',
      vertexIndex: num(rawDrag.vertexIndex),
      startX: num(rawDrag.startX),
      startY: num(rawDrag.startY),
      lockedMode: typeof rawDrag.lockedMode === 'string' ? rawDrag.lockedMode : null,
      dragSamples: (Array.isArray(rawDrag.dragSamples) ? rawDrag.dragSamples : []).map((sample) => {
        const entry = asObject(sample) ?? {}
        return { x: num(entry.x), y: num(entry.y) }
      }),
      targetSegmentIndex:
        typeof rawDrag.targetSegmentIndex === 'number' ? rawDrag.targetSegmentIndex : null,
      targetTangentField:
        typeof rawDrag.targetTangentField === 'string' ? rawDrag.targetTangentField : null
    }
    handleBendHandleMove(
      drag,
      num(op.cx),
      num(op.cy),
      { altKey: flag(op.alt, false) },
      editor
    )
    return {
      lockedMode: drag.lockedMode,
      dragSamples: drag.dragSamples.map((sample) => ({ x: sample.x, y: sample.y })),
      targetSegmentIndex: drag.targetSegmentIndex,
      targetTangentField: drag.targetTangentField,
      calls
    }
  }
  if (kind === 'pixelGridSnap') {
    const step = typeof op.step === 'number' ? op.step : 1
    const result = computePixelGridSnap(
      { x: num(op.x), y: num(op.y), width: num(op.width), height: num(op.height) },
      step
    )
    return { delta: { x: num(result.delta.x), y: num(result.delta.y) }, guides: [] }
  }
  if (kind === 'vertexSnap') {
    const point = { x: num(op.pointX), y: num(op.pointY) }
    const vertices = (Array.isArray(op.vertices) ? op.vertices : []).map((raw) => {
      const entry = asObject(raw) ?? {}
      return { x: num(entry.x), y: num(entry.y) }
    })
    const editor = {
      state: {
        snappingPreferences: { geometry: flag(op.geometry, true) },
        zoom: num(op.zoom)
      }
    }
    const result = resolveVertexSnap(point, vertices, editor)
    const guides = result.guides.map((guide) => {
      const out = {
        axis: text(guide.axis),
        position: num(guide.position),
        from: num(guide.from),
        to: num(guide.to),
        marks: Array.isArray(guide.marks) ? guide.marks.map(num) : undefined
      }
      if (out.marks === undefined) delete out.marks
      return out
    })
    return { point: { x: num(result.point.x), y: num(result.point.y) }, guides }
  }
  if (kind === 'guideHitTest') {
    const { graph, page } = buildGraph(op.nodes)
    const viewport = {
      panX: num(op.panX),
      panY: num(op.panY),
      zoom: num(op.zoom),
      width: num(op.width),
      height: num(op.height)
    }
    const hit = hitTestGuides(graph, page, viewport, num(op.sx), num(op.sy))
    if (!hit) return null
    return {
      ownerId: text(hit.ownerId),
      guideId: text(hit.guideId),
      axis: text(hit.axis),
      position: num(hit.position),
      distance: num(hit.distance)
    }
  }
  if (kind === 'guideRedline') {
    const { graph, page } = buildGraph(op.nodes)
    const axis = op.axis === 'x' ? 'x' : 'y'
    const redline = computeGuideRedline(
      graph,
      page,
      text(op.frameId),
      axis,
      num(op.position),
      flag(op.deep, false)
    )
    return redlineJson(redline)
  }
  if (kind === 'selectedGuideFrame') {
    const { graph, page } = buildGraph(op.nodes)
    const editor = {
      graph,
      state: {
        selectedIds: new Set(stringList(op.selectedIds)),
        currentPageId: page
      }
    }
    return selectedTopLevelGuideFrameId(editor) ?? null
  }
  if (kind === 'transformZone') {
    const zone = transformZoneAt(
      { x: num(op.x), y: num(op.y) },
      { x: num(op.rx), y: num(op.ry), width: num(op.rw), height: num(op.rh) },
      num(op.zoom)
    )
    if (!zone) return null
    if (zone.kind === 'resize') return { kind: 'resize', handle: zone.handle }
    return { kind: 'rotate', corner: zone.corner }
  }
  if (kind === 'pressesTinyLayer') {
    return pressesTinyLayer(
      { x: num(op.x), y: num(op.y) },
      { x: num(op.rx), y: num(op.ry), width: num(op.rw), height: num(op.rh) },
      num(op.zoom)
    )
  }
  if (kind === 'cursors') {
    return {
      move: MOVE_CURSOR,
      resize: buildResizeCursor(num(op.angle)),
      rotate: buildRotationCursor(num(op.rotateAngle))
    }
  }
  if (kind === 'shapeHandleHover') {
    const { graph, node, id } = nodeWorld(op)
    const state = shapeState(op, id)
    const editor = { graph, state }
    const hover = resolveShapeHandleHover(editor, num(op.sx), num(op.sy), flag(op.alt, false))
    if (!hover) return null
    return {
      nodeId: text(hover.nodeId),
      single: Boolean(hover.single),
      handle: hover.handle ?? null,
      label: text(hover.label),
      pointer: { x: num(hover.pointer?.x), y: num(hover.pointer?.y) }
    }
  }
  if (kind === 'arcHandles') {
    const { node } = nodeWorld(op)
    return arcHandles(node, num(op.zoom)).map((entry) => ({
      handle: text(entry.handle),
      local: { x: num(entry.local?.x), y: num(entry.local?.y) }
    }))
  }
  if (kind === 'shapeHandleChanges') {
    const { node } = nodeWorld(op)
    const handle = text(op.handle)
    const local = { x: num(op.localX), y: num(op.localY) }
    const snap = flag(op.snap, false)
    const alt = flag(op.alt, false)
    const single = dragsSingleCorner(node, alt)
    if (handle === 'arcStart' || handle === 'arcEnd' || handle === 'arcRatio') {
      const changes = arcChanges(node, handle, local, snap)
      return {
        kind: 'arc',
        arc: arcJson(changes.arcData),
        fillGeometry: [],
        strokeGeometry: []
      }
    }
    if (handle === 'count') {
      return { kind: 'count', value: pointCountAtPoint(node, local) }
    }
    if (handle === 'ratio') {
      return { kind: 'ratio', value: starRatioAtPoint(node, local) }
    }
    const corners = ['topLeft', 'topRight', 'bottomRight', 'bottomLeft', 'point']
    if (!corners.includes(handle)) throw new Error('bad handle')
    const radius = cornerRadiusAtPoint(node, handle, local, snap)
    const changes = cornerRadiusChanges(node, handle, radius, single)
    return { kind: 'radius', value: radius, single, changes: changesJson(changes) }
  }
  if (kind === 'flowCollect') {
    const { graph, page } = buildGraph(op.nodes)
    const originals = new Map()
    for (const raw of Array.isArray(op.originals) ? op.originals : []) {
      const entry = asObject(raw) ?? {}
      originals.set(text(entry.id), { x: 0, y: 0, parentId: text(entry.parentId) })
    }
    const editor = { graph, state: { currentPageId: page } }
    const flows = collectFlowDrags(originals, editor)
    return flows ? flows.map(flowJson) : null
  }
  if (kind === 'flowSlot') {
    const { graph, page } = buildGraph(op.nodes)
    const editor = { graph, state: { currentPageId: page } }
    return flowSlot(readFlow(op.flow), num(op.dx), num(op.dy), editor)
  }
  if (kind === 'flowOrder') {
    const { graph, page } = buildGraph(op.nodes)
    const editor = { graph, state: { currentPageId: page } }
    return flowOrder(readFlow(op.flow), Math.trunc(num(op.slot)), editor)
  }
  if (kind === 'flowBlockBounds') {
    const { graph, page } = buildGraph(op.nodes)
    const editor = { graph, state: { currentPageId: page } }
    const bounds = flowBlockBounds(readFlow(op.flow), num(op.dx), num(op.dy), editor)
    return { left: bounds.left, top: bounds.top, right: bounds.right, bottom: bounds.bottom }
  }
  if (kind === 'cycleSafeTarget') {
    const { graph, page } = buildGraph(op.nodes)
    const targetId = typeof op.targetId === 'string' ? op.targetId : null
    const ids = stringList(op.ids)
    const editor = fakeDropEditor(graph, page, ids)
    const target = targetId ? (graph.getNode(targetId) ?? null) : null
    return cycleSafeTarget(target, ids, editor)?.id ?? null
  }
  if (kind === 'findMoveDropTarget') {
    const { graph, page } = buildGraph(op.nodes)
    const exclude = stringList(op.excludeIds)
    const editor = fakeDropEditor(graph, page, exclude)
    const target = findMoveDropTarget(num(op.cx), num(op.cy), editor, new Set(exclude))
    return target?.id ?? null
  }
  if (kind === 'reparentDroppedNodes') {
    const { graph, page } = buildGraph(op.nodes)
    let moved = null
    const editor = {
      graph,
      state: { currentPageId: page },
      reparentNodes(ids) {
        moved = ids
      }
    }
    const targetId = typeof op.targetId === 'string' ? op.targetId : null
    reparentDroppedNodes(editor, stringList(op.ids), targetId)
    return moved
  }
  if (kind === 'autoLayoutInsertIndex') {
    const { graph, page } = buildGraph(op.nodes)
    const parentId = text(op.parentId)
    const parent = graph.getNode(parentId)
    if (!parent) throw new Error('no parent')
    const moving = stringList(op.movingIds)
    const editor = { graph, state: { selectedIds: new Set(moving), currentPageId: page } }
    return autoLayoutInsertIndex(parent, num(op.cx), num(op.cy), editor, new Set(moving))
  }
  if (kind === 'autoLayoutIndicator') {
    const { graph, page } = buildGraph(op.nodes)
    const parentId = text(op.parentId)
    const parent = graph.getNode(parentId)
    if (!parent) throw new Error('no parent')
    const moving = stringList(op.movingIds)
    let captured = null
    const editor = {
      graph,
      state: { selectedIds: new Set(moving), currentPageId: page },
      setLayoutInsertIndicator: (value) => {
        captured = value
      }
    }
    computeAutoLayoutIndicatorForFrame(parent, num(op.cx), num(op.cy), editor, new Set(moving))
    return indicatorJson(captured)
  }
  if (kind === 'autoLayoutHover') {
    const { graph, page } = buildGraph(op.nodes)
    const selectedRaw = op.selectedId
    const selected = typeof selectedRaw === 'string' && selectedRaw ? [selectedRaw] : []
    const editor = { graph, state: { selectedIds: new Set(selected), currentPageId: page } }
    return hoverJson(resolveAutoLayoutHover(num(op.cx), num(op.cy), editor))
  }
  if (kind === 'autoLayoutValueField') {
    const src = asObject(op.hover) ?? {}
    const hover = {
      nodeId: text(src.nodeId),
      kind: text(src.kind),
      side: typeof src.side === 'string' ? src.side : undefined,
      axis: typeof src.axis === 'string' ? src.axis : undefined,
      index: typeof src.index === 'number' ? src.index : undefined
    }
    return autoLayoutValueField(hover) ?? null
  }
  if (kind === 'autoLayoutValueAnchor') {
    const { graph, page } = buildGraph(op.nodes)
    const editor = { graph, state: { currentPageId: page } }
    const point = autoLayoutValueAnchor(editor, text(op.nodeId), text(op.field), num(op.gap))
    return point ? { x: point.x, y: point.y } : null
  }
  if (kind === 'autoLayoutDrag') {
    const node = readHandleNode(op.node, 'node')
    const children = (Array.isArray(op.children) ? op.children : []).map((child, i) =>
      readHandleNode(child, `child${i}`)
    )
    const layout = measureAutoLayoutHandles(node, children)
    const hit = hitAutoLayoutHandle(layout, num(op.x), num(op.y))
    if (!layout || !hit) return { hit: null, value: 0, changes: {} }
    const input = asObject(op.input) ?? {}
    const changes = autoLayoutDragChanges(layout, hit, {
      dx: num(input.dx),
      dy: num(input.dy),
      zoom: num(input.zoom),
      alt: flag(input.alt, false),
      shift: flag(input.shift, false),
      bigNudge: typeof input.bigNudge === 'number' ? input.bigNudge : undefined
    })
    const fields = {}
    for (const [key, value] of Object.entries(changes.changes)) fields[key] = value
    return { hit: hitJson(hit), value: changes.value, changes: fields }
  }
  if (kind === 'listTypeOf') {
    const node = readNode(op.node)
    const { store } = readEditing(op, node)
    return listTypeOf(store, node) ?? null
  }
  if (kind === 'paragraphSpacingOf') {
    const node = readNode(op.node)
    const { store } = readEditing(op, node)
    return paragraphSpacingOf(store, node, text(op.field)) ?? null
  }
  if (kind === 'paragraphSpacingChanges') {
    const node = readNode(op.node)
    const { store } = readEditing(op, node)
    const field = text(op.field)
    const value = num(op.value)
    const changes = paragraphSpacingChanges(store, node, field, value)
    return {
      field: typeof changes[field] === 'number' ? changes[field] : null,
      paragraphs: serializeStyles(changes.textParagraphs)
    }
  }
  if (kind === 'textListAction') {
    const node = readNode(op.node)
    const { store } = readEditing(op, node)
    let recorded = null
    store.graph = { getNode: () => node }
    store.runTextEditStep = (fn) => fn()
    store.updateNodeWithUndo = (_id, patch, label) => {
      Object.assign(node, patch)
      recorded = label
    }
    store.requestRender = () => {}
    const actions = createTextListActions(store)
    if (text(op.action) === 'indent') {
      const delta = op.delta === -1 ? -1 : 1
      const ok = actions.changeIndentation(node, delta)
      return { ok, label: recorded, paragraphs: serializeStyles(node.textParagraphs) }
    }
    if (text(op.action) === 'toggle') {
      const listType = op.listType === 'UNORDERED' ? 'UNORDERED' : 'ORDERED'
      actions.toggleListType(node, listType)
      return { ok: true, label: recorded, paragraphs: serializeStyles(node.textParagraphs) }
    }
    return { ok: false, label: null, paragraphs: serializeStyles(node.textParagraphs) }
  }
  if (kind === 'clickCounter') {
    const counter = createClickCounter()
    const originalNow = performance.now
    const counts = []
    try {
      for (const raw of Array.isArray(op.clicks) ? op.clicks : []) {
        const click = asObject(raw) ?? {}
        const now = num(click.now)
        performance.now = () => now
        counts.push(counter.recordClick(num(click.sx), num(click.sy)))
      }
    } finally {
      performance.now = originalNow
    }
    return { counts, last: counter.getClickCount() }
  }
  if (kind === 'isPastDragThreshold') {
    const threshold = typeof op.threshold === 'number' ? op.threshold : 3
    return isPastPointerDragThreshold(
      num(op.startX),
      num(op.startY),
      num(op.x),
      num(op.y),
      threshold
    )
  }
  if (kind === 'textKey') {
    const actions = []
    const event = keyEvent(op)
    event.isComposing = flag(op.isComposing, false)
    event.preventDefault = () => actions.push('preventDefault')
    const editingNode = flag(op.hasNode, true) ? { id: text(op.nodeId) } : null
    const store = {
      textEditor: flag(op.hasEditor, true) ? fakeTextEditor(actions) : null,
      commitTextEdit: () => actions.push('commitTextEdit'),
      undoInEdit: () => actions.push('undoInEdit'),
      redoInEdit: () => actions.push('redoInEdit'),
      textSelectionChanged: () => actions.push('textSelectionChanged')
    }
    const nodeId = text(op.nodeId)
    const handler = createTextKeyDownHandler({
      store,
      canvasRef: { value: flag(op.hasCanvas, true) ? { focus: () => actions.push('canvasFocus') } : null },
      getEditingNode: () => editingNode,
      isComposing: () => flag(op.isComposing, false),
      insertText: (value) => actions.push(`insertText:${JSON.stringify(value)}`),
      deleteText: (_node, forward) => actions.push(`deleteText(${forward})`),
      resetBlink: () => actions.push('resetBlink'),
      handleCopy: () => actions.push('handleCopy'),
      handleCut: () => actions.push(`handleCut:${String(nodeId)}`),
      handlePaste: () => actions.push(`handlePaste:${String(nodeId)}`),
      toggleBold: () => actions.push(`toggleBold:${String(nodeId)}`),
      toggleItalic: () => actions.push(`toggleItalic:${String(nodeId)}`),
      toggleUnderline: () => actions.push(`toggleUnderline:${String(nodeId)}`),
      toggleListType: (_node, listType) => actions.push(`toggleListType:${listType}:${String(nodeId)}`),
      changeIndentation: (_node, delta) => {
        const result = flag(op.indentationResult, true)
        actions.push(`changeIndentation(${delta},${result})`)
        return result
      }
    })
    handler(event)
    return actions
  }
  if (kind === 'navigationKey') {
    const actions = []
    const event = keyEvent(op)
    const handled = handleNavigationKey(event, fakeTextEditor(actions))
    return { handled, actions }
  }
  if (kind === 'extendDelete') {
    const actions = []
    extendSelectionForDeletion(keyEvent(op), fakeTextEditor(actions))
    return actions
  }
  return { error: `unknown op ${kind}` }
}

export async function runCanvasInputScript(script) {
  const originalUuid = Object.getOwnPropertyDescriptor(globalThis.crypto, 'randomUUID')
  let uuidCount = 0
  Object.defineProperty(globalThis.crypto, 'randomUUID', {
    value: () => {
      uuidCount += 1
      return `00000000-0000-4000-8000-${String(uuidCount).padStart(12, '0')}`
    },
    configurable: true,
    writable: true
  })
  try {
    return await runCanvasInputScriptInner(script)
  } finally {
    if (originalUuid) Object.defineProperty(globalThis.crypto, 'randomUUID', originalUuid)
    else Reflect.deleteProperty(globalThis.crypto, 'randomUUID')
  }
}

async function runCanvasInputScriptInner(script) {
  let parsed
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  const root = asObject(parsed)
  const results = []
  const ops = root && Array.isArray(root.ops) ? root.ops : []
  for (const step of ops) {
    const op = asObject(step)
    if (!op) {
      results.push({ error: 'unknown op ' })
      continue
    }
    try {
      results.push(await runOp(op))
    } catch {
      results.push({ error: 'op failed' })
    }
  }
  return JSON.stringify({ results })
}
