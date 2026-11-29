import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { guidToString, stringToGuid } from '@pairdraw/kiwi/fig/guid'
import type {
  ComponentPropertyDefinition,
  GridTrack,
  PluginDataEntry,
  SceneGraph,
  SceneNode
} from '@pairdraw/scene-graph'
import { DEFAULT_STROKE_WEIGHT } from '@pairdraw/scene-graph/constants'
import { normalizeFontFamily } from '@pairdraw/scene-graph/font-style'
import { compareOrderKeys, fractionalPosition } from '@pairdraw/scene-graph/order-keys'
import {
  hasPluginData,
  PAIRDRAW_PLUGIN_DATA,
  readPluginData,
  withPluginData
} from '@pairdraw/scene-graph/plugin-data'
import type { GUID, JSONObject } from '@pairdraw/scene-graph/primitives'

import { effectiveFigmaRawNodeFields } from '../source-metadata'
import { computeExportTransform, mapToFigmaType } from './basics'
import { buildNodeDerivedTextData } from './derived-text/build'
import { fillsOwnSizingAxis } from './export/fill-sizing'
import {
  buildAssetRefToVarGuidMap,
  buildComponentPropIndex,
  sceneNodeToKiwiWithContext,
  type KiwiNodeChange
} from './export/node'
import { EMPTY_EXPORT_RUNTIME, type FigNodeChangeExportRuntime } from './export/runtime'
import { applyFontFeaturesToKiwi } from './font/features'
import { figmaStyleName } from './font/style'
import { fillToKiwiPaint, safeColor } from './paint'
import { hasUnmodeledEffects, remapEffectBindingsToRaw } from './plugin-data'
import { exportTextData, fontVariationToKiwi } from './text/data-export'
import { figmaLetterSpacing, figmaLineHeight } from './text/values'
import {
  exportedVariableConsumptionEntries,
  mergeVariableConsumptionMaps
} from './variable/bindings'
import { toKiwiWindingRule } from './vector/geometry'
import {
  buildStyleOverrideTable,
  encodeVectorNetworkBlob,
  type StyleOverride
} from './vector/network'

function serializeCornerRadii(node: SceneNode, nc: KiwiNodeChange): void {
  const anyIndividual =
    node.topLeftRadius > 0 ||
    node.topRightRadius > 0 ||
    node.bottomLeftRadius > 0 ||
    node.bottomRightRadius > 0
  if (node.cornerRadius > 0) nc.cornerRadius = node.cornerRadius
  // Always emit individual radii when present.  A node may have
  // independentCorners=false with non-zero individual values (e.g. imported
  // from Figma where the flag wasn't set but per-corner values exist).
  if (anyIndividual || node.independentCorners) {
    // For imported nodes, preserve the original independentCorners flag from
    // the raw Figma data. Figma may emit per-corner radii without setting the
    // independent flag (preserve rectangleCornerRadiiIndependent).
    const rawIndependent = node.source.id
      ? (effectiveFigmaRawNodeFields(node) as JSONObject | undefined)
          ?.rectangleCornerRadiiIndependent
      : undefined
    nc.rectangleCornerRadiiIndependent =
      typeof rawIndependent === 'boolean' ? rawIndependent : node.independentCorners
    nc.rectangleTopLeftCornerRadius = node.topLeftRadius
    nc.rectangleTopRightCornerRadius = node.topRightRadius
    nc.rectangleBottomLeftCornerRadius = node.bottomLeftRadius
    nc.rectangleBottomRightCornerRadius = node.bottomRightRadius
  }
  if (node.cornerSmoothing > 0 || 'cornerSmoothing' in effectiveFigmaRawNodeFields(node)) {
    nc.cornerSmoothing = node.cornerSmoothing
  }
}

/** Paragraph spacing and list layout, which `.fig` keeps beside the lines in `textData`. */
function serializeParagraphProps(node: SceneNode, nc: KiwiNodeChange): void {
  if (node.paragraphSpacing !== 0) nc.paragraphSpacing = node.paragraphSpacing
  if (node.paragraphIndent !== 0) nc.paragraphIndent = node.paragraphIndent
  if (node.listSpacing !== 0) nc.listSpacing = node.listSpacing
  if (node.hangingList) nc.hangingList = true
}

/**
 * `textAutoResize` as the archive stores it, or nothing to write. The schema has no TRUNCATE: a
 * truncating text is a fixed box whose lines end, which Figma stores as NONE plus textTruncation
 * ENDING. A node whose own file said NONE keeps that field only when it had one.
 */
