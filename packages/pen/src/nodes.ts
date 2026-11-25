import type {
  AxisSizingMode,
  LayoutMode,
  LayoutSizing,
  NodeType,
  SceneGraph,
  SceneNode
} from '@pairdraw/scene-graph'
import { normalizeEffects } from '@pairdraw/scene-graph/effects'
import { CORNER_FIELDS } from '@pairdraw/scene-graph/fields'
import type { FontFamilyStyle } from '@pairdraw/scene-graph/font-style'
import { fillSizingFields } from '@pairdraw/scene-graph/layout'
import type { Color } from '@pairdraw/scene-graph/primitives'

import { ANNOTATION_TYPES, applyAnnotation, createAnnotation, isAnnotation } from './annotations'
import { convertEffects } from './effects'
import { ellipseArc } from './geometry'
import { drawIcon, insideComponent, useIconComponent } from './icons'
import type { PenImages } from './images'
import {
  applyCornerRadius,
  applyPadding,
  mapAlignItems,
  mapJustifyContent,
  mapLayoutMode,
  parseSize
} from './layout'
import { applyStroke, convertPaints, strokeFields, type PenShaderSources } from './paints'
import { applyPlaceholderLook, isPlaceholder, placeholderLabel } from './placeholders'
import { isPlain, type PenPlacement } from './placement'
import { applyPenPluginData, UNRESOLVED_REF } from './plugin-data'
import type { NodeFields, PenNode, PenOverride } from './schema'
import { createPenSlot } from './slots'
import { applyTextProps } from './text'
import { bindIfVar, resolveBoolean, resolveNumber, type VarContext } from './variables'

/** Where icon glyphs come from, as the host loaded them. */
export interface PenIconSource {
  /**
   * Draws the icon `name` into the frame, `size` square at its origin, painted `color` where the
   * icon takes its colour and drawn with `options` where its set has them. False when the source
   * does not have it.
   */
  draw(
    graph: SceneGraph,
    frameId: string,
    name: string,
    size: number,
    color: Color,
    options?: Record<string, number>
  ): boolean
}

/** What reading one document builds up. */
export interface Build {
  graph: SceneGraph
  ctx: VarContext
  images: PenImages
  /** Shader files the document's paints and effects name, by URL, as their source. */
  shaders: PenShaderSources | undefined
  icons: PenIconSource | undefined
  /** The family and style of each font the document bundles, by the name its text gives it. */
  fonts: ReadonlyMap<string, FontFamilyStyle>
  /** Reusable nodes by their pen.dev ID. */
  components: Map<string, PenNode>
  /** The pen.dev fields each layer was built from, its instance's and overrides' merged in. */
  effective: Map<string, PenNode>
  /** Instances in reading order, with the `ref` node that made each. */
  instances: Map<string, PenNode>
  /** pen.dev's placement of each turned or mirrored layer, and of every group. */
  placements: Map<string, PenPlacement>
  /** Groups in reading order. */
  groupIds: Set<string>
  /** Called with a node type the reader does not know. */
  onUnknownNodeType?: (type: string) => void
  /** The components icons in components are instances of, by glyph and size. */
  iconComponents: Map<string, string>
  /** The page those components are on, added with the first one. */
  iconPageId: string | null
  /** Layers whose children an override replaced, whose instances are detached. */
  replaced: Set<string>
}

function penPlacement(pen: PenOverride, ctx: VarContext): PenPlacement {
  return {
    x: pen.x ?? 0,
    y: pen.y ?? 0,
    rotation: resolveNumber(pen.rotation, ctx),
    flipX: resolveBoolean(pen.flipX, ctx, false),
    flipY: resolveBoolean(pen.flipY, ctx, false)
  }
}

/**
 * A `line` runs from its box's top-left corner to its bottom-right, so a line with no height is
 * a line layer and any other one a vector drawn across its box.
 */
function isFlatLine(pen: PenNode, ctx: VarContext): boolean {
  const height = parseSize(pen.height, 100, ctx)
  return height.sizing === 'FIXED' && height.value === 0
}

