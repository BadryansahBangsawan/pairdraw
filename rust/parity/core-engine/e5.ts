/**
 * Parity driver root for slice E5 of the Rust Core engine (`MAP.md` row 2.1): the shape, alignment,
 * guide and scale actions of the editor (`editor/{shapes,alignment,guides,scale,document-colors}`,
 * `editor/shapes/**`, `editor/alignment/**`, `editor/selection/colors.ts`) on a real headless TS
 * `Editor`, chained after every E1 operation (`editor/ops.ts`). The Rust counterpart is
 * `rust/core-editor-e5-rs` on `rust/shared/core-editor` (`src/e5/`).
 *
 * Guide ids come from `crypto.randomUUID` in TS: each script runs with that stubbed to a counter
 * (the n-th call returns `00000000-0000-4000-8000-` and n as twelve digits), so the ids are
 * `guide:00000000-0000-4000-8000-000000000001`, ... on both sides.
 *
 * Operations (named after the editor method they call, `editor` in front):
 * - Alignment: `editorAlignNodes` (`ids`, `axis`: horizontal or vertical, `align`: min, center or
 *   max), `editorDistributeNodes` (`ids`, `axis`), `editorCanDistributeNodes`,
 *   `editorCanArrangeNodes`, `editorSelectionSpacing` (`ids`), `editorSetSelectionSpacing`
 *   (`ids`, `gap`), `editorTidyNodes`, `editorPackNodes` (`ids`, `axis`), `editorFlipNodes`
 *   (`ids`, `axis`), `editorRotateNodes` (`ids`, `degrees`).
 * - Guides: `editorAddGuide` (`ownerId`, `axis`: x or y, `position`), `editorMoveGuide`
 *   (`ownerId`, `guideId`, `position`), `editorRemoveGuide`, `editorTransferGuide`
 *   (`fromOwnerId`, `toOwnerId`, `guideId`, `position`).
 * - Colours (plain functions of the graph): `documentColors` (`pageId`), `selectionColors`
 *   (`ids`), `replaceSelectionColor` (`ids`, `from`, `to`: `{color, opacity}`),
 *   `selectionColorsShown` (`ids`).
 * - Scale: `editorScaleNodes` (`ids`, `factor`, optional `anchor`: a name or `{x, y}`),
 *   `editorScaleSelectionBounds`, `editorBeginScale` (`ids`, optional `label`; returns
 *   `{bounds, rootIds}` or null) with `scaleUpdate` (`factor`, `anchor`), `scaleCommit` and
 *   `scaleCancel` on the session it began.
 * - Structure ops that draw paths: `editorBooleanOperationSelected` (`operation`),
 *   `editorFlattenSelected`, `editorOutlineTextSelected`, `editorOutlineStrokeSelected`, all on the
 *   editor's selection.
 * - Eyedropper: `editorApplySampledColor` (`color`: `{r, g, b, a}`, optional `target`: fill or stroke)
 *   on the editor's selection; the count of layers it changed.
 * - Line ends: `editorLineEndBegin` (`nodeId`, `end`: start or end, `x`, `y`), `editorLineEndDrag`
 *   (`x`, `y`, optional `shift`, `alt`), `editorLineEndCommit`, `editorLineEndCancel`.
 * - Shapes: `editorCreateShape` (`type`, `x`, `y`, `w`, `h`, optional `parentId`, `name`),
 *   `editorCreateFrameFromPreset` and `editorResizeFrameToPreset` (`id`) with a `preset`
 *   (`{name, width, height}`), `editorAdoptCoveredLayers` (`containerId`).
 * - Stickies: `editorCreateStickyNote` (`parentId`, `x`, `y`; the id), `editorSetStickyColor`
 *   (`ids`, `color`), `editorSetStickyTextSize` (`ids`, `size`), `editorSetStickyAuthorVisible`
 *   (`ids`, `visible`), `editorScaleStickyNote` (`id`, `scale`, `x`, `y`), `editorSetStickyWide`
 *   (`id`, `wide`, optional `anchor`: left or right).
 * - Image edit: `editorCanEditImage` (`id`, optional `index`), `editorStartImageEdit` (optional `id`,
 *   `index`), `editorEndImageEdit`; images are put in the graph with `editorSetImage` (`hash`, `bytes`).
 * - Gradient edit: `editorSetGradientEdit` (`nodeId`, `paint`: fills or strokes, `index`, `stop`; no
 *   `nodeId` clears it) writes `state.gradientEdit` as the paint picker does, `editorGradientEdit`
 *   reads it back, `editorEditedGradient` is `editedGradient` on it (the layer, paint type,
 *   transform and stop positions), `editorEditedGradientLayout` is `editedGradientLayout` on it
 *   for the viewport `panX`, `panY`, `zoom` and an optional rotation preview (`previewNodeId`,
 *   `previewAngle`).
 * - Pen and pencil: `editorPenAddVertex`, `editorPenSetDragTangent` (`x`, `y`, optional `keepOpposite`,
 *   `constrainToOpposite`, `oppositeTangent`), `editorPenSetClosingToFirst`/`editorPenSetPendingClose`
 *   (`closing`), `editorPenSetKnotPosition`, `editorPenResume` (`state`: the pen state JSON),
 *   `editorPenCommit` (`closed`), `editorPenCancel`;
 *   `editorPencilBegin`, `editorPencilAddPoint` (optional `straight`), `editorPencilCommit` (optional
 *   `parentId`), `editorPencilCancel`.
 * - Connectors: `editorConnectorHover`, `editorConnectorBegin`, `editorConnectorDrag` (`x`, `y`,
 *   optional `pin`, `centre`), `editorConnectorRelease` (`x`, `y`, `moved`, optional `pin`, `centre`),
 *   `editorConnectorCancel`; `editorConnectorEndpointBegin` (`connectorId`, `end`: start or end),
 *   `editorConnectorEndpointDrag`, `editorConnectorEndpointCommit`, `editorConnectorEndpointCancel`;
 *   `editorConnectorLineBegin` (`connectorId`, `part`: `{kind: 'segment', index}`, `{kind: 'curve'}` or
 *   `{kind: 'label'}`, `x`, `y`), `editorConnectorLineDrag`, `editorConnectorLineCommit`,
 *   `editorConnectorLineCancel`;
 *   `editorSetConnectorLineType` (`ids`, `lineType`), `editorSetConnectorCap` (`ids`, `end`, `cap`),
 *   `editorSetConnectorColor` (`ids`, `name`), `editorSetConnectorThick` (`ids`, `thick`),
 *   `editorSetConnectorDashed` (`ids`, `dashed`).
 * - Pages: `setPageColor` (`r`, `g`, `b`, `a`).
 * - Shapes with text: `editorSetShapeWithTextKind` (`kind`), `editorChangeShapesWithTextKind`
 *   (`ids`, `kind`), `editorSetShapesWithTextColor` (`ids`, `name`), `...FillMode` (`ids`, `mode`),
 *   `...LineStyle` (`ids`, `style`), `...LineColor` (`ids`, `name`), `...TextSize` (`ids`, `size`).
 *
 * Read the result with the E1 readouts and `editorGetNode`.
 */