function kiwiTextAutoResize(
  node: SceneNode,
  rawNodeFields: ReturnType<typeof effectiveFigmaRawNodeFields>
): KiwiNodeChange['textAutoResize'] | undefined {
  const autoResize = node.textAutoResize === 'TRUNCATE' ? 'NONE' : node.textAutoResize
  if (!node.source.id || autoResize !== 'NONE' || 'textAutoResize' in rawNodeFields) {
    return autoResize
  }
  return undefined
}

function serializeTextProps(
  node: SceneNode,
  nc: KiwiNodeChange,
  _graph: SceneGraph,
  fontDigestMap: Map<string, Uint8Array> | undefined,
  blobs: Uint8Array[],
  glyphBlobMap: Map<string, number> | undefined,
  runtime: FigNodeChangeExportRuntime
): void {
  node.pluginData = withPluginData(
    node.pluginData,
    PAIRDRAW_PLUGIN_DATA.textDirection,
    node.textDirection
  )
  nc.fontSize = node.fontSize
  nc.fontName = {
    family: normalizeFontFamily(node.fontFamily),
    style: figmaStyleName(node, {}, runtime.fontStyleName),
    postscript: ''
  }
  nc.textData = exportTextData(node, fillToKiwiPaint, runtime.fontStyleName)
  if (node.fontVariations.length > 0) {
    nc.fontVariations = node.fontVariations.map(fontVariationToKiwi)
  }
  if (!node.opticalSizeFromFontSize) nc.detachOpticalSizeFromFontSize = true
  const rawNodeFields = effectiveFigmaRawNodeFields(node)
  const autoResize = kiwiTextAutoResize(node, rawNodeFields)
  if (autoResize) nc.textAutoResize = autoResize
  nc.textAlignHorizontal = node.textAlignHorizontal
  nc.textAlignVertical = node.textAlignVertical
  nc.textUserLayoutVersion = 4
  nc.textExplicitLayoutVersion = 1
  nc.textBidiVersion = 1
  nc.textDecorationSkipInk = node.textDecorationSkipInk
  nc.fontVariantCommonLigatures = true
  nc.fontVariantContextualLigatures = true
  applyFontFeaturesToKiwi(nc, node.fontFeatures)
  nc.fontVersion = ''
  // FigJam text draws Noto emoji; a file's own set is replayed from its raw fields.
  if (!('emojiImageSet' in rawNodeFields)) nc.emojiImageSet = 'APPLE'
  if (node.textCase !== 'ORIGINAL') nc.textCase = node.textCase
  if (node.textTruncation === 'ENDING' || node.textAutoResize === 'TRUNCATE') {
    nc.textTruncation = 'ENDING'
  }
  if (node.maxLines != null) nc.maxLines = node.maxLines
  serializeParagraphProps(node, nc)
  if (fontDigestMap) {
    nc.derivedTextData = buildNodeDerivedTextData(node, {
      digestMap: fontDigestMap,
      blobs,
      glyphBlobMap: glyphBlobMap ?? new Map(),
      shapeText: (textNode) => runtime.shapeText(textNode),
      textDecorations: (textNode, glyphs) => runtime.textDecorations(textNode, glyphs),
      fontStyleName: runtime.fontStyleName
    })
  }
  if (node.leadingTrim !== 'NONE') nc.leadingTrim = node.leadingTrim
  nc.lineHeight = figmaLineHeight(node.lineHeight)
  nc.letterSpacing = figmaLetterSpacing(node.letterSpacing)
  if (node.textDecoration !== 'NONE') {
    nc.textDecoration = node.textDecoration === 'UNDERLINE' ? 'UNDERLINE' : 'STRIKETHROUGH'
  }
  if (node.textDecorationStyle !== 'SOLID') nc.textDecorationStyle = node.textDecorationStyle
  if (node.textDecorationThickness != null) {
    nc.textDecorationThickness = { value: node.textDecorationThickness, units: 'PIXELS' }
  }
  if (node.textUnderlineOffset != null) {
    nc.textUnderlineOffset = { value: node.textUnderlineOffset, units: 'PIXELS' }
  }
  if (node.textDecorationFills.length > 0) {
    nc.textDecorationFillPaints = node.textDecorationFills.map(fillToKiwiPaint)
  }
}

function normalizeStackMode(value: string | undefined): KiwiNodeChange['stackMode'] {
  return value === 'HORIZONTAL' || value === 'VERTICAL' || value === 'GRID' || value === 'NONE'
    ? value
    : undefined
}

const GRID_LAYOUT_FIELDS = new Set([
  'gridTemplateColumns',
  'gridTemplateRows',
  'gridColumnGap',
  'gridRowGap',
  'gridPosition'
])

function gridFieldsEdited(node: SceneNode): boolean {
  return !node.source.id || node.source.editedFields.some((field) => GRID_LAYOUT_FIELDS.has(field))
}