const KNOWN_PEN_TYPES = new Set([
  'frame',
  'line',
  'rectangle',
  'ellipse',
  'polygon',
  'group',
  'text',
  'icon_font',
  'path',
  'icon',
  'sticky',
  'ref',
  // The annotation cards read as stickies; they are known types, not placeholders.
  ...ANNOTATION_TYPES
])

function sceneType(pen: PenNode, ctx: VarContext, warn?: (type: string) => void): NodeType {
  if (!KNOWN_PEN_TYPES.has(pen.type)) warn?.(pen.type)
  if (pen.type === 'frame') return pen.reusable ? 'COMPONENT' : 'FRAME'
  if (pen.type === 'line') return isFlatLine(pen, ctx) ? 'LINE' : 'VECTOR'
  if (isAnnotation(pen)) return 'STICKY'
  if (pen.type === 'rectangle') return 'RECTANGLE'
  if (pen.type === 'ellipse') return 'ELLIPSE'
  if (pen.type === 'polygon') return 'POLYGON'
  if (pen.type === 'group') return 'GROUP'
  if (pen.type === 'text' || pen.type === 'icon_font') return 'TEXT'
  if (pen.type === 'path') return 'VECTOR'
  return 'FRAME'
}

function resolveSizing(pen: PenNode, ctx: VarContext) {
  const isTextLike = pen.type === 'text' || pen.type === 'icon_font'
  const defaultSize = isTextLike ? 20 : 100
  const defaultW = isTextLike && pen.width === undefined ? 0 : defaultSize
  const w = parseSize(pen.width, defaultW, ctx)
  const h = parseSize(pen.height, defaultSize, ctx)
  const layout = mapLayoutMode(pen)

  if (pen.width === undefined && layout !== 'NONE') w.sizing = 'HUG'
  if (pen.height === undefined && layout !== 'NONE') h.sizing = 'HUG'

  return { w, h, layout, isTextLike }
}

function applyAutoLayout(
  node: SceneNode,
  layoutMode: LayoutMode,
  pen: PenNode,
  widthSizing: LayoutSizing,
  heightSizing: LayoutSizing,
  ctx: VarContext
): void {
  node.layoutMode = layoutMode
  node.primaryAxisAlign = mapJustifyContent(pen.justifyContent)
  node.counterAxisAlign = mapAlignItems(pen.alignItems)
  node.itemSpacing = resolveNumber(pen.gap, ctx)
  bindIfVar(node, 'itemSpacing', pen.gap, ctx)
  node.strokesIncludedInLayout = pen.layoutIncludeStroke ?? false

  // Fill is the child's grow or stretch, set with its parent; the frame itself stays fixed.
  const own = (sizing: LayoutSizing): AxisSizingMode => (sizing === 'HUG' ? 'HUG' : 'FIXED')
  if (layoutMode === 'VERTICAL') {
    node.primaryAxisSizing = own(heightSizing)
    node.counterAxisSizing = own(widthSizing)
  } else {
    node.primaryAxisSizing = own(widthSizing)
    node.counterAxisSizing = own(heightSizing)
  }
  // pen.dev keeps `gap` between children under `space_between`, as CSS does; auto layout drops it.
  // A hugging frame has no free space to spread, so packing it from the start lays it out the same.
  if (node.primaryAxisAlign === 'SPACE_BETWEEN' && node.primaryAxisSizing === 'HUG') {
    node.primaryAxisAlign = 'MIN'
  }
}

const PLACEMENT_FIELDS = ['x', 'y', 'rotation', 'flipX', 'flipY'] as const

/** What `applyStroke` writes: a stroke's weight and alignment are its paints'. */
const STROKE_WRITES = [
  'strokes',
  'independentStrokeWeights',
  'borderTopWeight',
  'borderRightWeight',
  'borderBottomWeight',
  'borderLeftWeight',
  'strokeCap',
  'strokeJoin'
] as const