import type { SceneNode, VectorNetwork } from '../../../packages/scene-graph/src/types.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type { ArrangeLayersOptions } from '../../../packages/core/src/layout/arrange/layers.ts'
import { applySampledColor } from '../../../packages/core/src/editor/eyedropper.ts'
import { documentColors } from '../../../packages/core/src/editor/document-colors.ts'
import { editedGradient, editedGradientLayout } from '../../../packages/core/src/editor/gradient-edit.ts'
import type { ScaleAnchor, ScaleSession } from '../../../packages/core/src/editor/scale/index.ts'
import {
  replaceSelectionColor,
  selectionColors,
  selectionColorsShown
} from '../../../packages/core/src/editor/selection/colors.ts'
import type { NodeType } from '../../../packages/scene-graph/src/types.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'
import { InvalidOpError, num, type Op, optionalBool, optionalNum, optionalText, text, textList } from '../scene-graph/core.ts'
import { canonicalNodeFields, checkNodeFields } from '../scene-graph/types/check.ts'
import { FIGJAM_COLOR_NAMES } from '../../../packages/scene-graph/src/figjam/palette.ts'
import { SHAPE_WITH_TEXT_TYPES } from '../../../packages/scene-graph/src/shape-with-text/kinds.ts'
import { bendConnectorThrough } from '../../../packages/core/src/layout/arrange/routes.ts'
import type { SVGVectorizeResult } from '../../../packages/core/src/vector/vectorize/index.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function hasExactKeys(
  value: Record<string, unknown>,
  required: readonly string[],
  optional: readonly string[] = []
): boolean {
  for (const key of Object.keys(value))
    if (!required.includes(key) && !optional.includes(key)) return false
  for (const key of required) if (!Object.hasOwn(value, key)) return false
  return true
}

const isNumberValue = (value: unknown): value is number => typeof value === 'number'
const isIntegerValue = (value: unknown): value is number =>
  typeof value === 'number' && Number.isInteger(value)

function isRectValue(value: unknown): boolean {
  return (
    isPlainObject(value) &&
    hasExactKeys(value, ['x', 'y', 'width', 'height']) &&
    isNumberValue(value.x) &&
    isNumberValue(value.y) &&
    isNumberValue(value.width) &&
    isNumberValue(value.height)
  )
}

function isVectorValue(value: unknown): boolean {
  return (
    isPlainObject(value) &&
    hasExactKeys(value, ['x', 'y']) &&
    isNumberValue(value.x) &&
    isNumberValue(value.y)
  )
}

function isVectorNetworkValue(value: unknown): value is VectorNetwork {
  if (!isPlainObject(value)) return false
  if (checkNodeFields({ vectorNetwork: value }) !== null) return false
  const vertices = value.vertices
  const segments = value.segments
  const regions = value.regions
  if (!Array.isArray(vertices) || !Array.isArray(segments) || !Array.isArray(regions)) return false
  for (const segment of segments) {
    if (!isPlainObject(segment)) return false
    const { start, end } = segment
    if (
      !isIntegerValue(start) ||
      !isIntegerValue(end) ||
      start < 0 ||
      end < 0 ||
      start >= vertices.length ||
      end >= vertices.length
    )
      return false
    if (!isVectorValue(segment.tangentStart) || !isVectorValue(segment.tangentEnd)) return false
  }
  for (const region of regions) {
    if (!isPlainObject(region) || !Array.isArray(region.loops)) return false
    for (const loop of region.loops) {
      if (!Array.isArray(loop)) return false
      for (const index of loop)
        if (!isIntegerValue(index) || index < 0 || index >= segments.length) return false
    }
  }
  return true
}

function isPaints(fills: unknown, strokes: unknown): boolean {
  if (!Array.isArray(fills) || !Array.isArray(strokes)) return false
  return checkNodeFields({ fills, strokes }) === null
}