function gridTrackGuid(parentGuid: GUID, axis: 'rows' | 'columns', index: number): GUID {
  return {
    sessionID: parentGuid.sessionID,
    localID: 0x7f000000 + (axis === 'rows' ? 0x10000 : 0) + index
  }
}

/** No cell: written when a layer leaves a grid, so its record no longer points at a track. */
const NO_GRID_TRACK: GUID = { sessionID: 0, localID: 0 }

interface RawGridTrackMap {
  entries?: Array<{ id?: GUID; position?: string }>
}

/**
 * A track GUID the imported frame's own records name, in layout order. An unedited frame keeps
 * those GUIDs, so a child moved on it must point at them, not at newly written tracks.
 */
function rawGridTrackGuid(
  parent: SceneNode,
  axis: 'rows' | 'columns',
  index: number
): GUID | undefined {
  const map = parent.source.fig.rawNodeFields[axis === 'rows' ? 'gridRows' : 'gridColumns'] as
    | RawGridTrackMap
    | undefined
  const tracks = (map?.entries ?? [])
    .filter((entry): entry is { id: GUID; position?: string } => !!entry.id)
    .sort((left, right) => compareOrderKeys(left.position ?? '', right.position ?? ''))
  return tracks[index]?.id
}

function gridTrackSize(track: GridTrack): {
  minSizing: { type: string; value: number }
  maxSizing: { type: string; value: number }
} {
  const type = { FR: 'FLEX', AUTO: 'HUG', FIXED: 'FIXED' }[track.sizing]
  return {
    minSizing: { type, value: track.value },
    maxSizing: { type, value: track.value }
  }
}

function writeGridTracks(
  tracks: GridTrack[],
  parentGuid: GUID,
  axis: 'rows' | 'columns',
  position: (index: number) => string
): {
  positions: { entries: Array<{ id: GUID; position: string }> }
  sizing: { entries: Array<{ id: GUID; trackSize: ReturnType<typeof gridTrackSize> }> }
} {
  const ids = tracks.map((_, index) => gridTrackGuid(parentGuid, axis, index))
  return {
    positions: {
      entries: ids.map((id, index) => ({ id, position: position(index) }))
    },
    sizing: {
      entries: ids.map((id, index) => ({ id, trackSize: gridTrackSize(tracks[index]) }))
    }
  }
}

function hasRawGridFields(node: SceneNode): boolean {
  const raw = node.source.fig.rawNodeFields
  return (
    'gridRows' in raw ||
    'gridColumns' in raw ||
    'gridRowGap' in raw ||
    'gridColumnGap' in raw ||
    'gridRowAnchor' in raw ||
    'gridColumnAnchor' in raw
  )
}

/**
 * A grid child's cell alignment: a value writes itself, and `AUTO` writes only to clear one the
 * archive carries, so a reset survives the raw replay while a never-aligned child gains nothing.
 */
function writeGridChildAlign(nc: KiwiNodeChange, node: SceneNode): void {
  const raw = effectiveFigmaRawNodeFields(node)
  if (node.gridChildHorizontalAlign !== 'AUTO' || 'gridChildHorizontalAlign' in raw)
    nc.gridChildHorizontalAlign = node.gridChildHorizontalAlign
  if (node.gridChildVerticalAlign !== 'AUTO' || 'gridChildVerticalAlign' in raw)
    nc.gridChildVerticalAlign = node.gridChildVerticalAlign
}

