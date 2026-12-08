/* eslint-disable max-lines -- scene node contracts are kept together as the public graph type surface */

import type { ExportFormatId } from './export-format'
import type { CanvasGuide } from './guides'
import type { InstanceOverrideState } from './instances/overrides'
import type { Color, Matrix, Rect, Vector } from './primitives'
import type { ShaderUniformValue } from './shaders/schema'
import type { ShapeWithTextType } from './shape-with-text/kinds'

export interface SceneGraphEvents {
  'node:created': (node: SceneNode) => void
  'node:updated': (id: string, changes: Partial<SceneNode>) => void
  'node:previewUpdated': (id: string, changes: Partial<SceneNode>) => void
  'node:deleted': (id: string, parentId: string | null) => void
  'node:reparented': (nodeId: string, oldParentId: string | null, newParentId: string) => void
  'node:reordered': (
    nodeId: string,
    parentId: string,
    index: number,
    previousParentId: string | null
  ) => void
}

export type SceneGraphEventHandlers = Partial<{
  created: (node: SceneNode) => void
  updated: (id: string, changes: Partial<SceneNode>) => void
  previewUpdated: (id: string, changes: Partial<SceneNode>) => void
  deleted: (id: string, parentId: string | null) => void
  reparented: (nodeId: string, oldParentId: string | null, newParentId: string) => void
  reordered: (
    nodeId: string,
    parentId: string,
    index: number,
    previousParentId: string | null
  ) => void
}>

/** Hears about nodes as an edit adds and changes them, synchronously and before each change. */
export interface NodeChangeObserver {
  /** A node is about to change and is still as it was. */
  before: (node: SceneNode) => void
  /** A node was just added. */
  created: (node: SceneNode) => void
  /** Variables or collections are about to change and are still as they were. */
  beforeVariables?: () => void
  /** What changes from now until `resume` is someone else's; `waitOutsideEdit` calls this. */
  pause?: () => void
  /** The wait ended, and what changed meanwhile belongs outside the edit. */
  resume?: () => void
}

/**
 * A color profile: the one a document's colors are stored in, or the one they are shown or
 * exported in. Figma files are sRGB or Display P3.
 */
export type ColorProfile = 'srgb' | 'display-p3'

/** @deprecated use `ColorProfile` */
export type DocumentColorSpace = ColorProfile

/** What a document is for, as Figma keeps design files and FigJam boards apart. */
export type DocumentKind = 'design' | 'board'

export interface FigmaSourcePayload {
  rawSize: Vector | null
  rawTransform: Matrix | null
  rawNodeFields: Record<string, unknown>
  layout: FigmaLayoutMetadata | null
  symbolOverrides: unknown[]
  componentPropAssignments: unknown[]
  derivedSymbolData: unknown[]
  derivedSymbolDataLayoutVersion: number | null
  uniformScaleFactor: number | null
}

/**
 * An edge as its draw.io file wrote it: the style pairs and geometry the author set. A connector
 * read from a file keeps them so saving an unedited edge writes back what draw.io had, instead of
 * re-routing it.
 */
export interface DrawIOEdgeSource {
  /** The style's names and its pairs, in the order the file wrote them. */
  styleNames: string[]
  styleValues: Partial<Record<string, string>>
  /** The label's place along the edge, as the geometry's `x`. */
  labelX: number
  /** Bend points and free ends, in the edge's parent's axes. */
  points: Vector[]
  sourcePoint: Vector | null
  targetPoint: Vector | null
}

export interface SourceMetadata {
  format: 'fig' | null
  id: string | null
  orderKey: string | null
  editedFields: string[]
  fig: FigmaSourcePayload
  /** The edge cell a connector was read from, kept until the connector is edited. */
  drawio?: DrawIOEdgeSource | null
}

export type HandleMirroring = 'NONE' | 'ANGLE' | 'ANGLE_AND_LENGTH'
export type WindingRule = 'NONZERO' | 'EVENODD'

export interface VectorVertex {
  x: number
  y: number
  strokeCap?: string
  strokeJoin?: string
  cornerRadius?: number
  handleMirroring?: HandleMirroring
}

export interface VectorSegment {
  start: number
  end: number
  tangentStart: Vector
  tangentEnd: Vector
}

export interface VectorRegion {
  windingRule: WindingRule
  loops: number[][]
}

export interface VectorNetwork {
  vertices: VectorVertex[]
  segments: VectorSegment[]
  regions: VectorRegion[]
}

export interface GeometryPath {
  windingRule: WindingRule
  commandsBlob: Uint8Array
  /** Resolved paints for geometry using a format-specific style override. */
  fills?: Fill[]
  /** Shared fill style attached to this geometry region, when available. */
  fillStyleId?: string
}

export type NodeType =
  | 'CANVAS'
  | 'FRAME'
  | 'RECTANGLE'
  | 'ROUNDED_RECTANGLE'
  | 'ELLIPSE'
  | 'TEXT'
  | 'LINE'
  | 'STAR'
  | 'POLYGON'
  | 'VECTOR'
  | 'BOOLEAN_OPERATION'
  | 'GROUP'
  | 'SECTION'
  | 'COMPONENT'
  | 'COMPONENT_SET'
  | 'INSTANCE'
  | 'CONNECTOR'
  | 'SHAPE_WITH_TEXT'
  | 'STICKY'
  | 'SLICE'
  | 'SCRIPT'

export type FillType =
  | 'SOLID'
  | 'GRADIENT_LINEAR'
  | 'GRADIENT_RADIAL'
  | 'GRADIENT_ANGULAR'
  | 'GRADIENT_DIAMOND'
  | 'MESH'
  | 'IMAGE'
  | 'VIDEO'
  | 'PATTERN'
  | 'NOISE'
  | 'CUSTOM'
export type BlendMode =
  | 'NORMAL'
  | 'DARKEN'
  | 'MULTIPLY'
  | 'LINEAR_BURN'
  | 'COLOR_BURN'
  | 'LIGHTEN'
  | 'SCREEN'
  | 'LINEAR_DODGE'
  | 'COLOR_DODGE'
  | 'OVERLAY'
  | 'SOFT_LIGHT'
  | 'HARD_LIGHT'
  | 'DIFFERENCE'
  | 'EXCLUSION'
  | 'HUE'
  | 'SATURATION'
  | 'COLOR'
  | 'LUMINOSITY'
  | 'PASS_THROUGH'
export type ImageScaleMode = 'FILL' | 'FIT' | 'CROP' | 'TILE'
export type NoiseType = 'MULTITONE' | 'MONOTONE' | 'DUOTONE'
export type PatternTileType = 'RECTANGULAR' | 'HORIZONTAL_HEXAGONAL' | 'VERTICAL_HEXAGONAL'
export type PatternAlignment = 'START' | 'CENTER' | 'END'