function isElementValue(value: unknown): boolean {
  if (!isPlainObject(value)) return false
  const allowed = ['key', 'kind', 'name', 'opacity', 'visible', 'clip']
  if (!hasExactKeys(value, [], allowed)) return false
  if (Object.hasOwn(value, 'key') && !isNumberValue(value.key)) return false
  if (Object.hasOwn(value, 'kind') && value.kind !== 'group' && value.kind !== 'shape')
    return false
  if (
    Object.hasOwn(value, 'name') &&
    value.name !== null &&
    typeof value.name !== 'string'
  )
    return false
  if (Object.hasOwn(value, 'opacity') && !isNumberValue(value.opacity)) return false
  if (Object.hasOwn(value, 'visible') && typeof value.visible !== 'boolean') return false
  if (
    Object.hasOwn(value, 'clip') &&
    value.clip !== null &&
    !isNumberValue(value.clip)
  )
    return false
  return true
}

function isElementsValue(value: unknown): boolean {
  return Array.isArray(value) && value.every(isElementValue)
}

function isClipsValue(value: unknown): boolean {
  if (!Array.isArray(value)) return false
  return value.every(
    (clip) =>
      isPlainObject(clip) &&
      hasExactKeys(clip, ['id', 'visible', 'shapes']) &&
      typeof clip.id === 'string' &&
      typeof clip.visible === 'boolean' &&
      Array.isArray(clip.shapes) &&
      clip.shapes.every(
        (shape) =>
          isPlainObject(shape) &&
          hasExactKeys(shape, ['network', 'visible']) &&
          typeof shape.visible === 'boolean' &&
          isVectorNetworkValue(shape.network)
      )
  )
}

function isVectorizedPathValue(value: unknown): boolean {
  if (!isPlainObject(value)) return false
  if (
    !hasExactKeys(
      value,
      ['vectorNetwork', 'fills', 'strokes', 'elements'],
      ['clips']
    )
  )
    return false
  if (!isVectorNetworkValue(value.vectorNetwork)) return false
  if (!isPaints(value.fills, value.strokes)) return false
  if (!isElementsValue(value.elements)) return false
  if (Object.hasOwn(value, 'clips') && !isClipsValue(value.clips)) return false
  return true
}

function isTextRunValue(value: unknown): boolean {
  if (!isPlainObject(value)) return false
  if (
    !hasExactKeys(value, [
      'text',
      'fill',
      'fillOpacity',
      'fontFamily',
      'fontSize',
      'fontWeight',
      'italic',
      'letterSpacing',
      'textDecoration',
      'fills'
    ])
  )
    return false
  return (
    typeof value.text === 'string' &&
    (value.fill === null || typeof value.fill === 'string') &&
    isNumberValue(value.fillOpacity) &&
    (value.fontFamily === null || typeof value.fontFamily === 'string') &&
    isNumberValue(value.fontSize) &&
    isNumberValue(value.fontWeight) &&
    typeof value.italic === 'boolean' &&
    isNumberValue(value.letterSpacing) &&
    (value.textDecoration === 'NONE' ||
      value.textDecoration === 'UNDERLINE' ||
      value.textDecoration === 'STRIKETHROUGH') &&
    isPaints(value.fills, [])
  )
}

function isVectorizedTextValue(value: unknown): boolean {
  if (!isPlainObject(value)) return false
  if (
    !hasExactKeys(
      value,
      ['pieces', 'matrix', 'elements', 'pathIndex'],
      ['clips']
    )
  )
    return false
  if (
    !Array.isArray(value.pieces) ||
    !value.pieces.every(
      (piece) =>
        isPlainObject(piece) &&
        hasExactKeys(piece, ['x', 'y', 'anchor', 'runs']) &&
        isNumberValue(piece.x) &&
        isNumberValue(piece.y) &&
        (piece.anchor === 'start' || piece.anchor === 'middle' || piece.anchor === 'end') &&
        Array.isArray(piece.runs) &&
        piece.runs.every(isTextRunValue)
    )
  )
    return false
  if (!Array.isArray(value.matrix) || !value.matrix.every(isNumberValue)) return false
  if (!isElementsValue(value.elements)) return false
  if (Object.hasOwn(value, 'clips') && !isClipsValue(value.clips)) return false
  return isNumberValue(value.pathIndex)
}

interface ResumedPenState {
  nodeId: string
  vertices: VectorNetwork['vertices']
  segments: VectorNetwork['segments']
  path: {
    network: VectorNetwork
    vertices: number[]
    segments: Array<{ index: number; reversed: boolean }>
  }
}

function isPenStateValue(value: unknown): value is ResumedPenState {
  if (!isPlainObject(value)) return false
  if (!hasExactKeys(value, ['nodeId', 'vertices', 'segments', 'path'])) return false
  if (typeof value.nodeId !== 'string') return false
  if (!Array.isArray(value.vertices) || !Array.isArray(value.segments)) return false
  if (
    !isVectorNetworkValue({
      vertices: value.vertices,
      segments: value.segments,
      regions: []
    })
  )
    return false
  const path = value.path
  if (!isPlainObject(path) || !hasExactKeys(path, ['network', 'vertices', 'segments']))
    return false
  if (!isVectorNetworkValue(path.network)) return false
  const network = path.network
  if (
    !Array.isArray(path.vertices) ||
    !path.vertices.every(
      (index) => isIntegerValue(index) && index >= 0 && index < network.vertices.length
    )
  )
    return false
  if (
    !Array.isArray(path.segments) ||
    !path.segments.every(
      (segment) =>
        isPlainObject(segment) &&
        hasExactKeys(segment, ['index', 'reversed']) &&
        isIntegerValue(segment.index) &&
        segment.index >= 0 &&
        segment.index < network.segments.length &&
        typeof segment.reversed === 'boolean'
    )
  )
    return false
  return true
}

function isVectorizedValue(value: unknown): value is SVGVectorizeResult {
  return (
    isPlainObject(value) &&
    hasExactKeys(value, ['paths', 'texts', 'contentBounds']) &&
    Array.isArray(value.paths) &&
    value.paths.every(isVectorizedPathValue) &&
    Array.isArray(value.texts) &&
    value.texts.every(isVectorizedTextValue) &&
    isRectValue(value.contentBounds)
  )
}