/** Grid tracks on a frame and the cell a child sits in, in Kiwi's GUID-keyed records. */
function serializeGridLayout(
  node: SceneNode,
  nc: KiwiNodeChange,
  guid: GUID,
  parentGuid: GUID,
  graph: SceneGraph,
  position: (index: number) => string
): void {
  const parent = node.parentId ? graph.getNode(node.parentId) : undefined
  const parentInGrid = parent?.layoutMode === 'GRID'
  const parentGridEdited = !!parent && gridFieldsEdited(parent)

  if (parentInGrid) {
    writeGridChildAlign(nc, node)
    if (parentGridEdited) {
      if (node.gridPosition) {
        nc.gridColumnAnchor = gridTrackGuid(parentGuid, 'columns', node.gridPosition.column)
        nc.gridRowAnchor = gridTrackGuid(parentGuid, 'rows', node.gridPosition.row)
        nc.gridColumnSpan = node.gridPosition.columnSpan
        nc.gridRowSpan = node.gridPosition.rowSpan
      } else {
        // The parent's tracks were rewritten, so anchors from the source point at old tracks.
        nc.gridColumnAnchor = NO_GRID_TRACK
        nc.gridRowAnchor = NO_GRID_TRACK
        nc.gridColumnSpan = 1
        nc.gridRowSpan = 1
      }
    } else if (node.gridPosition && node.source.editedFields.includes('gridPosition')) {
      // The frame keeps Figma's tracks, so the moved child points at the track GUIDs it saved.
      const row = rawGridTrackGuid(parent, 'rows', node.gridPosition.row)
      const column = rawGridTrackGuid(parent, 'columns', node.gridPosition.column)
      if (row) nc.gridRowAnchor = row
      if (column) nc.gridColumnAnchor = column
      nc.gridRowSpan = node.gridPosition.rowSpan
      nc.gridColumnSpan = node.gridPosition.columnSpan
    }
  } else {
    // A frame that left grid layout, or a child of one, no longer names tracks or a cell.
    const parentLeftGrid =
      !!parent && parent.layoutMode !== 'GRID' && parent.source.editedFields.includes('layoutMode')
    if (parentLeftGrid || hasRawGridFields(node)) {
      nc.gridColumnAnchor = NO_GRID_TRACK
      nc.gridRowAnchor = NO_GRID_TRACK
      nc.gridRowSpan = 1
      nc.gridColumnSpan = 1
    }
  }

  if (node.layoutMode !== 'GRID') {
    if (hasRawGridFields(node)) {
      nc.gridRows = undefined
      nc.gridColumns = undefined
      nc.gridRowsSizing = undefined
      nc.gridColumnsSizing = undefined
      // Written as zero rather than dropped: an archive's own gap survives an unset, and a
      // non-grid frame reads its spacing from the stack fields.
      nc.gridRowGap = 0
      nc.gridColumnGap = 0
      nc.gridAutoTracks = undefined
    }
    return
  }

  nc.stackMode = 'GRID'
  nc.stackSpacing = node.itemSpacing
  if (!gridFieldsEdited(node)) return

  const rows = writeGridTracks(node.gridTemplateRows, guid, 'rows', position)
  const columns = writeGridTracks(node.gridTemplateColumns, guid, 'columns', position)
  nc.gridRows = rows.positions
  nc.gridRowsSizing = rows.sizing
  nc.gridColumns = columns.positions
  nc.gridColumnsSizing = columns.sizing
  nc.gridRowGap = node.gridRowGap
  nc.gridColumnGap = node.gridColumnGap
  // Auto tracks are a Figma value the model does not carry: keep the archive's own setting for a
  // file that has one instead of overwriting it, and only write NONE where there was nothing.
  // Auto tracks are a Figma value the model does not carry: keep the archive's own setting for a
  // file that has one instead of overwriting it, and only write NONE where there was nothing.
  const rawAutoTracks = node.source.fig.rawNodeFields.gridAutoTracks
  nc.gridAutoTracks = typeof rawAutoTracks === 'string' ? rawAutoTracks : 'NONE'
}

function normalizeStackSizing(value: string | undefined): KiwiNodeChange['stackPrimarySizing'] {
  return value === 'FIXED' ||
    value === 'RESIZE_TO_FIT' ||
    value === 'RESIZE_TO_FIT_WITH_IMPLICIT_SIZE'
    ? value
    : undefined
}

/** Figma has no space evenly or space around; both are written as its space between. */
function normalizeStackJustify(value: string | undefined): string | undefined {
  return value === 'SPACE_EVENLY' || value === 'SPACE_AROUND' ? 'SPACE_BETWEEN' : value
}

function normalizeStackCounterAlign(value: string | undefined): string | undefined {
  return value === 'SPACE_EVENLY' ? 'SPACE_BETWEEN' : value
}

function normalizeStackCounterAlignItems(value: string | undefined): string | undefined {
  const normalized = normalizeStackCounterAlign(value)
  // Figma models cross-axis stretch on each child, not on counterAxisAlignItems.
  return normalized === 'STRETCH' ? 'MIN' : normalized
}

function serializeInheritedCounterAxisStretch(
  node: SceneNode,
  nc: KiwiNodeChange,
  graph: SceneGraph
): void {
  if (!node.parentId || node.layoutAlignSelf !== 'AUTO' || node.layoutPositioning === 'ABSOLUTE')
    return
  const parent = graph.getNode(node.parentId)
  if (
    parent?.counterAxisAlign === 'STRETCH' &&
    (parent.layoutMode === 'HORIZONTAL' || parent.layoutMode === 'VERTICAL')
  ) {
    nc.stackChildAlignSelf = 'STRETCH'
  }
}

function preserveTrailingPadding(
  explicitValue: number | undefined,
  leadingValue: number | undefined,
  baseValue: number | undefined,
  normalizedValue: number
): number | undefined {
  if (explicitValue !== undefined) return explicitValue
  const inheritedValue = leadingValue ?? baseValue ?? normalizedValue
  return normalizedValue !== inheritedValue ? normalizedValue : undefined
}