export interface GradientStop {
  color: Color
  position: number
}

/**
 * One control point of a `MESH` fill: its color, and where it sits in the layer's unit square.
 * A mesh holds `(rows + 1) * (columns + 1)` points in row-major order: corners and edge points
 * first, so a 1x1 mesh is the four corners. Positions outside 0..1 are allowed; the renderer
 * clamps them to the layer.
 */
export interface MeshGradientPoint {
  position: Vector
  color: Color
}

export type GradientTransform = Matrix

/** Figma's adjustments of an image paint, each from -1 to 1; 0 leaves the image as it is. */
export interface ImageFilters {
  exposure?: number
  contrast?: number
  saturation?: number
  temperature?: number
  tint?: number
  highlights?: number
  shadows?: number
}

export interface Fill {
  type: FillType
  color: Color
  opacity: number
  visible: boolean
  blendMode?: BlendMode
  gradientStops?: GradientStop[]
  gradientTransform?: GradientTransform
  /** A `MESH` fill's grid: columns and rows of cells, with one more point than cells each way. */
  meshColumns?: number
  meshRows?: number
  meshPoints?: MeshGradientPoint[]
  imageHash?: string
  imageScaleMode?: ImageScaleMode
  /** A crop's image-space window; Fill, Fit and Tile ignore it. */
  imageTransform?: GradientTransform
  /** Clockwise turn of a Fill, Fit or Tile image, in multiples of 90°; a crop holds its own. */
  imageRotation?: number
  /** An image's adjustments, in Figma's plugin API units. */
  filters?: ImageFilters
  sourceNodeId?: string
  scale?: number
  spacing?: number
  patternSpacing?: Vector
  patternTileType?: PatternTileType
  verticalAlignment?: PatternAlignment
  horizontalAlignment?: PatternAlignment
  noiseType?: NoiseType
  density?: number
  noiseSize?: Vector
  customEffectId?: string
}

export type StrokeCap =
  | 'NONE'
  | 'ROUND'
  | 'SQUARE'
  | 'ARROW_LINES'
  | 'ARROW_EQUILATERAL'
  | 'TRIANGLE_FILLED'
  | 'DIAMOND_FILLED'
  | 'CIRCLE_FILLED'
export type StrokeJoin = 'MITER' | 'BEVEL' | 'ROUND'
export type SharedStyleType = 'FILL' | 'TEXT' | 'EFFECT' | 'GRID'
export type SharedStyleKind = 'fill' | 'stroke' | 'text' | 'effect' | 'grid'
export type MaskType = 'ALPHA' | 'VECTOR' | 'LUMINANCE'
export type BooleanOperation = 'UNION' | 'SUBTRACT' | 'INTERSECT' | 'EXCLUDE'

export interface LayoutGrid {
  visible?: boolean
  color?: Color
  /** `STRIPES` is the archive's name for columns or rows, along `axis`. */
  pattern?: 'COLUMNS' | 'ROWS' | 'GRID' | 'STRIPES'
  axis?: 'X' | 'Y'
  type?: 'MIN' | 'CENTER' | 'MAX' | 'STRETCH'
  alignment?: 'MIN' | 'CENTER' | 'MAX' | 'STRETCH'
  numSections?: number
  /** Figma's plugin API reports an Auto count as `null` and accepts `Infinity` for it. */
  count?: number | null
  offset?: number
  sectionSize?: number
  gutterSize?: number
}

export interface SharedStyle {
  id: string
  nodeId: string
  name: string
  type: SharedStyleType
}

/** A stroke is a paint with the geometry that decides where it is drawn. */
export interface Stroke extends Fill {
  weight: number
  align: 'INSIDE' | 'CENTER' | 'OUTSIDE'
  cap?: StrokeCap
  join?: StrokeJoin
  dashPattern?: number[]
}

export type Effect = ShadowEffect | ShaderEffect | NoiseEffect | TextureEffect

export interface ShadowEffect {
  type: 'DROP_SHADOW' | 'INNER_SHADOW' | 'LAYER_BLUR' | 'BACKGROUND_BLUR' | 'FOREGROUND_BLUR'
  color: Color
  offset: Vector
  radius: number
  spread: number
  visible: boolean
  blendMode?: BlendMode
  showShadowBehindNode?: boolean
}

/**
 * A Noise effect's grain, in Figma's plugin terms: `MONOTONE` grains in the effect's colour,
 * `DUOTONE` in it and `secondaryColor`, `MULTITONE` in many colours at `opacity`. `noiseSize` is a
 * grain's size in px, which Figma keeps within 0 to 100, and `density` how much of the layer the
 * grains cover, 0 to 1. `seed` picks the pattern; Figma's plugin API neither shows nor sets it.
 */
export interface NoiseEffectParams {
  noiseType: NoiseType
  noiseSize: Vector
  density: number
  secondaryColor?: Color
  opacity?: number
  seed?: number
}

/**
 * A Texture effect's grain, which roughens the layer's edges: `noiseSize` is the grain's size in
 * px, within 0 to 100 as Figma keeps it, and `clipToShape` keeps the roughened layer inside its
 * own outline. The effect's `radius` is how far the grain moves the edges. `.fig` files name the
 * effect `GRAIN`.
 */
export interface TextureEffectParams {
  noiseSize: Vector
  clipToShape: boolean
  seed?: number
}

export interface NoiseEffect {
  type: 'NOISE'
  color: Color
  visible: boolean
  blendMode?: BlendMode
  noise: NoiseEffectParams
}

export interface TextureEffect {
  type: 'TEXTURE'
  color: Color
  radius: number
  visible: boolean
  blendMode?: BlendMode
  texture: TextureEffectParams
}

/** A layer post-processed by shader code the user wrote; the layer is the `pencil:object` sample. */
export interface ShaderEffect {
  type: 'SHADER'
  source: string
  uniforms?: Record<string, ShaderUniformValue>
  uniformBindings?: Record<string, string>
  visible: boolean
  blendMode?: BlendMode
}

export type ConstraintType = 'MIN' | 'CENTER' | 'MAX' | 'STRETCH' | 'SCALE'
export type TextAutoResize = 'NONE' | 'HEIGHT' | 'WIDTH_AND_HEIGHT' | 'TRUNCATE'

/** Where a connector end attaches to a layer: a side, the side Figma picks, or a fixed point. */
export type ConnectorMagnet =
  | 'NONE'
  | 'AUTO'
  | 'AUTO_HORIZONTAL'
  | 'TOP'
  | 'RIGHT'
  | 'BOTTOM'
  | 'LEFT'
  | 'CENTER'
  | 'EDGE'
  | 'ABSOLUTE'