/**
 * The layer fields each property `applyPenProperties` reads writes. A property that writes none of
 * the layer's own fields maps to none: bookkeeping, the decorations pen.dev does not draw, and an
 * icon's glyph, which is the layer's children or the component it shows.
 */
const PROPERTY_FIELDS = {
  name: ['name'],
  context: ['pluginData'],
  metadata: ['pluginData'],
  x: PLACEMENT_FIELDS,
  y: PLACEMENT_FIELDS,
  width: ['width'],
  height: ['height'],
  reusable: [],
  theme: ['variableModes'],
  enabled: ['visible'],
  opacity: ['opacity'],
  flipX: PLACEMENT_FIELDS,
  flipY: PLACEMENT_FIELDS,
  layoutPosition: ['layoutPositioning'],
  rotation: PLACEMENT_FIELDS,
  fill: ['fills'],
  stroke: STROKE_WRITES,
  strokeWidth: [...STROKE_WRITES, 'strokeWeight'],
  strokeLinecap: ['strokes', 'strokeCap'],
  strokeLinejoin: ['strokes', 'strokeJoin'],
  strokeAlignment: ['strokes', 'strokeAlign'],
  effect: ['effects'],
  cornerRadius: CORNER_FIELDS,
  layout: ['layoutMode'],
  gap: ['itemSpacing'],
  layoutIncludeStroke: ['strokesIncludedInLayout'],
  padding: ['paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft'],
  justifyContent: ['primaryAxisAlign'],
  alignItems: ['counterAxisAlign'],
  clip: ['clipsContent'],
  status: ['status'],
  placeholder: ['pluginData'],
  slot: ['pluginData'],
  innerRadius: ['arcData'],
  startAngle: ['arcData'],
  sweepAngle: ['arcData'],
  polygonCount: ['pointCount'],
  geometry: ['vectorNetwork'],
  fillRule: ['vectorNetwork'],
  viewBox: ['vectorNetwork'],
  content: ['text'],
  textGrowth: ['textAutoResize'],
  fontFamily: ['fontFamily'],
  fontSize: ['fontSize'],
  fontWeight: ['fontWeight'],
  fontStyle: ['italic'],
  letterSpacing: ['letterSpacing'],
  lineHeight: ['lineHeight'],
  textAlign: ['textAlignHorizontal'],
  textAlignVertical: ['textAlignVertical'],
  underline: [],
  strikethrough: [],
  href: ['styleRuns'],
  library: [],
  icon: [],
  weight: [],
  iconFontName: [],
  iconFontFamily: [],
  ref: [],
  model: ['pluginData'],
  scriptUri: ['pluginData'],
  inputs: ['pluginData'],
  url: ['pluginData'],
  deviceId: ['pluginData'],
  zoom: ['pluginData'],
  scrollX: ['pluginData'],
  scrollY: ['pluginData']
} satisfies Record<keyof NodeFields, readonly (keyof SceneNode)[]>

/** Every pen field an override can name, and the scene fields it writes (see PROPERTY_FIELDS). */
export const PEN_PROPERTY_FIELDS = Object.keys(PROPERTY_FIELDS) as (keyof typeof PROPERTY_FIELDS)[]

const isProperty = (key: string): key is keyof typeof PROPERTY_FIELDS => key in PROPERTY_FIELDS

/**
 * The fields the properties `pen` carries write, whatever their values: pen.dev keeps a property
 * an instance sets even when it equals its component's, so a later change to the component does
 * not reach it.
 */
export function fieldsSetBy(pen: PenOverride): (keyof SceneNode)[] {
  return Object.keys(pen).flatMap((key) => (isProperty(key) ? PROPERTY_FIELDS[key] : []))
}

function drawIconLayer(node: SceneNode, pen: PenNode, build: Build): void {
  if (node.type === 'INSTANCE') useIconComponent(node, pen, build)
  else drawIcon(node, pen, build)
}

/**
 * Draws a filling or fitting icon again at its laid-out size, which reading it could only guess.
 * Drawing takes the icon's colour from its fill and moves it to the glyph, so the fill is read again.
 */