function serializeSizeConstraints(node: SceneNode, nc: KiwiNodeChange): void {
  if (node.targetAspectRatio) nc.targetAspectRatio = { value: { ...node.targetAspectRatio } }
  if (node.minWidth != null || node.minHeight != null) {
    nc.minSize = { value: { x: node.minWidth ?? 0, y: node.minHeight ?? 0 } }
  }
  if (node.maxWidth != null || node.maxHeight != null) {
    nc.maxSize = {
      value: {
        x: node.maxWidth ?? Number.POSITIVE_INFINITY,
        y: node.maxHeight ?? Number.POSITIVE_INFINITY
      }
    }
  }
}

/**
 * Hug as Figma desktop 126 writes it for its own frames, which counts the children stretched
 * across the frame; the older `RESIZE_TO_FIT` leaves them out, so a row hugging a stretched
 * column shrank to its other layers when pasted into Figma.
 */
function exportSizing(value: SceneNode['primaryAxisSizing']) {
  return value === 'HUG' ? 'RESIZE_TO_FIT_WITH_IMPLICIT_SIZE' : 'FIXED'
}

/** Layout fields whose edits decide whether a frame's own sizing still matches its fill. */
const OWN_SIZING_FIELDS: ReadonlySet<string> = new Set([
  'layoutMode',
  'primaryAxisSizing',
  'counterAxisSizing',
  'layoutGrow',
  'layoutAlignSelf',
  'layoutPositioning'
])

/**
 * Writes a frame's own sizing as fixed along an axis it fills, the way Figma stores fill (see
 * `fillsOwnSizingAxis`). Unedited imported layers keep their stored sizing, since Figma's own
 * files also hold hugging axes on stretched children.
 */
function fixFilledOwnSizing(node: SceneNode, nc: KiwiNodeChange, graph: SceneGraph): void {
  const imported = Boolean(node.source.fig.layout)
  if (imported && !node.source.editedFields.some((field) => OWN_SIZING_FIELDS.has(field))) return
  if (fillsOwnSizingAxis(graph, node, 'stackPrimarySizing')) nc.stackPrimarySizing = 'FIXED'
  if (fillsOwnSizingAxis(graph, node, 'stackCounterSizing')) nc.stackCounterSizing = 'FIXED'
}

function applyEditedLayoutFields(node: SceneNode, nc: KiwiNodeChange): void {
  const values: Partial<Record<keyof SceneNode, Partial<KiwiNodeChange>>> = {
    layoutMode: { stackMode: normalizeStackMode(node.layoutMode) },
    itemSpacing: { stackSpacing: node.itemSpacing },
    paddingLeft: { stackHorizontalPadding: node.paddingLeft },
    paddingRight: { stackPaddingRight: node.paddingRight },
    paddingTop: { stackVerticalPadding: node.paddingTop },
    paddingBottom: { stackPaddingBottom: node.paddingBottom },
    primaryAxisSizing: { stackPrimarySizing: exportSizing(node.primaryAxisSizing) },
    counterAxisSizing: { stackCounterSizing: exportSizing(node.counterAxisSizing) },
    primaryAxisAlign: { stackPrimaryAlignItems: normalizeStackJustify(node.primaryAxisAlign) },
    counterAxisAlign: {
      stackCounterAlignItems: normalizeStackCounterAlignItems(node.counterAxisAlign)
    },
    layoutGrow: { stackChildPrimaryGrow: node.layoutGrow },
    layoutAlignSelf: { stackChildAlignSelf: node.layoutAlignSelf },
    layoutPositioning: { stackPositioning: node.layoutPositioning },
    layoutWrap: { stackWrap: node.layoutWrap },
    counterAxisSpacing: { stackCounterSpacing: node.counterAxisSpacing },
    strokesIncludedInLayout: { bordersTakeSpace: node.strokesIncludedInLayout },
    itemReverseZIndex: { stackReverseZIndex: node.itemReverseZIndex }
  }
  for (const field of node.source.editedFields) {
    if (field in values) Object.assign(nc, values[field as keyof SceneNode])
  }
  if (node.source.editedFields.includes('layoutDirection')) writeLayoutDirection(node)
}

function writeLayoutDirection(node: SceneNode): void {
  node.pluginData = withPluginData(
    node.pluginData,
    PAIRDRAW_PLUGIN_DATA.layoutDirection,
    node.layoutDirection
  )
}

/**
 * Keeps space around, which Figma's record can only hold as space between, as plugin data;
 * an entry left from an earlier alignment goes. Unchanged entries stay where they are.
 */