/**
 * One end of a connector. Bound to a layer, it follows the layer by `magnet`, or by `position`
 * in the layer's own axes when the magnet is `NONE`. Free, `nodeId` is null and `position` is in
 * the connector's parent's axes.
 */
export interface ConnectorEndpoint {
  nodeId: string | null
  magnet: ConnectorMagnet
  position: Vector
}

export type ConnectorLineType = 'ELBOWED' | 'STRAIGHT' | 'CURVED'

/**
 * A segment of an elbow connector that was dragged into place: the line it runs along, through
 * `position`, in the connector's own axes. `position` lies midway along the segment as last drawn.
 */
export interface ConnectorControlPoint {
  position: Vector
  direction: 'HORIZONTAL' | 'VERTICAL'
}

/**
 * Where a connector's label was dragged along its line: `offset` of the way from the middle of
 * the line towards one end, by length, on the line or to one side of it. `ABOVE` is the side to
 * the left of the line's direction.
 */
export interface ConnectorLabelPosition {
  section: 'MIDDLE_TO_START' | 'MIDDLE_TO_END'
  offset: number
  offAxis: 'NONE' | 'ABOVE' | 'BELOW'
}
export type TextAlignVertical = 'TOP' | 'CENTER' | 'BOTTOM'
export type TextCase = 'ORIGINAL' | 'UPPER' | 'LOWER' | 'TITLE'
export type TextDecoration = 'NONE' | 'UNDERLINE' | 'STRIKETHROUGH'
export type TextDecorationStyle = 'SOLID' | 'DOTTED' | 'WAVY'
export type LeadingTrim = 'NONE' | 'CAP_HEIGHT'
export type TextDirection = 'AUTO' | 'LTR' | 'RTL'
export type LayoutDirection = 'AUTO' | 'LTR' | 'RTL'
/** Whether a paragraph is an item of a numbered list, a bulleted list, or no list. */
export type TextListType = 'NONE' | 'ORDERED' | 'UNORDERED'

/** How one paragraph of a text node (a line ending at a newline) sits in a list. */
/** Spacing a text sets for all its paragraphs and a paragraph can set for itself. */
export type TextParagraphSpacingField = 'listSpacing' | 'paragraphSpacing' | 'paragraphIndent'

export interface TextParagraphStyle {
  listType: TextListType
  /** Nesting level: 1–5 for list items; kept but not drawn for plain paragraphs. */
  indentation: number
  /** This paragraph's own spacing, in place of the text's; absent ones follow the text. */
  listSpacing?: number
  paragraphSpacing?: number
  paragraphIndent?: number
}

export interface FontVariation {
  axis: string
  value: number
}

export interface FontFeature {
  tag: string
  enabled: boolean
}

/** Where a stretch of text links to, as Figma's `HyperlinkTarget`: a URL, or a node by its ID. */
export interface HyperlinkTarget {
  type: 'URL' | 'NODE'
  value: string
}

/** The text fields a range of characters can bind to a variable, as Figma lists them. */
export const TEXT_BINDABLE_FIELDS = [
  'fontFamily',
  'fontSize',
  'fontStyle',
  'fontWeight',
  'letterSpacing',
  'lineHeight',
  'paragraphSpacing',
  'paragraphIndent'
] as const

export type TextBindableField = (typeof TEXT_BINDABLE_FIELDS)[number]

/** Variable IDs bound to text fields, by field. */
export type TextBoundVariables = Partial<Record<TextBindableField, string>>

/**
 * A line height or letter spacing as Figma keeps it: pixels, or a percent of the font size that
 * follows the size when it changes.
 */
export interface TextLength {
  value: number
  unit: 'PIXELS' | 'PERCENT'
}

export interface CharacterStyleOverride {
  fontWeight?: number
  italic?: boolean
  /** The characters' face by its font's own name for it; `null` is the face their weight picks. */
  fontStyle?: string | null
  textDecoration?: TextDecoration
  textDecorationStyle?: TextDecorationStyle
  textDecorationThickness?: number | null
  textDecorationFills?: Fill[]
  textDecorationSkipInk?: boolean
  textUnderlineOffset?: number | null
  fontSize?: number
  fontFamily?: string
  letterSpacing?: TextLength
  /** `null` is automatic, from the font. */
  lineHeight?: TextLength | null
  fills?: Fill[]
  fontVariations?: FontVariation[]
  /** Whether the characters' optical size follows their font size, in place of the text's own. */
  opticalSizeFromFontSize?: boolean
  fontFeatures?: FontFeature[]
  textLanguage?: string | null
  textCase?: TextCase
  /** A link over the characters; `null`, like leaving it out, links nowhere. */
  hyperlink?: HyperlinkTarget | null
  /** The text style the characters use in place of the text's own; `null` uses none. */
  textStyleId?: string | null
  /** The fill style the characters use in place of the text's own; `null` uses none. */
  fillStyleId?: string | null
  /** The characters' text field bindings, in place of the text's own. */
  boundVariables?: TextBoundVariables
  /**
   * The scale each number the characters bind resolves with, as a rescale left it; a field without
   * one uses the layer's `variableBindingScales`, as runs did before they kept their own.
   */
  variableBindingScales?: Partial<Record<TextBindableField, number>>
}

export interface StyleRun {
  start: number
  length: number
  style: CharacterStyleOverride
}

export interface ArcData {
  startingAngle: number
  endingAngle: number
  innerRadius: number
}

export type LayoutMode = 'NONE' | 'HORIZONTAL' | 'VERTICAL' | 'GRID'
/** A node's sizing along one axis; fill is stored on the child, see `layoutSizing`. */
export type LayoutSizing = 'FIXED' | 'HUG' | 'FILL'
/** Whether an auto-layout frame keeps its size or hugs its children along one of its axes. */
export type AxisSizingMode = 'FIXED' | 'HUG'

export type GridTrackSizing = 'FIXED' | 'FR' | 'AUTO'

/** Where a grid child sits inside its cell, as Figma's `GridChildAlign` names it. */
export type GridChildAlign = 'AUTO' | 'MIN' | 'CENTER' | 'MAX'

export interface GridTrack {
  sizing: GridTrackSizing
  value: number
}

export interface GridPosition {
  column: number
  row: number
  columnSpan: number
  rowSpan: number
}
/**
 * Primary axis alignment of an auto layout's children. `SPACE_AROUND` is Pairdraw's own:
 * Figma has no such mode, so `.fig` files keep it as plugin data over Figma's space between.
 */
export type LayoutAlign = 'MIN' | 'CENTER' | 'MAX' | 'SPACE_BETWEEN' | 'SPACE_AROUND'
export type LayoutCounterAlign = 'MIN' | 'CENTER' | 'MAX' | 'STRETCH' | 'BASELINE'
export type LayoutAlignSelf = 'AUTO' | 'MIN' | 'CENTER' | 'MAX' | 'STRETCH' | 'BASELINE'
export type LayoutWrap = 'NO_WRAP' | 'WRAP'