export function redrawIconAtLaidOutSize(node: SceneNode, pen: PenNode, build: Build): void {
  const { w, h } = resolveSizing(pen, build.ctx)
  if (w.sizing === 'FIXED' && h.sizing === 'FIXED') return
  node.fills = convertPaints(pen.fill, 'fills', build.ctx, node, build.images, build.shaders)
  drawIconLayer(node, pen, build)
}

/**
 * Sets every field a layer takes from its pen.dev fields, so a layer copied from a component can be
 * given its overrides by applying its merged fields again. Turned and mirrored layers are built
 * upright and placed once laid out.
 */
// eslint-disable-next-line complexity -- .pen node mapping touches many format-specific fields
export function applyPenProperties(node: SceneNode, pen: PenNode, build: Build): void {
  if (node.type === 'STICKY') {
    applyAnnotation(node, pen, build)
    return
  }
  const { graph, ctx } = build
  const { w, h, layout, isTextLike } = resolveSizing(pen, ctx)
  const hasChildren = (pen.children?.length ?? 0) > 0 || node.childIds.length > 0
  const parentLayout = (node.parentId && graph.getNode(node.parentId)?.layoutMode) || 'NONE'
  // An absolute layer leaves its parent's flow; fill sizing then falls back to its value.
  const absolute = pen.layoutPosition === 'absolute' && parentLayout !== 'NONE'
  const flowLayout = absolute ? 'NONE' : parentLayout

  Object.assign(node, {
    name: pen.name ?? (pen.type === 'icon_font' ? (pen.iconFontName ?? 'Icon') : pen.type),
    x: pen.x ?? 0,
    y: pen.y ?? 0,
    rotation: 0,
    flipX: false,
    flipY: false,
    width: w.value,
    height: h.value,
    minWidth: !hasChildren && w.fitContentFallback !== undefined ? w.fitContentFallback : null,
    minHeight: !hasChildren && h.fitContentFallback !== undefined ? h.fitContentFallback : null,
    visible: resolveBoolean(pen.enabled, ctx),
    opacity: resolveNumber(pen.opacity, ctx, 1),
    clipsContent: resolveBoolean(pen.clip, ctx, false),
    status: pen.status ?? null,
    layoutPositioning: absolute ? 'ABSOLUTE' : 'AUTO',
    layoutGrow: 0,
    layoutAlignSelf: 'AUTO',
    boundVariables: {},
    variableModes: pen.theme ? ctx.variableModes(pen.theme) : {}
  } satisfies Partial<SceneNode>)
  bindIfVar(node, 'visible', pen.enabled, ctx)
  bindIfVar(node, 'opacity', pen.opacity, ctx)
  bindIfVar(node, 'width', pen.width, ctx)
  bindIfVar(node, 'height', pen.height, ctx)

  node.layoutMode = 'NONE'
  if (layout !== 'NONE') {
    const widthSizing = flowLayout === 'NONE' && w.sizing === 'FILL' ? 'FIXED' : w.sizing
    const heightSizing = flowLayout === 'NONE' && h.sizing === 'FILL' ? 'FIXED' : h.sizing
    applyAutoLayout(node, layout, pen, widthSizing, heightSizing, ctx)
  }

  const placement = penPlacement(pen, ctx)
  if (pen.type === 'group') build.groupIds.add(node.id)
  if (pen.type === 'group' || !isPlain(placement)) build.placements.set(node.id, placement)
  else build.placements.delete(node.id)

  node.fills = convertPaints(pen.fill, 'fills', ctx, node, build.images, build.shaders)
  applyStroke(node, strokeFields(pen), ctx, build.images, build.shaders)
  // A line layer has no inside or outside; its stroke is centred on it.
  if (node.type === 'LINE')
    node.strokes = node.strokes.map((paint) => ({ ...paint, align: 'CENTER' }))
  node.effects = normalizeEffects(convertEffects(pen.effect, ctx, build.shaders))
  applyCornerRadius(node, pen.cornerRadius, ctx)
  applyPadding(node, pen.padding, ctx)

  // Text without a width resizes to its content, which laying out the document measures.
  if (isTextLike) applyTextProps(node, pen, ctx, build.fonts)

  if (pen.type === 'icon') drawIconLayer(node, pen, build)
  if (pen.type === 'ellipse') node.arcData = ellipseArc(pen, ctx)
  if (pen.type === 'polygon') node.pointCount = Math.max(3, resolveNumber(pen.polygonCount, ctx, 3))

  if (flowLayout !== 'NONE') {
    if (w.sizing === 'FILL') Object.assign(node, fillSizingFields(flowLayout, 'HORIZONTAL'))
    if (h.sizing === 'FILL') Object.assign(node, fillSizingFields(flowLayout, 'VERTICAL'))
  }
  if (isPlaceholder(pen)) applyPlaceholderLook(node, pen)
  applyPenPluginData(node, pen)
  build.effective.set(node.id, pen)
}