function writePrimaryAxisAlign(node: SceneNode): void {
  const field = PAIRDRAW_PLUGIN_DATA.primaryAxisAlign
  const value = node.primaryAxisAlign === 'SPACE_AROUND' ? node.primaryAxisAlign : undefined
  const stored = readPluginData(node.pluginData, field)
  if (stored === value && (value !== undefined || !hasPluginData(node.pluginData, field))) return
  node.pluginData = withPluginData(node.pluginData, field, value)
}

function serializeLayoutProps(node: SceneNode, nc: KiwiNodeChange, graph: SceneGraph): void {
  if (!node.source.id) writeLayoutDirection(node)
  writePrimaryAxisAlign(node)
  serializeSizeConstraints(node, nc)
  const figLayout = node.source.fig.layout
  if (figLayout) {
    nc.stackMode = normalizeStackMode(figLayout.stackMode)
    nc.stackSpacing = figLayout.stackSpacing
    nc.stackPadding = figLayout.stackPadding
    nc.stackPaddingRight = preserveTrailingPadding(
      figLayout.stackPaddingRight,
      figLayout.stackHorizontalPadding,
      figLayout.stackPadding,
      node.paddingRight
    )
    nc.stackPaddingBottom = preserveTrailingPadding(
      figLayout.stackPaddingBottom,
      figLayout.stackVerticalPadding,
      figLayout.stackPadding,
      node.paddingBottom
    )
    nc.stackCounterAlign = normalizeStackCounterAlign(figLayout.stackCounterAlign)
    nc.stackJustify = normalizeStackJustify(figLayout.stackJustify)
    nc.stackCounterAlignItems = normalizeStackCounterAlignItems(figLayout.stackCounterAlignItems)
    nc.stackPrimaryAlignItems = normalizeStackJustify(figLayout.stackPrimaryAlignItems)
    // For imported nodes, figLayout captures the original kiwi NC values.
    // Preserve omitted sizing fields instead of materializing schema defaults.
    const stackPrimarySizing = normalizeStackSizing(figLayout.stackPrimarySizing)
    if (stackPrimarySizing) nc.stackPrimarySizing = stackPrimarySizing
    const stackCounterSizing = normalizeStackSizing(figLayout.stackCounterSizing)
    if (stackCounterSizing) nc.stackCounterSizing = stackCounterSizing
    nc.stackVerticalPadding = figLayout.stackVerticalPadding
    nc.stackHorizontalPadding = figLayout.stackHorizontalPadding
    nc.stackWrap = figLayout.stackWrap
    nc.stackPositioning = figLayout.stackPositioning
    nc.stackChildPrimaryGrow = figLayout.stackChildPrimaryGrow
    nc.stackChildAlignSelf = figLayout.stackChildAlignSelf
    nc.stackCounterSpacing = figLayout.stackCounterSpacing
    nc.bordersTakeSpace = figLayout.bordersTakeSpace
    if (figLayout.stackReverseZIndex) nc.stackReverseZIndex = true
    serializeInheritedCounterAxisStretch(node, nc, graph)
    applyEditedLayoutFields(node, nc)
    fixFilledOwnSizing(node, nc, graph)
    return
  }
  if (node.layoutMode !== 'NONE' && node.layoutMode !== 'GRID') {
    nc.stackMode = node.layoutMode
    nc.stackSpacing = node.itemSpacing
    nc.stackVerticalPadding = node.paddingTop
    nc.stackHorizontalPadding = node.paddingLeft
    nc.stackPaddingBottom = node.paddingBottom
    nc.stackPaddingRight = node.paddingRight
    nc.stackPrimarySizing = exportSizing(node.primaryAxisSizing)
    nc.stackCounterSizing = exportSizing(node.counterAxisSizing)
    nc.stackPrimaryAlignItems = normalizeStackJustify(node.primaryAxisAlign)
    nc.stackCounterAlignItems = normalizeStackCounterAlignItems(node.counterAxisAlign)
    if (node.layoutWrap === 'WRAP') nc.stackWrap = 'WRAP'
    if (node.counterAxisSpacing > 0) nc.stackCounterSpacing = node.counterAxisSpacing
    nc.bordersTakeSpace = node.strokesIncludedInLayout
  }
  if (node.itemReverseZIndex) nc.stackReverseZIndex = true
  if (node.layoutPositioning === 'ABSOLUTE') nc.stackPositioning = 'ABSOLUTE'
  if (node.layoutGrow > 0) nc.stackChildPrimaryGrow = node.layoutGrow
  if (node.layoutAlignSelf !== 'AUTO') {
    nc.stackChildAlignSelf = node.layoutAlignSelf
  } else {
    serializeInheritedCounterAxisStretch(node, nc, graph)
  }
  fixFilledOwnSizing(node, nc, graph)
}