export interface PluginDataEntry {
  pluginId: string
  key: string
  value: string
}

export interface ExportSetting {
  scale: number
  format: ExportFormatId
  /** JPG and WEBP quality from 1 to 100; absent means the encoder's default. */
  quality?: number
}

export interface PluginRelaunchDataEntry {
  pluginId: string
  command: string
  message: string
  isDeleted: boolean
}

/**
 * One derived glyph outline for display (path text / missing-font fidelity).
 * Figma import is one producer; Pairdraw editing and reflow can regenerate it.
 * commandsBlob is in font units; paint multiplies by fontSize (and scaleX/Y).
 */
export interface TextPathData {
  network: VectorNetwork
  normalizedSize: Vector
  /** Where on the start segment the text starts, from 0 at its start to 1 at its end. */
  tValue: number
  forward: boolean
  /** The segment the text starts on, which Figma marks in the network blob; 0 when unmarked. */
  startSegment?: number
}

export interface DerivedTextGlyph {
  /** UTF-16 source-text cluster start, when supplied by the shaping source. */
  firstCharacter?: number
  commandsBlob: Uint8Array
  x: number
  y: number
  fontSize: number
  /** Figma Glyph.rotation — radians, not degrees. Zero for axis-aligned text. */
  rotation?: number
  /**
   * Horizontal advance in pixels at `fontSize`, before `scaleX`, when the shaping source gave
   * one; where the glyph ends, so decorations stop at the text rather than the layer's edge.
   */
  advance?: number
  /**
   * Accumulated non-uniform resize scale (default 1). Paint order is
   * translate → scale(scaleX,Y) → rotate → scale(fontSize,-fontSize) so
   * anisotropic stretch matches scaleGeometryPaths(strokeGeometry).
   * Do not fold this into fontSize or rotated letters desync from outlines.
   */
  scaleX?: number
  scaleY?: number
  /**
   * The code points of the emoji this glyph stands for, sequence and all. Its outline is only a
   * placeholder square a 1 em wide; the emoji's image is drawn there instead, as Figma does.
   */
  emojiCodePoints?: number[]
  /** The image set Figma draws the emoji from, when the file names one other than Apple's. */
  emojiImageSet?: 'NOTO'
}

export interface SymbolLink {
  uri: string
  displayName?: string
  displayText?: string
}

export interface VariantPropSpec {
  propDefId: string
  value: string
}

export type FigmaLayoutMetadata = Partial<
  Record<
    | 'stackMode'
    | 'stackCounterAlign'
    | 'stackJustify'
    | 'stackCounterAlignItems'
    | 'stackPrimaryAlignItems'
    | 'stackPrimarySizing'
    | 'stackCounterSizing'
    | 'stackWrap'
    | 'stackPositioning'
    | 'stackChildAlignSelf',
    string
  > &
    Record<
      | 'stackSpacing'
      | 'stackPadding'
      | 'stackPaddingRight'
      | 'stackPaddingBottom'
      | 'stackVerticalPadding'
      | 'stackHorizontalPadding'
      | 'stackChildPrimaryGrow'
      | 'stackCounterSpacing',
      number
    > &
    Record<'bordersTakeSpace' | 'stackReverseZIndex', boolean>
>

export interface LibraryAssetIdentity {
  libraryId: string
  assetKey: string
  revisionId: string
}

export interface LibraryAssetSource {
  identity: LibraryAssetIdentity
  sourceNodeId: string | null
  readOnly: boolean
}

export interface EnabledLibraryBinding {
  libraryId: string
  revisionId: string
  enabled: boolean
}

/** The library a document publishes as. */
export interface SourceLibraryPublication {
  libraryId: string
  revisionId: string
  name: string
  catalogSource?: string
}

/** A reply in a canvas comment thread. */
export interface CommentReply {
  id: string
  author: string
  /** The author's collaboration color when they wrote it, for their avatar. */
  authorColor?: Color
  /** Markdown: bold, italic, strikethrough, links and lists. */
  text: string
  createdAt: string
  deleted?: boolean
}

/** A stroke drawn over the commented area in Comment mode, kept with its thread. */
export interface CommentRegion {
  /** Stroke points, in canvas units relative to the thread's pin anchor. */
  points: [number, number][]
  /** Stroke width in canvas units. */
  width: number
  /** Bounds of the stroke including its width, relative to the same anchor. */
  bounds: { minX: number; minY: number; maxX: number; maxY: number }
}

/** A canvas comment thread, kept in the document's root plugin data. */
export interface CommentThread {
  id: string
  pageId: string
  /** Page name when the pin was placed, for readers of the raw data. */
  pageName?: string
  /** Top-level layer under the pin; the pin follows it when it moves. */
  nodeId?: string | null
  nodeName?: string | null
  /** Offset from the layer's top-left corner, in canvas units. */
  offsetX?: number
  offsetY?: number
  /** Canvas position when the pin was last saved; used when the layer is gone. */
  x: number
  y: number
  author: string
  /** The author's collaboration color when they wrote it, for their avatar. */
  authorColor?: Color
  /** Markdown: bold, italic, strikethrough, links and lists. */
  text: string
  createdAt: string
  /** Bumped on every change. */
  updatedAt: string
  resolved: boolean
  resolvedAt?: string | null
  /** Deleted threads stay as tombstones so a stale copy cannot bring them back. */
  deleted?: boolean
  /** The area the person circled, when the thread was drawn rather than pinned. */
  region?: CommentRegion | null
  replies: CommentReply[]
}

/**
 * How a prototype reaction starts, as `.fig` keeps `PrototypeEvent.interactionType`: a click, the
 * pointer held over the layer (`ON_HOVER`, While hovering) or pressed on it (`ON_PRESS`, While
 * pressing), which undo themselves when it leaves or lifts, the pointer entering or leaving it,
 * or a delay.
 */
export type PrototypeTriggerType =
  | 'ON_CLICK'
  | 'ON_HOVER'
  | 'ON_PRESS'
  | 'MOUSE_ENTER'
  | 'MOUSE_LEAVE'
  | 'AFTER_TIMEOUT'

/** What a reaction does, as `.fig` keeps `ConnectionType` on `PrototypeAction`. */
export type PrototypeActionType =
  | 'NODE'
  | 'BACK'
  | 'CLOSE'
  | 'SET_VARIABLE'
  | 'SET_VARIABLE_MODE'
  | 'CONDITIONAL'