// The node types the editor knows (the E1 driver's list, `scene-graph/core.ts` NODE_TYPES).
const NODE_TYPES: ReadonlySet<string> = new Set<NodeType>([
  'CANVAS',
  'FRAME',
  'RECTANGLE',
  'ROUNDED_RECTANGLE',
  'ELLIPSE',
  'TEXT',
  'LINE',
  'STAR',
  'POLYGON',
  'VECTOR',
  'BOOLEAN_OPERATION',
  'GROUP',
  'SECTION',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE',
  'CONNECTOR',
  'SHAPE_WITH_TEXT',
  'STICKY',
  'SLICE',
  'SCRIPT'
])

function nodeType(op: Op): NodeType {
  const type = text(op, 'type')
  if (!NODE_TYPES.has(type)) throw new InvalidOpError('unsupported node type')
  return type as NodeType
}

function choice<T extends string>(op: Op, key: string, options: readonly T[]): T {
  const value = text(op, key)
  if (!(options as readonly string[]).includes(value))
    throw new InvalidOpError(`"${key}" must be one of ${options.join(', ')}`)
  return value as T
}

function modifiers(op: Op): { pin?: boolean; centre?: boolean } {
  return { pin: optionalBool(op, 'pin'), centre: optionalBool(op, 'centre') }
}

const CAPS = [
  'ARROW_EQUILATERAL',
  'ARROW_LINES',
  'CIRCLE_FILLED',
  'DIAMOND_FILLED',
  'NONE',
  'ROUND',
  'SQUARE',
  'TRIANGLE_FILLED'
] as const

function bool(op: Op, key: string): boolean {
  const value = optionalBool(op, key)
  if (value === undefined) throw new InvalidOpError(`"${key}" must be a boolean`)
  return value
}

const AXES = ['horizontal', 'vertical'] as const
const TEXT_SIZES = ['small', 'medium', 'large', 'extraLarge', 'huge'] as const

const ANCHORS = [
  'top-left',
  'top',
  'top-right',
  'left',
  'center',
  'right',
  'bottom-left',
  'bottom',
  'bottom-right'
] as const

function anchorOf(op: Op): ScaleAnchor | { x: number; y: number } | undefined {
  if (op.anchor === undefined) return undefined
  const value = decode(op.anchor)
  if (typeof value === 'string') return choice(op, 'anchor', ANCHORS)
  if (typeof value === 'object' && value !== null) {
    const point = value as Record<string, unknown>
    if (typeof point.x === 'number' && typeof point.y === 'number') return { x: point.x, y: point.y }
  }
  throw new InvalidOpError('"anchor" must be a name or a point')
}

interface Preset {
  name: string
  width: number
  height: number
}

function presetOf(op: Op): Preset {
  const value = decode(op.preset)
  const bad = () => new InvalidOpError('"preset" must be {name, width, height}')
  if (typeof value !== 'object' || value === null) throw bad()
  const preset = value as Record<string, unknown>
  if (
    typeof preset.name !== 'string' ||
    typeof preset.width !== 'number' ||
    typeof preset.height !== 'number'
  )
    throw bad()
  return { name: preset.name, width: preset.width, height: preset.height }
}

function plainColor(op: Op, key: string): { r: number; g: number; b: number; a: number } {
  const bad = () => new InvalidOpError(`"${key}" must be a colour`)
  const value = decode(op[key])
  if (typeof value !== 'object' || value === null) throw bad()
  const { r, g, b, a } = value as Record<string, unknown>
  if (typeof r !== 'number' || typeof g !== 'number' || typeof b !== 'number' || typeof a !== 'number')
    throw bad()
  return { r, g, b, a }
}

function colorOf(value: unknown, what: string): { color: SceneNode['fills'][number]['color']; opacity: number } {
  const bad = () => new InvalidOpError(`"${what}" must be a colour with an opacity`)
  if (typeof value !== 'object' || value === null) throw bad()
  const { color, opacity } = value as Record<string, unknown>
  if (typeof color !== 'object' || color === null || typeof opacity !== 'number') throw bad()
  const { r, g, b, a } = color as Record<string, unknown>
  if (typeof r !== 'number' || typeof g !== 'number' || typeof b !== 'number' || typeof a !== 'number')
    throw bad()
  return { color: { r, g, b, a }, opacity }
}

/** The scale session `editorBeginScale` made, for the ops that drive it. */
let session: ScaleSession | null = null