function serializeGeometry(node: SceneNode, nc: KiwiNodeChange, blobs: Uint8Array[]): void {
  if (node.isMask) {
    nc.mask = true
    // Figma's MaskType names a vector mask OUTLINE. ALPHA and LUMINANCE already match.
    nc.maskType = node.maskType === 'VECTOR' ? 'OUTLINE' : node.maskType
    if (node.maskIsOutline) nc.maskIsOutline = true
  }

  const network = node.type === 'VECTOR' ? node.vectorNetwork : null
  const { table: styleOverrides, styleToId } = network
    ? buildStyleOverrideTable(network)
    : { table: [] as StyleOverride[], styleToId: undefined }
  // A fill geometry entry with its own paints gets a style override of its own.
  const fillStyleIds = node.fillGeometry.map((geometry) => {
    if (!geometry.fills || geometry.fills.length === 0) return 0
    const styleID = styleOverrides.length + 1
    styleOverrides.push({ styleID, fillPaints: geometry.fills.map(fillToKiwiPaint) })
    return styleID
  })

  const vectorData: Record<string, unknown> = {}
  if (network) {
    // fillGeometry[i] is region i's fill when the counts match (see regenerateFillGeometry), and
    // Figma gives both the same style ID: its edit mode refills regions from the network alone.
    const regionStyleIds = network.regions.length === fillStyleIds.length ? fillStyleIds : undefined
    const blobIdx = blobs.length
    blobs.push(encodeVectorNetworkBlob(network, styleToId, regionStyleIds))
    vectorData.vectorNetworkBlob = blobIdx
    vectorData.normalizedSize = { x: node.width, y: node.height }
  }

  if (node.fillGeometry.length > 0) {
    nc.fillGeometry = node.fillGeometry.map((geometry, index) => {
      const blobIdx = blobs.length
      blobs.push(geometry.commandsBlob)
      const styleID = fillStyleIds[index]
      return {
        windingRule: toKiwiWindingRule(geometry.windingRule),
        commandsBlob: blobIdx,
        ...(styleID ? { styleID } : {})
      }
    })
  }

  if (styleOverrides.length > 0) vectorData.styleOverrideTable = styleOverrides
  if (Object.keys(vectorData).length > 0) nc.vectorData = vectorData

  if (node.strokeGeometry.length > 0) {
    nc.strokeGeometry = node.strokeGeometry.map((g) => {
      const blobIdx = blobs.length
      blobs.push(g.commandsBlob)
      return { windingRule: toKiwiWindingRule(g.windingRule), commandsBlob: blobIdx }
    })
  }
}

function serializeVariableBindings(
  node: SceneNode,
  nc: KiwiNodeChange,
  graph: SceneGraph,
  varIdToGuid?: Map<string, GUID>
): void {
  const entries = exportedVariableConsumptionEntries(node, graph, varIdToGuid)
  // A record written from its raw effect list keys effect bindings by that list's positions.
  const rawEffects = effectiveFigmaRawNodeFields(node).effects
  const bindings = hasUnmodeledEffects(node)
    ? remapEffectBindingsToRaw(
        node.boundVariables,
        Array.isArray(rawEffects) ? rawEffects : undefined
      )
    : node.boundVariables
  const roundtripBindings: Record<string, string> = {}
  for (const [field, varId] of Object.entries(bindings)) {
    const variable = graph.variables.get(varId)
    if (!variable) continue
    const varGuid = varIdToGuid?.get(varId) ?? stringToGuid(varId)
    roundtripBindings[field] = guidToString(varGuid)
  }
  // An entry the node was imported with is dropped rather than emptied: nothing reads an
  // empty map, and writing one leaves the record in every file the node is exported to.
  node.pluginData = withPluginData(
    node.pluginData,
    PAIRDRAW_PLUGIN_DATA.boundVariables,
    Object.keys(roundtripBindings).length > 0 ? roundtripBindings : undefined
  )
  if (entries.length > 0) {
    nc.variableConsumptionMap = { entries }
    const bindings = mergeVariableConsumptionMaps(effectiveFigmaRawNodeFields(node), {
      parameterConsumptionMap: { entries }
    })
    // Component property references were written to the record before its bindings; a
    // record carries both in one map, so the bindings join them rather than replace them.
    const references = nc.parameterConsumptionMap
    Object.assign(
      nc,
      references
        ? mergeVariableConsumptionMaps(bindings, { parameterConsumptionMap: references })
        : bindings
    )
  }
}