/** The operations a prototype expression combines values with, Figma's `ExpressionFunction`. */
export type PrototypeExpressionFunction =
  | 'ADDITION'
  | 'SUBTRACTION'
  | 'MULTIPLY'
  | 'DIVIDE'
  | 'EQUALS'
  | 'NOT_EQUAL'
  | 'LESS_THAN'
  | 'LESS_THAN_OR_EQUAL'
  | 'GREATER_THAN'
  | 'GREATER_THAN_OR_EQUAL'
  | 'AND'
  | 'OR'
  | 'NOT'
  | 'STRINGIFY'
  | 'TERNARY'
  | 'NEGATE'
  | 'IS_TRUTHY'
  | 'RESOLVE_VARIANT'
  | 'VAR_MODE_LOOKUP'
  | 'KEYFRAME'
  | 'COMPOSE_COLOR'

/** A value a Set variable action writes or a condition compares, as Figma's `VariableData` keeps it. */
export type PrototypeVariableValue =
  | { kind: 'boolean'; value: boolean }
  | { kind: 'number'; value: number }
  | { kind: 'string'; value: string }
  | { kind: 'color'; value: Color }
  | { kind: 'alias'; variableId: string }
  | {
      kind: 'expression'
      /** An unknown function keeps its raw name so the writer preserves it and the evaluator refuses. */
      fn: string
      args: PrototypeVariableValue[]
    }

/**
 * What a node action does with its node, as `NavigationType`: move to a frame, open it over the
 * screen, show another variant of the instance's set (Figma's Change to, `SWAP_STATE` in `.fig`),
 * or scroll the layer into view.
 */
export type PrototypeNavigationType = 'NAVIGATE' | 'OVERLAY' | 'CHANGE_TO' | 'SCROLL_TO'

/** Which way a frame's content scrolls in play, as Figma's `overflowDirection`. */
export type OverflowDirection = 'NONE' | 'HORIZONTAL' | 'VERTICAL' | 'BOTH'

/**
 * How a layer moves when its parent frame scrolls in play: with the content, fixed in the frame,
 * or scrolled until it reaches the frame's top/left edge and then stuck there.
 */
export type ScrollBehavior = 'SCROLLS' | 'FIXED' | 'STICKY_SCROLLS'

/**
 * How a reaction animates between frames, as `TransitionType` keeps them: a cut, a crossfade, or
 * Smart animate, which moves the layers two frames share by name and fades the rest.
 */
export type PrototypeTransitionType = 'INSTANT' | 'DISSOLVE' | 'SMART_ANIMATE'

/** How a transition eases, by the names Figma's plugin API gives its presets. */
export type PrototypeEasingType =
  | 'LINEAR'
  | 'EASE_IN'
  | 'EASE_OUT'
  | 'EASE_IN_AND_OUT'
  | 'EASE_IN_BACK'
  | 'EASE_OUT_BACK'
  | 'EASE_IN_AND_OUT_BACK'
  | 'CUSTOM_CUBIC_BEZIER'
  | 'GENTLE'
  | 'QUICK'
  | 'BOUNCY'
  | 'SLOW'
  | 'CUSTOM_SPRING'

/** A cubic-bezier easing's handles, from (0,0) to (1,1). */
export interface PrototypeCubicBezier {
  x1: number
  y1: number
  x2: number
  y2: number
}

/** A spring's physical parameters, as Figma's plugin API names them. */
export interface PrototypeSpring {
  mass: number
  stiffness: number
  damping: number
  /** The starting velocity, in the same units as the animated value. */
  initialVelocity: number
}

/** Where an overlay sits over the screen, as `OverlayPositionType`. */
export type PrototypeOverlayPositionType =
  | 'CENTER'
  | 'TOP_LEFT'
  | 'TOP_CENTER'
  | 'TOP_RIGHT'
  | 'BOTTOM_LEFT'
  | 'BOTTOM_CENTER'
  | 'BOTTOM_RIGHT'

/** How a reaction animates, how long it takes in seconds, and how it eases. */
export interface PrototypeTransition {
  type: PrototypeTransitionType
  duration: number
  /** Absent eases as Figma's default does, `DEFAULT_PROTOTYPE_EASING`. */
  easing?: PrototypeEasingType
  /** The handles a `CUSTOM_CUBIC_BEZIER` transition plays with. */
  easingCurve?: PrototypeCubicBezier
  /** The parameters a `CUSTOM_SPRING` transition plays with. */
  easingSpring?: PrototypeSpring
}

/** A reaction's move to another frame, the overlay it opens, the variant or layer it shows. */
export interface PrototypeNodeAction {
  type: 'NODE'
  /**
   * The frame the action shows, the variant a Change to shows, or the layer a Scroll to brings
   * into view; `null` keeps the connection when its target is gone.
   */
  nodeId: string | null
  navigation: PrototypeNavigationType
  transition: PrototypeTransition
  /** Where an OVERLAY sits over the screen; NAVIGATE keeps CENTER. */
  overlayPosition: PrototypeOverlayPositionType
}

/** Goes back to the frame the play came from. */
export interface PrototypeBackAction {
  type: 'BACK'
}

/** Closes the overlay the play is showing. */
export interface PrototypeCloseAction {
  type: 'CLOSE'
}

/** Writes a variable for the rest of the play session. */
export interface PrototypeSetVariableAction {
  type: 'SET_VARIABLE'
  variableId: string | null
  value: PrototypeVariableValue
}

/** Switches a collection's mode on the frame the reaction runs from, for the play session. */
export interface PrototypeSetVariableModeAction {
  type: 'SET_VARIABLE_MODE'
  collectionId: string | null
  modeId: string | null
}

/** One branch of a Conditional action; the last branch has no condition and is the else. */
export interface PrototypeConditionalBlock {
  condition?: PrototypeVariableValue
  actions: PrototypeAction[]
}

/** Runs the first branch whose condition is true. */
export interface PrototypeConditionalAction {
  type: 'CONDITIONAL'
  blocks: PrototypeConditionalBlock[]
}

export type PrototypeAction =
  | PrototypeNodeAction
  | PrototypeBackAction
  | PrototypeCloseAction
  | PrototypeSetVariableAction
  | PrototypeSetVariableModeAction
  | PrototypeConditionalAction

/** What starts a reaction, and after how long an AFTER_TIMEOUT or mouse enter or leave does. */
export interface PrototypeTrigger {
  type: PrototypeTriggerType
  /** AFTER_TIMEOUT, MOUSE_ENTER and MOUSE_LEAVE: the seconds before the reaction runs. */
  delay: number
}

/**
 * One prototype connection on a layer: what starts it and what it does, as `.fig` keeps a
 * `PrototypeInteraction` on the layer's `prototypeInteractions`.
 */
export interface PrototypeReaction {
  id: string
  trigger: PrototypeTrigger
  actions: PrototypeAction[]
}