const e5Ops: SliceOps = (name, op, run) => {
  switch (name) {
    // Alignment
    case 'editorAlignNodes':
      editorOf(run.graph).editor.alignNodes(
        textList(op, 'ids'),
        choice(op, 'axis', AXES),
        choice(op, 'align', ['min', 'center', 'max'] as const)
      )
      return encode(undefined)
    case 'editorDistributeNodes':
      editorOf(run.graph).editor.distributeNodes(textList(op, 'ids'), choice(op, 'axis', AXES))
      return encode(undefined)
    case 'editorCanDistributeNodes':
      return encode(editorOf(run.graph).editor.canDistributeNodes(textList(op, 'ids')))
    case 'editorCanArrangeNodes':
      return encode(editorOf(run.graph).editor.canArrangeNodes(textList(op, 'ids')))
    case 'editorAddVectorFrameBeside': {
      const vectorized = op.vectorized
      if (!isVectorizedValue(vectorized))
        throw new InvalidOpError('"vectorized" is malformed')
      const nodeId = text(op, 'nodeId')
      return encode(
        editorOf(run.graph).editor.addVectorFrameBeside(nodeId, vectorized) ?? null
      )
    }
    case 'editorSelectionSpacing':
      return encode(editorOf(run.graph).editor.selectionSpacing(textList(op, 'ids')))
    case 'editorSetSelectionSpacing':
      editorOf(run.graph).editor.setSelectionSpacing(textList(op, 'ids'), num(op, 'gap'))
      return encode(undefined)
    case 'editorTidyNodes':
      editorOf(run.graph).editor.tidyNodes(textList(op, 'ids'))
      return encode(undefined)
    case 'editorPackNodes':
      editorOf(run.graph).editor.packNodes(textList(op, 'ids'), choice(op, 'axis', AXES))
      return encode(undefined)
    case 'editorFlipNodes':
      editorOf(run.graph).editor.flipNodes(textList(op, 'ids'), choice(op, 'axis', AXES))
      return encode(undefined)
    case 'editorRotateNodes':
      editorOf(run.graph).editor.rotateNodes(textList(op, 'ids'), num(op, 'degrees'))
      return encode(undefined)
    // Guides
    case 'editorAddGuide':
      return encode(
        editorOf(run.graph).editor.addGuide(
          text(op, 'ownerId'),
          choice(op, 'axis', ['x', 'y'] as const),
          num(op, 'position')
        )
      )
    case 'editorMoveGuide':
      return encode(
        editorOf(run.graph).editor.moveGuide(text(op, 'ownerId'), text(op, 'guideId'), num(op, 'position'))
      )
    case 'editorRemoveGuide':
      return encode(editorOf(run.graph).editor.removeGuide(text(op, 'ownerId'), text(op, 'guideId')))
    case 'editorTransferGuide':
      return encode(
        editorOf(run.graph).editor.transferGuide(
          text(op, 'fromOwnerId'),
          text(op, 'toOwnerId'),
          text(op, 'guideId'),
          num(op, 'position')
        )
      )
    // Colours
    case 'documentColors':
      return encode(documentColors(run.graph, text(op, 'pageId')))
    case 'selectionColors':
      return encode(selectionColors(run.graph, textList(op, 'ids')))
    case 'replaceSelectionColor': {
      const updates = replaceSelectionColor(
        run.graph,
        textList(op, 'ids'),
        colorOf(decode(op.from), 'from'),
        colorOf(decode(op.to), 'to')
      )
      return `[${updates
        .map((u) => `{"id":${encode(u.id)},"changes":${canonicalNodeFields(u.changes)}}`)
        .join(',')}]`
    }
    case 'selectionColorsShown':
      return encode(selectionColorsShown(run.graph, textList(op, 'ids')))
    // Scale
    case 'editorScaleNodes':
      return encode(
        editorOf(run.graph).editor.scaleNodes(textList(op, 'ids'), num(op, 'factor'), anchorOf(op))
      )
    case 'editorScaleSelectionBounds':
      return encode(editorOf(run.graph).editor.scaleSelectionBounds())
    case 'editorBeginScale': {
      session = editorOf(run.graph).editor.beginScale(textList(op, 'ids'), optionalText(op, 'label'))
      return encode(session ? { bounds: session.bounds, rootIds: [...session.rootIds] } : null)
    }
    case 'scaleUpdate':
      session?.update(num(op, 'factor'), anchorOf(op))
      return encode(undefined)
    case 'scaleCommit':
      session?.commit()
      return encode(undefined)
    case 'scaleCancel':
      session?.cancel()
      return encode(undefined)
    // Structure ops that draw paths (no renderer: flatten and outline stroke only run their checks)
    case 'editorBooleanOperationSelected': {
      const { editor } = editorOf(run.graph)
      const made = editor.booleanOperationSelected(
        choice(op, 'operation', ['UNION', 'SUBTRACT', 'INTERSECT', 'EXCLUDE'] as const)
      )
      return encode(made ? made.id : null)
    }
    case 'editorFlattenSelected':
      return encode(editorOf(run.graph).editor.flattenSelected()?.id ?? null)
    case 'editorOutlineTextSelected':
      return encode(editorOf(run.graph).editor.outlineTextSelected()?.id ?? null)
    case 'editorOutlineStrokeSelected':
      return encode(editorOf(run.graph).editor.outlineStrokeSelected() ?? null)
    // Eyedropper
    case 'editorApplySampledColor': {
      const { editor } = editorOf(run.graph)
      const color = plainColor(op, 'color')
      const target = optionalText(op, 'target')
      if (target !== undefined && target !== 'fill' && target !== 'stroke')
        throw new InvalidOpError('"target" must be one of fill, stroke')
      return encode(applySampledColor(editor as never, color, target))
    }
    // Line ends
    case 'editorLineEndBegin':
      editorOf(run.graph).editor.lineEndBegin(
        text(op, 'nodeId'),
        choice(op, 'end', ['start', 'end'] as const),
        num(op, 'x'),
        num(op, 'y')
      )
      return encode(undefined)
    case 'editorLineEndDrag':
      editorOf(run.graph).editor.lineEndDrag(num(op, 'x'), num(op, 'y'), {
        shift: optionalBool(op, 'shift'),
        alt: optionalBool(op, 'alt')
      })
      return encode(undefined)
    case 'editorLineEndCommit':
      editorOf(run.graph).editor.lineEndCommit()
      return encode(undefined)
    case 'editorLineEndCancel':
      editorOf(run.graph).editor.lineEndCancel()
      return encode(undefined)
    // Shapes
    case 'setPageColor': {
      const c = { r: num(op, 'r'), g: num(op, 'g'), b: num(op, 'b'), a: num(op, 'a') }
      editorOf(run.graph).editor.setPageColor(c)
      return encode(undefined)
    }
    case 'editorCreateShape':
      return encode(
        editorOf(run.graph).editor.createShape(
          nodeType(op),
          num(op, 'x'),
          num(op, 'y'),
          num(op, 'w'),
          num(op, 'h'),
          optionalText(op, 'parentId'),
          optionalText(op, 'name')
        )
      )
    case 'editorCreateFrameFromPreset':
      return encode(editorOf(run.graph).editor.createFrameFromPreset(presetOf(op)))
    case 'editorResizeFrameToPreset':
      editorOf(run.graph).editor.resizeFrameToPreset(text(op, 'id'), presetOf(op))
      return encode(undefined)
    case 'editorAdoptCoveredLayers':
      editorOf(run.graph).editor.adoptCoveredLayers(text(op, 'containerId'))
      return encode(undefined)
    // Image edit
    case 'editorSetImage': {
      const bytes = (op as Record<string, unknown>).bytes
      if (!Array.isArray(bytes) || !bytes.every((b) => Number.isInteger(b) && b >= 0 && b < 256))
        throw new InvalidOpError('"bytes" must be a list of bytes')
      run.graph.images.set(text(op, 'hash'), Uint8Array.from(bytes as number[]))
      return encode(undefined)
    }
    case 'editorCanEditImage':
      return encode(editorOf(run.graph).editor.canEditImage(text(op, 'id'), optionalNum(op, 'index')))
    case 'editorStartImageEdit':
      return encode(editorOf(run.graph).editor.startImageEdit(optionalText(op, 'id'), optionalNum(op, 'index')))
    case 'editorEndImageEdit':
      editorOf(run.graph).editor.endImageEdit()
      return encode(undefined)
    // Gradient edit
    case 'editorSetGradientEdit': {
      const editor = editorOf(run.graph).editor
      editor.state.gradientEdit =
        op.nodeId === undefined
          ? null
          : {
              nodeId: text(op, 'nodeId'),
              paint: choice(op, 'paint', ['fills', 'strokes'] as const),
              index: num(op, 'index'),
              stop: num(op, 'stop')
            }
      return encode(undefined)
    }
    case 'editorGradientEdit':
      return encode(editorOf(run.graph).editor.state.gradientEdit ?? null)
    case 'editorEditedGradient': {
      const edit = editorOf(run.graph).editor.state.gradientEdit
      const found = editedGradient(run.graph, edit)
      if (!found) return encode(null)
      const t = found.transform
      return encode({
        id: found.node.id,
        type: found.type,
        transform: { m00: t.m00, m01: t.m01, m02: t.m02, m10: t.m10, m11: t.m11, m12: t.m12 },
        stops: (found.paint.gradientStops ?? []).map((stop) => stop.position)
      })
    }
    case 'editorEditedGradientLayout': {
      const edit = editorOf(run.graph).editor.state.gradientEdit
      const viewport = { panX: num(op, 'panX'), panY: num(op, 'panY'), zoom: num(op, 'zoom') }
      const preview =
        op.previewNodeId === undefined
          ? null
          : { nodeId: text(op, 'previewNodeId'), angle: num(op, 'previewAngle') }
      return encode(editedGradientLayout(run.graph, edit, viewport, preview))
    }
    // Pen and pencil
    case 'editorPenAddVertex':
      editorOf(run.graph).editor.penAddVertex(num(op, 'x'), num(op, 'y'))
      return encode(undefined)
    case 'editorPenSetDragTangent': {
      const tangent = (op as Record<string, unknown>).oppositeTangent
      const isPoint = (v: unknown) =>
        typeof v === 'object' && v !== null && typeof (v as { x?: unknown }).x === 'number' && typeof (v as { y?: unknown }).y === 'number'
      if (tangent !== undefined && tangent !== null && !isPoint(tangent))
        throw new InvalidOpError('"oppositeTangent" must be {x, y} or null')
      editorOf(run.graph).editor.penSetDragTangent(num(op, 'x'), num(op, 'y'), {
        keepOpposite: optionalBool(op, 'keepOpposite'),
        constrainToOpposite: optionalBool(op, 'constrainToOpposite'),
        ...(tangent === undefined ? {} : { oppositeTangent: tangent as { x: number; y: number } | null })
      })
      return encode(undefined)
    }
    case 'editorPenSetClosingToFirst':
      editorOf(run.graph).editor.penSetClosingToFirst(bool(op, 'closing'))
      return encode(undefined)
    case 'editorPenSetPendingClose':
      editorOf(run.graph).editor.penSetPendingClose(bool(op, 'closing'))
      return encode(undefined)
    case 'editorPenSetKnotPosition':
      editorOf(run.graph).editor.penSetKnotPosition(num(op, 'x'), num(op, 'y'))
      return encode(undefined)
    case 'editorPenResume': {
      const parsed: unknown = JSON.parse(text(op, 'state'))
      if (!isPenStateValue(parsed)) throw new InvalidOpError('"state" is malformed')
      const state = parsed
      const node = run.graph.getNode(state.nodeId)
      if (!node) throw new InvalidOpError('"nodeId" names no layer')
      const editor = editorOf(run.graph).editor
      editor.state.penState = {
        vertices: state.vertices,
        segments: state.segments,
        dragTangent: null,
        oppositeDragTangent: null,
        closingStartTangent: null,
        pendingClose: false,
        closingToFirst: false,
        resumingNodeId: state.nodeId,
        resumedPath: state.path,
        resumedFills: [...node.fills],
        resumedStrokes: [...node.strokes]
      }
      return encode(undefined)
    }
    case 'editorPenCommit':
      editorOf(run.graph).editor.penCommit(bool(op, 'closed'))
      return encode(undefined)
    case 'editorPenCancel':
      editorOf(run.graph).editor.penCancel()
      return encode(undefined)
    case 'editorPencilBegin':
      editorOf(run.graph).editor.pencilBegin(num(op, 'x'), num(op, 'y'))
      return encode(undefined)
    case 'editorPencilAddPoint':
      editorOf(run.graph).editor.pencilAddPoint(num(op, 'x'), num(op, 'y'), optionalBool(op, 'straight'))
      return encode(undefined)
    case 'editorPencilCommit':
      return encode(editorOf(run.graph).editor.pencilCommit(optionalText(op, 'parentId')))
    case 'editorPencilCancel':
      editorOf(run.graph).editor.pencilCancel()
      return encode(undefined)
    // Connectors
    case 'editorConnectorHover':
      editorOf(run.graph).editor.connectorHover(num(op, 'x'), num(op, 'y'), modifiers(op))
      return encode(undefined)
    case 'editorConnectorBegin':
      editorOf(run.graph).editor.connectorBegin(num(op, 'x'), num(op, 'y'), modifiers(op))
      return encode(undefined)
    case 'editorConnectorDrag':
      editorOf(run.graph).editor.connectorDrag(num(op, 'x'), num(op, 'y'), modifiers(op))
      return encode(undefined)
    case 'editorConnectorRelease':
      editorOf(run.graph).editor.connectorRelease(
        num(op, 'x'),
        num(op, 'y'),
        bool(op, 'moved'),
        modifiers(op)
      )
      return encode(undefined)
    case 'editorConnectorCancel':
      editorOf(run.graph).editor.connectorCancel()
      return encode(undefined)
    case 'editorConnectorEndpointBegin': {
      const end = choice(op, 'end', ['start', 'end'] as const)
      editorOf(run.graph).editor.connectorEndpointBegin(
        text(op, 'connectorId'),
        end === 'start' ? 'connectorStart' : 'connectorEnd'
      )
      return encode(undefined)
    }
    case 'editorConnectorEndpointDrag':
      editorOf(run.graph).editor.connectorEndpointDrag(num(op, 'x'), num(op, 'y'), modifiers(op))
      return encode(undefined)
    case 'editorConnectorEndpointCommit':
      editorOf(run.graph).editor.connectorEndpointCommit()
      return encode(undefined)
    case 'editorConnectorEndpointCancel':
      editorOf(run.graph).editor.connectorEndpointCancel()
      return encode(undefined)
    case 'editorConnectorLineBegin': {
      const part = (op as Record<string, unknown>).part
      if (typeof part !== 'object' || part === null) throw new InvalidOpError('"part" must be an object')
      const kind = (part as Record<string, unknown>).kind
      let linePart: { kind: 'segment'; index: number } | { kind: 'curve' } | { kind: 'label' }
      if (kind === 'segment') {
        const index = (part as Record<string, unknown>).index
        if (typeof index !== 'number') throw new InvalidOpError('"part.index" must be a number')
        linePart = { kind, index }
      } else if (kind === 'curve' || kind === 'label') linePart = { kind }
      else throw new InvalidOpError('"part.kind" must be segment, curve or label')
      editorOf(run.graph).editor.connectorLineBegin(text(op, 'connectorId'), linePart, num(op, 'x'), num(op, 'y'))
      return encode(undefined)
    }
    case 'editorConnectorLineDrag':
      editorOf(run.graph).editor.connectorLineDrag(num(op, 'x'), num(op, 'y'))
      return encode(undefined)
    case 'editorConnectorLineCommit':
      editorOf(run.graph).editor.connectorLineCommit()
      return encode(undefined)
    case 'editorConnectorLineCancel':
      editorOf(run.graph).editor.connectorLineCancel()
      return encode(undefined)
    case 'editorSetConnectorLineType':
      editorOf(run.graph).editor.setConnectorLineType(
        textList(op, 'ids'),
        choice(op, 'lineType', ['CURVED', 'ELBOWED', 'STRAIGHT'] as const)
      )
      return encode(undefined)
    case 'editorSetConnectorCap':
      editorOf(run.graph).editor.setConnectorCap(
        textList(op, 'ids'),
        choice(op, 'end', ['start', 'end'] as const),
        choice(op, 'cap', CAPS)
      )
      return encode(undefined)
    case 'editorSetConnectorColor':
      editorOf(run.graph).editor.setConnectorColor(textList(op, 'ids'), choice(op, 'name', FIGJAM_COLOR_NAMES))
      return encode(undefined)
    case 'editorSetConnectorThick':
      editorOf(run.graph).editor.setConnectorThick(textList(op, 'ids'), bool(op, 'thick'))
      return encode(undefined)
    case 'editorSetConnectorDashed':
      editorOf(run.graph).editor.setConnectorDashed(textList(op, 'ids'), bool(op, 'dashed'))
      return encode(undefined)
    case 'bendConnectorThrough': {
      const node = run.graph.getNode(text(op, 'connectorId'))
      if (!node) throw new InvalidOpError('"connectorId" must name a layer')
      bendConnectorThrough(run.graph, node, pointList(op.points))
      return encode(undefined)
    }
    // Stickies
    case 'editorCreateStickyNote':
      return encode(
        editorOf(run.graph).editor.createStickyNote(text(op, 'parentId'), {
          x: num(op, 'x'),
          y: num(op, 'y')
        }).id
      )
    case 'editorSetStickyColor':
      editorOf(run.graph).editor.setStickyColor(textList(op, 'ids'), plainColor(op, 'color'))
      return encode(undefined)
    case 'editorSetStickyTextSize':
      editorOf(run.graph).editor.setStickyTextSize(textList(op, 'ids'), choice(op, 'size', TEXT_SIZES))
      return encode(undefined)
    case 'editorSetStickyAuthorVisible':
      editorOf(run.graph).editor.setStickyAuthorVisible(textList(op, 'ids'), bool(op, 'visible'))
      return encode(undefined)
    case 'editorScaleStickyNote':
      editorOf(run.graph).editor.scaleStickyNote(text(op, 'id'), num(op, 'scale'), {
        x: num(op, 'x'),
        y: num(op, 'y')
      })
      return encode(undefined)
    case 'editorSetStickyWide': {
      const anchor = optionalText(op, 'anchor')
      if (anchor !== undefined && anchor !== 'left' && anchor !== 'right')
        throw new InvalidOpError('"anchor" must be one of left, right')
      editorOf(run.graph).editor.setStickyWide(text(op, 'id'), bool(op, 'wide'), anchor)
      return encode(undefined)
    }
    // Shapes with text
    case 'editorSetShapeWithTextKind':
      editorOf(run.graph).editor.setShapeWithTextKind(choice(op, 'kind', SHAPE_WITH_TEXT_TYPES))
      return encode(undefined)
    case 'editorChangeShapesWithTextKind':
      editorOf(run.graph).editor.changeShapesWithTextKind(
        textList(op, 'ids'),
        choice(op, 'kind', SHAPE_WITH_TEXT_TYPES)
      )
      return encode(undefined)
    case 'editorSetShapesWithTextColor':
      editorOf(run.graph).editor.setShapesWithTextColor(
        textList(op, 'ids'),
        choice(op, 'name', FIGJAM_COLOR_NAMES)
      )
      return encode(undefined)
    case 'editorSetShapesWithTextFillMode':
      editorOf(run.graph).editor.setShapesWithTextFillMode(
        textList(op, 'ids'),
        choice(op, 'mode', ['fill', 'transparent', 'none'] as const)
      )
      return encode(undefined)
    case 'editorSetShapesWithTextLineStyle':
      editorOf(run.graph).editor.setShapesWithTextLineStyle(
        textList(op, 'ids'),
        choice(op, 'style', ['solid', 'dashed', 'none'] as const)
      )
      return encode(undefined)
    case 'editorSetShapesWithTextLineColor':
      editorOf(run.graph).editor.setShapesWithTextLineColor(
        textList(op, 'ids'),
        choice(op, 'name', FIGJAM_COLOR_NAMES)
      )
      return encode(undefined)
    case 'editorSetShapesWithTextTextSize':
      editorOf(run.graph).editor.setShapesWithTextTextSize(textList(op, 'ids'), choice(op, 'size', TEXT_SIZES))
      return encode(undefined)
    default:
      return undefined
  }
}