/** Identity maps and caches one document shares across every node it serializes. */
export interface SceneNodeToKiwiOptions {
  nodeIdToGuid?: Map<string, GUID>
  fontDigestMap?: Map<string, Uint8Array>
  varIdToGuid?: Map<string, GUID>
  glyphBlobMap?: Map<string, number>
  blobIndexByHex?: Map<string, number>
  assignedGuidValues?: Set<string>
  runtime?: FigNodeChangeExportRuntime
  componentPropertyDefinitionsById?: ReadonlyMap<string, ComponentPropertyDefinition>
  modeIdToGuid?: Map<string, GUID>
  propertyIdToGuid?: Map<string, GUID>
  slotContentRecords?: KiwiNodeChange[]
  /** Plugin data a node is written with instead of its own, by node ID. */
  pluginDataOverrides?: ReadonlyMap<string, PluginDataEntry[]>
  recordOwners?: ReadonlyMap<string, string>
  orderKeys?: ReadonlyMap<string, string>
  writeChildren?: boolean
}

export function sceneNodeToKiwi(
  node: SceneNode,
  parentGuid: GUID,
  childIndex: number,
  localIdCounter: { value: number },
  graph: SceneGraph,
  blobs: Uint8Array[],
  options: SceneNodeToKiwiOptions = {}
): KiwiNodeChange[] {
  const {
    nodeIdToGuid,
    fontDigestMap,
    varIdToGuid,
    glyphBlobMap = new Map<string, number>(),
    blobIndexByHex,
    assignedGuidValues,
    runtime = EMPTY_EXPORT_RUNTIME,
    componentPropertyDefinitionsById = buildComponentPropIndex(graph),
    modeIdToGuid,
    propertyIdToGuid = new Map<string, GUID>(),
    slotContentRecords,
    pluginDataOverrides,
    recordOwners,
    orderKeys,
    writeChildren
  } = options
  // Raw paints retain library asset refs; effects use this map because their
  // Kiwi schema accepts only GUID-backed aliases.
  const assetRefToVarGuid = varIdToGuid ? buildAssetRefToVarGuidMap(graph, varIdToGuid) : undefined
  return sceneNodeToKiwiWithContext(node, parentGuid, childIndex, localIdCounter, {
    graph,
    blobs,
    blobIndexByHex,
    nodeIdToGuid,
    assignedGuidValues,
    fontDigestMap,
    glyphBlobMap,
    varIdToGuid,
    modeIdToGuid,
    assetRefToVarGuid,
    componentPropertyDefinitionsById,
    propertyIdToGuid,
    slotContentRecords,
    pluginDataOverrides,
    recordOwners,
    orderKeys,
    writeChildren,
    fractionalPosition,
    mapToFigmaType,
    fillToKiwiPaint,
    safeColor,
    computeExportTransform,
    serializeCornerRadii,
    serializeTextProps: (textNode, nc, textGraph, digests, textBlobs, glyphs) =>
      serializeTextProps(textNode, nc, textGraph, digests, textBlobs, glyphs, runtime),
    serializeLayoutProps: (layoutNode, nc) => serializeLayoutProps(layoutNode, nc, graph),
    serializeGridLayout: (layoutNode, nc, ownGuid, parent) =>
      serializeGridLayout(layoutNode, nc, ownGuid, parent, graph, fractionalPosition),
    serializeGeometry,
    serializeVariableBindings,
    sceneNodeToKiwi: sceneNodeToKiwiWithContext
  })
}

const IDENTITY_TRANSFORM = { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }

export function makeDocumentNodeChange(
  guid: GUID,
  documentColorSpace: 'srgb' | 'display-p3' = 'display-p3'
): NodeChange & Record<string, unknown> {
  return {
    guid,
    type: 'DOCUMENT',
    name: 'Document',
    visible: true,
    opacity: 1,
    phase: 'CREATED',
    transform: { ...IDENTITY_TRANSFORM },
    strokeWeight: DEFAULT_STROKE_WEIGHT,
    strokeAlign: 'CENTER',
    strokeJoin: 'MITER',
    documentColorProfile: documentColorSpace === 'display-p3' ? 'DISPLAY_P3' : 'SRGB'
  }
}

export function makeCanvasNodeChange(
  guid: GUID,
  parentGuid: GUID,
  position: string,
  name: string,
  extra?: Record<string, unknown>
): NodeChange & Record<string, unknown> {
  return {
    guid,
    parentIndex: { guid: parentGuid, position },
    type: 'CANVAS',
    name,
    visible: true,
    opacity: 1,
    phase: 'CREATED',
    transform: { ...IDENTITY_TRANSFORM },
    strokeWeight: DEFAULT_STROKE_WEIGHT,
    strokeAlign: 'CENTER',
    strokeJoin: 'MITER',
    pageType: 'DESIGN',
    ...extra
  }
}