/** A property an annotation pins to the layer, in Figma's own names. */
export type AnnotationPropertyName =
  | 'fills'
  | 'strokes'
  | 'effects'
  | 'width'
  | 'height'
  | 'minWidth'
  | 'minHeight'
  | 'maxWidth'
  | 'maxHeight'
  | 'strokeWeight'
  | 'cornerRadius'
  | 'textStyleId'
  | 'textAlignHorizontal'
  | 'fontFamily'
  | 'fontStyle'
  | 'fontSize'
  | 'fontWeight'
  | 'lineHeight'
  | 'letterSpacing'
  | 'itemSpacing'
  | 'padding'
  | 'layoutMode'
  | 'alignItems'
  | 'opacity'
  | 'mainComponent'
  | 'gridRowGap'
  | 'gridColumnGap'
  | 'gridRowCount'
  | 'gridColumnCount'
  | 'gridRowAnchorIndex'
  | 'gridColumnAnchorIndex'
  | 'gridRowSpan'
  | 'gridColumnSpan'

/** The edge of a layer a measurement starts from. */
export type AnnotationMeasurementSide = 'TOP' | 'BOTTOM' | 'LEFT' | 'RIGHT'

/** A Dev Mode note pinned to a layer; `labelMarkdown` is the rich form, `label` its text. */
export interface Annotation {
  label: string
  labelMarkdown: string
  properties: AnnotationPropertyName[]
  categoryId: string | null
}

/** A Dev Mode distance between two layers, from `fromNodeId`'s `fromNodeSide`. */
export interface AnnotationMeasurement {
  id: string
  fromNodeId: string
  toNodeId: string
  fromNodeSide: AnnotationMeasurementSide
  /** Whether the end is drawn on the matching side of `toNodeId`. */
  toSameSide: boolean
  /** INNER offset, relative to the gap (0–1). */
  innerOffsetRelative: number
  /** OUTER offset, a fixed distance in pixels. */
  outerOffsetFixed: number
  freeText: string
}

/** Figma's annotation category colours, as the plugin API names them. */
export type AnnotationCategoryColor =
  | 'yellow'
  | 'orange'
  | 'red'
  | 'pink'
  | 'violet'
  | 'blue'
  | 'teal'
  | 'green'

/** A document-level annotation category, preset (by Figma) or custom. */
export interface AnnotationCategory {
  id: string
  label: string
  color: AnnotationCategoryColor
  isPreset: boolean
  customColor: Color | null
}

export interface SceneNode {
  id: string
  type: NodeType
  name: string
  parentId: string | null
  childIds: string[]

  x: number
  y: number
  width: number
  height: number
  rotation: number
  source: SourceMetadata
  /** Materialized layout hint imported or generated outside the live Yoga layout pass. */
  derivedLayout: Partial<Rect> | null

  fills: Fill[]
  strokes: Stroke[]
  effects: Effect[]
  layoutGrids: LayoutGrid[]
  guides: CanvasGuide[]
  fillStyleId: string | null
  strokeStyleId: string | null
  textStyleId: string | null
  effectStyleId: string | null
  gridStyleId: string | null
  sharedStyleType: SharedStyleType | null
  opacity: number

  cornerRadius: number
  topLeftRadius: number
  topRightRadius: number
  bottomRightRadius: number
  bottomLeftRadius: number
  independentCorners: boolean
  cornerSmoothing: number

  visible: boolean
  locked: boolean
  clipsContent: boolean
  /** Which way the frame's content scrolls in play; a nested frame scrolls only while it clips. */
  overflowDirection: OverflowDirection
  /** How this layer moves while its parent frame scrolls in play. */
  scrollBehavior: ScrollBehavior

  blendMode: BlendMode

  text: string
  fontSize: number
  fontFamily: string
  fontWeight: number
  italic: boolean
  /**
   * The face by the name its font gives it ("Semi Bold", "Book", "Condensed Bold"), which Figma
   * finds a font's face by; `null` is the face the weight and slant pick in the family.
   */
  fontStyle: string | null
  textAlignHorizontal: 'LEFT' | 'CENTER' | 'RIGHT' | 'JUSTIFIED'
  textDirection: TextDirection
  textLanguage: string | null
  textAlignVertical: TextAlignVertical
  textAutoResize: TextAutoResize
  textCase: TextCase
  textDecoration: TextDecoration
  textDecorationStyle: TextDecorationStyle
  textDecorationThickness: number | null
  textDecorationFills: Fill[]
  textDecorationSkipInk: boolean
  textUnderlineOffset: number | null
  leadingTrim: LeadingTrim
  /** `null` is automatic, from the font. */
  lineHeight: TextLength | null
  letterSpacing: TextLength
  maxLines: number | null
  /**
   * One entry per paragraph of `text`, in order. Missing entries are plain paragraphs, so text
   * without lists keeps this empty.
   */
  textParagraphs: TextParagraphStyle[]
  /** Space after a list item followed by another; a paragraph's own value comes first. */
  listSpacing: number
  /** Space after a paragraph other than between two list items. */
  paragraphSpacing: number
  /** Indent of the first line of each plain paragraph. */
  paragraphIndent: number
  /** Whether list markers hang outside the text box instead of indenting the items. */
  hangingList: boolean

  styleRuns: StyleRun[]
  fontVariations: FontVariation[]
  /**
   * Whether a variable font's optical size follows the font size, as Figma's "Set optical size
   * automatically" does by default; when it does not, the `opsz` in `fontVariations` applies.
   */
  opticalSizeFromFontSize: boolean
  fontFeatures: FontFeature[]

  horizontalConstraint: ConstraintType
  verticalConstraint: ConstraintType

  layoutMode: LayoutMode
  layoutDirection: LayoutDirection
  layoutWrap: LayoutWrap
  primaryAxisAlign: LayoutAlign
  counterAxisAlign: LayoutCounterAlign
  primaryAxisSizing: AxisSizingMode
  counterAxisSizing: AxisSizingMode
  itemSpacing: number
  counterAxisSpacing: number
  paddingTop: number
  paddingRight: number
  paddingBottom: number
  paddingLeft: number

  layoutPositioning: 'AUTO' | 'ABSOLUTE'
  layoutGrow: number
  layoutAlignSelf: LayoutAlignSelf

  vectorNetwork: VectorNetwork | null
  handleMirroring: HandleMirroring
  booleanOperation: BooleanOperation | undefined
  fillGeometry: GeometryPath[]
  strokeGeometry: GeometryPath[]

  arcData: ArcData | null

  strokeCap: StrokeCap
  strokeJoin: StrokeJoin
  dashPattern: number[]

  borderTopWeight: number
  borderRightWeight: number
  borderBottomWeight: number
  borderLeftWeight: number
  independentStrokeWeights: boolean

  /**
   * The weight and alignment a node keeps for its strokes, as Figma keeps them on the node: they
   * last while it has no strokes, and a stroke added to it takes them. Each stroke still carries
   * its own `weight` and `align`, which win while the node has strokes.
   */
  strokeWeight: number
  strokeAlign: Stroke['align']