/** A list of `{x, y}` points, as `bendConnectorThrough` takes them. */
function pointList(value: unknown): { x: number; y: number }[] {
  const isPoint = (item: unknown): item is { x: number; y: number } => {
    if (typeof item !== 'object' || item === null) return false
    const point = item as { x?: unknown; y?: unknown }
    return typeof point.x === 'number' && typeof point.y === 'number'
  }
  if (!Array.isArray(value) || !value.every(isPoint))
    throw new InvalidOpError('"points" must be a list of {x, y}')
  return value as { x: number; y: number }[]
}

/** `crypto.randomUUID` as a counter: the n-th call returns n as the last twelve digits. */
async function withCountedUuids<T>(run: () => Promise<T>): Promise<T> {
  const original = Object.getOwnPropertyDescriptor(globalThis.crypto, 'randomUUID')
  let count = 0
  const counted = () => {
    count += 1
    return `00000000-0000-4000-8000-${String(count).padStart(12, '0')}` as `${string}-${string}-${string}-${string}-${string}`
  }
  Object.defineProperty(globalThis.crypto, 'randomUUID', {
    value: counted,
    configurable: true,
    writable: true
  })
  try {
    return await run()
  } finally {
    if (original) Object.defineProperty(globalThis.crypto, 'randomUUID', original)
    else Reflect.deleteProperty(globalThis.crypto, 'randomUUID')
  }
}