/**
 * The fields an instance draws with: its component's, with the `ref` node's own replacing them one
 * by one, as pen.dev reads them. A theme on both merges axis by axis. A `ref` whose component is
 * missing, such as one from a library the host could not read, is a placeholder naming it.
 */
function instanceFields(ref: PenNode, component: PenNode | undefined): PenNode {
  const { ref: _ref, type: _type, descendants: _descendants, children: _children, ...own } = ref
  if (!component) return { ...own, type: 'frame', [UNRESOLVED_REF]: ref.ref ?? '' }
  const {
    id: _id,
    reusable: _reusable,
    ref: _componentRef,
    children: _componentChildren,
    descendants: _componentDescendants,
    ...inherited
  } = component
  const theme = component.theme || ref.theme ? { ...component.theme, ...ref.theme } : undefined
  return { ...inherited, ...own, theme, name: ref.name ?? component.name }
}

/**
 * Builds the layers inside a layer that is no instance: a `ref`'s copies of its component's, named
 * by the path to them, or the layer's own, then a placeholder's label and a slot.
 */
function createChildren(node: SceneNode, pen: PenNode, fields: PenNode, build: Build): void {
  const component = pen.type === 'ref' && pen.ref ? build.components.get(pen.ref) : undefined
  const children = pen.type === 'ref' ? (component?.children ?? []) : (pen.children ?? [])
  for (const child of children) {
    createSceneNode(
      pen.type === 'ref' ? { ...child, id: `${pen.id}/${child.id}` } : child,
      node.id,
      build
    )
  }
  const label = placeholderLabel(fields, node.id)
  if (label) createSceneNode(label, node.id, build)
  createPenSlot(node, fields, build)
}

/** Builds a layer and its children in the layer's theme, merged over its parent's. */
export function createSceneNode(pen: PenNode, parentId: string, build: Build): string {
  const component = pen.type === 'ref' && pen.ref ? build.components.get(pen.ref) : undefined
  // A component that is not a frame has no instances; its uses are plain copies.
  const instanceOf = pen.type === 'ref' && component?.type === 'frame' ? component : undefined
  const fields = pen.type === 'ref' ? instanceFields(pen, component) : pen
  const iconInstance = fields.type === 'icon' && insideComponent(build.graph, parentId)
  const leaveTheme = fields.theme ? build.ctx.enterTheme(fields.theme) : undefined
  try {
    const type =
      instanceOf || iconInstance
        ? 'INSTANCE'
        : sceneType(fields, build.ctx, build.onUnknownNodeType)
    // An ID a hand-edited file repeats gets a fresh one, so the layer does not replace the first
    // layer with it or become its own parent.
    const id = build.graph.getNode(pen.id) ? build.graph.entityIdMinter()() : pen.id
    const node =
      type === 'STICKY'
        ? createAnnotation({ ...fields, id }, parentId, build)
        : build.graph.createNode(type, parentId, { id })
    applyPenProperties(node, fields, build)
    if (instanceOf) {
      node.componentId = instanceOf.id
      build.instances.set(node.id, pen)
    } else {
      createChildren(node, pen, fields, build)
    }
    return node.id
  } finally {
    leaveTheme?.()
  }
}