  strokeMiterLimit: number

  minWidth: number | null
  maxWidth: number | null
  minHeight: number | null
  maxHeight: number | null
  /**
   * The size whose proportions the layer keeps, as Figma stores it: the width and height it had
   * when the ratio was locked, not a reduced ratio. Null leaves the proportions free.
   */
  targetAspectRatio: Vector | null

  /** A connector's ends and the line between them; null on other layers. */
  connectorStart: ConnectorEndpoint | null
  connectorEnd: ConnectorEndpoint | null
  connectorLineType: ConnectorLineType
  connectorStartCap: StrokeCap
  connectorEndCap: StrokeCap
  /**
   * An elbow connector's segments between its first and last, in order, once one was dragged;
   * empty while it routes itself. Kept, unused, while the line is straight or curved.
   */
  connectorControlPoints: ConnectorControlPoint[]
  /**
   * A curved connector's two cubic control points, in the connector's own axes, once its curve
   * was dragged; null while it curves by itself. Kept, unused, while the line is not curved.
   */
  connectorCurveHandles: [Vector, Vector] | null
  /** Where a connector's label was dragged to; null while it sits midway along the line. */
  connectorLabelPosition: ConnectorLabelPosition | null

  isMask: boolean
  maskType: MaskType
  maskIsOutline: boolean

  gridTemplateColumns: GridTrack[]
  gridTemplateRows: GridTrack[]
  gridColumnGap: number
  gridRowGap: number
  gridPosition: GridPosition | null
  /** Horizontal alignment inside the cell; `AUTO` leaves it to the layer's size. */
  gridChildHorizontalAlign: GridChildAlign
  /** Vertical alignment inside the cell; `AUTO` leaves it to the layer's size. */
  gridChildVerticalAlign: GridChildAlign

  counterAxisAlignContent: 'AUTO' | 'SPACE_BETWEEN'
  itemReverseZIndex: boolean
  strokesIncludedInLayout: boolean

  expanded: boolean
  textTruncation: 'DISABLED' | 'ENDING'
  autoRename: boolean

  pointCount: number
  starInnerRadius: number
  /** The FigJam kind a SHAPE_WITH_TEXT draws; its label is the node's own text. */
  shapeWithTextType: ShapeWithTextType
  /** The height a shape with text was given; it grows past it to fit its label. 0 is unset. */
  shapeUserHeight: number
  /**
   * Whether a shape with text keeps its height and cuts its label off with "…" instead of growing,
   * as FigJam does once the shape's height was set.
   */
  shapeTruncates: boolean

  componentId: string | null
  instanceOverrides: InstanceOverrideState
  componentPropertyDefinitions: ComponentPropertyDefinition[]
  componentPropertyReferences: ComponentPropertyReference[]
  componentPropertyAssignments: Record<string, string>
  componentPropertyValues: Record<string, string>
  componentKey: string | null
  sourceLibraryKey: string | null
  publishId: string | null
  overrideKey: string | null
  sharedSymbolVersion: string | null
  publishedVersion: string | null
  librarySource: LibraryAssetSource | null
  isPublishable: boolean
  isSymbolPublishable: boolean
  /**
   * On an instance inside a component: its properties show on instances of that component,
   * as Figma's `isExposedInstance`.
   */
  isExposedInstance: boolean
  symbolDescription: string
  symbolLinks: SymbolLink[]
  /** Dev Mode notes on the layer. */
  annotations: Annotation[]
  /** Dev Mode distances that start at this layer. */
  measurements: AnnotationMeasurement[]
  variantPropSpecs: VariantPropSpec[]

  boundVariables: Record<string, string>
  /** Multipliers from bound numeric values to this occurrence's scene units. */
  variableBindingScales: Partial<Record<string, number>>
  /** Numeric units for new declarations owned by this node's occurrence scope. */
  variableAssignmentScales: Partial<Record<string, number>>
  /** Explicit coordinate scale relative to the containing component definition. */
  componentScale: number
  variableModes: VariableModeMap
  exportSettings: ExportSetting[]
  /**
   * The id of the status a team gave the layer, a state of the document's workflow such as Ready
   * for dev. It stays while the layer sits where it cannot show one; `effectiveStatus` tells
   * whether it shows.
   */
  status: string | null

  pluginData: PluginDataEntry[]
  pluginRelaunchData: PluginRelaunchDataEntry[]

  /** The prototype reactions this layer starts, as Figma's prototype keeps them. */
  prototypeReactions: PrototypeReaction[]

  internalOnly: boolean

  flipX: boolean
  flipY: boolean

  textPicture: Uint8Array | null
  derivedTextGlyphs: DerivedTextGlyph[] | null
  /**
   * How far a text's lines reach down from its top: measured at its width when its text or width
   * changes, or read from the lines a file saved, and never saved itself. A fixed-size box does not
   * clip them, as in Figma, so its visual bounds reach this far. Null when not known.
   */
  derivedTextHeight: number | null
  /** Format-neutral layout path for text-on-path nodes. */
  textPathData: TextPathData | null
  /** Node-local box that maps textPathData into the node coordinate space. */
  textPathBox: Rect | null
}

export type ComponentPropertyType = 'VARIANT' | 'TEXT' | 'BOOLEAN' | 'INSTANCE_SWAP' | 'SLOT'

/** `SLOT_CONTENT` marks a frame whose children are the slot's content. */
export type ComponentPropertyReferenceField = 'VISIBLE' | 'TEXT' | 'INSTANCE_SWAP' | 'SLOT_CONTENT'

export interface ComponentPropertyReference {
  propertyId: string
  field: ComponentPropertyReferenceField
}

/** Guidance for a slot property; Figma reports a breach but still accepts the content. */
export interface SlotSettings {
  minChildren?: number
  maxChildren?: number
  allowPreferredValuesOnly: boolean
  displayEmptyByDefault: boolean
  /** Content added to the slot fills its counter axis. */
  stretchChildOnInsert: boolean
}

/**
 * For a `SLOT` property, an instance assignment (whatever its value) means the instance owns
 * that slot's content: the slot frame's children in the instance, which component sync keeps.
 */
export interface ComponentPropertyDefinition {
  id: string
  name: string
  type: ComponentPropertyType
  defaultValue: string
  variantOptions?: string[]
  preferredValues?: string[]
  description?: string
  slotSettings?: SlotSettings
}

export type VariableType = 'COLOR' | 'FLOAT' | 'STRING' | 'BOOLEAN'
export interface VariableAlias {
  aliasId: string
}

/** Figma's two-argument color expression; opacity is a percentage, not an alpha multiplier. */
export interface VariableColorExpression {
  expression: 'COMPOSE_COLOR'
  color: Color | VariableAlias
  opacity: number | VariableAlias
}