interface GrabbedRun {
  graph: SceneGraph
  results: string[]
  runOne(op: unknown, rethrow: boolean): void
  output(): string
}

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

interface ArrangeOp {
  op: 'editorArrangeNodes'
  ids: string[]
  options: ArrangeLayersOptions
}

export async function runEditorE5Script(script: string): Promise<string> {
  session = null
  try {
    return await withCountedUuids(async () => {
      let grabbed: GrabbedRun | null = null
      runEditorScriptWith('[{"op":"__grab"}]', (name, op, run) => {
        if (name === '__grab' && grabbed === null) {
          grabbed = run as unknown as GrabbedRun
          return 'null'
        }
        return e5Ops(name, op, run)
      })
      let items: unknown
      try {
        items = JSON.parse(script)
      } catch {
        // The script is not JSON: the runner's own refusal, as before.
        return runEditorScriptWith(script, e5Ops)
      }
      if (!Array.isArray(items)) return runEditorScriptWith(script, e5Ops)
      if (!grabbed) return '{"error":"failed to initialize script run"}'
      const run: GrabbedRun = grabbed
      run.results.splice(0)
      for (const item of items) {
        if (item.op !== 'editorArrangeNodes') {
          run.runOne(item, false)
          continue
        }
        const op = item as ArrangeOp
        try {
          // `arrangeNodes` awaits ELK before it records its step; the port's sandbox runs it
          // synchronously, so the results line up op by op.
          const editor = editorOf(run.graph).editor
          const ids = textList(op, 'ids')
          const moved = await editor.arrangeNodes(ids, op.options)
          run.results.push(`{"ok":${encode(moved)}}`)
        } catch (error) {
          run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
        }
      }
      return run.output()
    })
  } finally {
    session = null
  }
}

void optionalNum