export type VariableLiteral = Color | number | string | boolean
/** The arithmetic, comparison, logic and conversions a formula combines values with. */
export const VARIABLE_FORMULA_OPERATORS = [
  'add',
  'subtract',
  'multiply',
  'divide',
  'negate',
  'equal',
  'notEqual',
  'less',
  'lessOrEqual',
  'greater',
  'greaterOrEqual',
  'and',
  'or',
  'not',
  'text',
  'truthy',
  'if'
] as const
export type VariableFormulaOperator = (typeof VARIABLE_FORMULA_OPERATORS)[number]
export interface VariableFormulaOperation {
  operator: VariableFormulaOperator
  operands: VariableFormulaNode[]
}
export type VariableFormulaNode = VariableLiteral | VariableAlias | VariableFormulaOperation
export interface VariableFormula {
  expression: 'FORMULA'
  type: VariableType
  value: VariableFormulaNode
}
/**
 * An imported expression Pairdraw cannot evaluate, kept as the file wrote it so saving writes it
 * back. `references` holds one entry per alias in `value`, in the order the format walks them, and
 * `null` where the alias names a variable this document does not have. `modes` holds the mode id of
 * each mode key in `value`, in the same walk order.
 */
export interface VariableUnsupportedExpression {
  expression: 'UNSUPPORTED'
  /** The function name the file gives, such as `VAR_MODE_LOOKUP`. */
  function: string
  value: Record<string, unknown>
  references: (string | null)[]
  modes: string[]
}
export type VariableValue =
  | VariableLiteral
  | VariableAlias
  | VariableColorExpression
  | VariableFormula
  | VariableUnsupportedExpression
export type VariableModeMap = Record<string, string>

/** Property pickers a variable is offered in, as Figma names them. */
export const VARIABLE_SCOPES = [
  'ALL_SCOPES',
  'TEXT_CONTENT',
  'CORNER_RADIUS',
  'WIDTH_HEIGHT',
  'GAP',
  'ALL_FILLS',
  'FRAME_FILL',
  'SHAPE_FILL',
  'TEXT_FILL',
  'STROKE',
  'STROKE_FLOAT',
  'EFFECT_FLOAT',
  'EFFECT_COLOR',
  'OPACITY',
  'FONT_STYLE',
  'FONT_FAMILY',
  'FONT_SIZE',
  'LINE_HEIGHT',
  'LETTER_SPACING',
  'PARAGRAPH_SPACING',
  'PARAGRAPH_INDENT',
  'FONT_VARIATIONS',
  'TRANSFORM'
] as const
export type VariableScope = (typeof VARIABLE_SCOPES)[number]

export const CODE_SYNTAX_PLATFORMS = ['WEB', 'ANDROID', 'iOS'] as const
export type CodeSyntaxPlatform = (typeof CODE_SYNTAX_PLATFORMS)[number]

/**
 * The CSS unit a numeric token is written in. Lengths (`px`, `rem`) stay in canvas pixels in
 * the document and convert only when written as CSS; the other units store the number as written.
 */
export const TOKEN_UNITS = ['none', 'px', 'rem', '%', 'ms', 's', 'deg'] as const
export type TokenUnit = (typeof TOKEN_UNITS)[number]

/**
 * CSS written in place of a number mode's value, such as `clamp(1rem, 4vw, 1.5rem)`. While the
 * mode holds a plain number, `resolved` records it, so a number later edited elsewhere, Figma
 * included, shows the CSS no longer describes it.
 */
export interface TokenExpression {
  css: string
  resolved?: number
}

export interface Variable {
  id: string
  name: string
  type: VariableType
  collectionId: string
  valuesByMode: Record<string, VariableValue>
  description: string
  hiddenFromPublishing: boolean
  /** Absent means every scope. */
  scopes?: VariableScope[]
  /**
   * Per-platform code snippets, as Figma's Dev Mode shows them. A `WEB` snippet of `--x` or
   * `var(--x)` names the token's CSS custom property; otherwise the name is derived.
   */
  codeSyntax?: Partial<Record<CodeSyntaxPlatform, string>>
  /** FLOAT only. Absent means inferred when written as CSS. */
  unit?: TokenUnit
  /** Raw CSS by mode id, for values a number cannot express (`clamp()`, `calc()`). */
  expressions?: Record<string, TokenExpression>
  pluginData?: PluginDataEntry[]
  /** Published library key (from NodeChange.key). Used for assetRef resolution in colorVar. */
  key?: string
  /** Published library version (from NodeChange.version). Used for assetRef resolution in colorVar. */
  version?: string
  /**
   * Deleted as Figma deletes a variable: gone from its collection's `variableIds` and from every
   * list of variables, while layers bound to it still resolve it and the file keeps it.
   */
  deleted?: true
}

/** Scalar numeric node fields accepted by numeric property controls. */
export type NumericNodeProperty = {
  [K in keyof SceneNode]-?: SceneNode[K] extends number ? K : never
}[keyof SceneNode]

export interface VariableCollectionMode {
  modeId: string
  name: string
  /**
   * Where the mode applies in CSS: a selector (`[data-theme="dark"]`, `.compact`) or an
   * at-rule prelude (`@media (max-width: 640px)`). Absent means the default for its axis.
   */
  condition?: string
  /** Where Figma lists the mode, as the file saved it; Figma orders a collection's modes by it. */
  sortPosition?: string
}

export interface VariableCollection {
  id: string
  name: string
  /** The default mode comes first, as in Figma. */
  modes: VariableCollectionMode[]
  defaultModeId: string
  variableIds: string[]
  /**
   * The attribute that switches a mode with no condition of its own, `data-theme` for
   * `[data-theme="dark"]`. Absent means one named after the collection.
   */
  modeAttribute?: string
  pluginData?: PluginDataEntry[]
  /**
   * Published library key, for a collection the file copies from a library. Such a collection
   * belongs to the library: Figma lists it with the library's, not the file's own.
   */
  key?: string
  /** Published library version, which references by key carry with it. */
  version?: string
  /**
   * Deleted as Figma deletes a collection: gone from every list of collections, with its variables
   * deleted too, while layers bound to them still resolve them and the file keeps them.
   */
  deleted?: true
}

/** Whether a collection is a library's copy, which takes no variables or modes of the file's. */
export function isLibraryCollection(collection: Pick<VariableCollection, 'key'>): boolean {
  return !!collection.key
}

/** An HTML attribute name a stylesheet can select on unescaped: `data-theme`, `theme`. */
export const MODE_ATTRIBUTE_PATTERN = /^[A-Za-z_][\w-]*$/

export function isModeAttributeName(name: string): boolean {
  return name.length <= 100 && MODE_ATTRIBUTE_PATTERN.test(name)
}
