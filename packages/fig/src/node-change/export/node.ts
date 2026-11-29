import type { DerivedSymbolOverride } from '#fig/instance-overrides/types'
import { annotationToChange, measurementToChange } from '#fig/node-change/annotations'
import { hasUnmodeledEffects } from '#fig/node-change/plugin-data'
import { variableAlias } from '#fig/node-change/variable/bindings'
import { effectiveFigmaRawNodeFields, effectiveFigmaSourcePayload } from '#fig/source-metadata'
import { compact } from 'es-toolkit/array'

import type { Effect as KiwiEffect, NodeChange, VariableDataEntry } from '@pairdraw/kiwi/fig/codec'
import { stringToGuid } from '@pairdraw/kiwi/fig/guid'
import type {
  ComponentPropertyDefinition,
  ComponentPropertyReferenceField,
  Effect,
  LayoutGrid,
  NoiseEffectParams,
  SceneGraph,
  SceneNode,
  ShaderEffect,
  TextureEffectParams
} from '@pairdraw/scene-graph'
import { DEFAULT_STROKE_MITER_LIMIT, DEFAULT_STROKE_WEIGHT } from '@pairdraw/scene-graph/constants'
import { isShadowEffect } from '@pairdraw/scene-graph/effects'
import { isGeneratedFrame } from '@pairdraw/scene-graph/generated'
import { layoutGridCount } from '@pairdraw/scene-graph/layout'
import { siblingOrderKeys } from '@pairdraw/scene-graph/order-keys'
import { PAIRDRAW_PLUGIN_DATA, withPluginData } from '@pairdraw/scene-graph/plugin-data'
import type { Color, GUID, Matrix, Vector } from '@pairdraw/scene-graph/primitives'

/* eslint-disable max-lines */
import { bytesToHex } from '../bytes'
import { exportCanvasGuides } from '../canvas-guides'
import { snapshotInstanceGeometry } from '../instance/geometry'
import {
  applyExportSettingsPluginData,
  applyLibrarySourcePluginData,
  applyTextPathBoxPluginData,
  mergePluginData,
  serializePluginRelaunchData
} from '../plugin-data'
import {
  applyPrototypeDestination,
  applyPrototypeReactions,
  scrollBehaviorToFigma
} from '../prototype'
import { serializeNodeStatus } from '../status'
import {
  componentPropAssignment,
  componentPropertyValue,
  componentPropertyVariableValue
} from './assignments/values'
import {
  applyColorVariableBinding,
  createFillPaints,
  createStrokePaints,
  getOrCreateNodeGuid,
  exportedStyleReference,
  instanceGuidResolver,
  getOrCreatePropertyGuid,
  parseGuidOrNull,
  resolveInstanceComponentId,
  type KiwiNodeChange,
  type KiwiSymbolOverridePayload,
  type SceneNodeToKiwiContext
} from './context'
import { generatedFrameRecord, writesGeneratedFrame } from './generated'
import { applyMeshFillsPluginData } from './mesh'
import { mergeOverrides, serializeRuntimePropertyOverrides } from './override-claims'
import { applyReplacedLayersPluginData } from './replaced-layers'
import { exportedNode } from './resolved-bindings'
import { slotDefinitionFields } from './slots'
import { serializeText } from './text'

export type { KiwiNodeChange, SceneNodeToKiwiContext } from './context'

const siblingOrderKeyCache = new WeakMap<object, Map<string, { keyById: Map<string, string> }>>()

/**
 * A layer's `parentIndex.position`: its imported key where that still orders it after the
 * previous sibling, otherwise a key between its neighbours, so a round trip keeps the keys
 * Figma wrote instead of renumbering every sibling.
 *
 * Canvas children are excluded. Shared styles and variable records are written to the
 * internal canvas by other passes that continue the keys already there, and an imported
 * key would collide with them, so those keep the caller's running index.
 */
function exportOrderKey(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  childIndex: number
): string {
  const decided = context.orderKeys?.get(node.id)
  if (decided) return decided
  const parentId = node.parentId
  if (!parentId) return context.fractionalPosition(childIndex)
  const parent = context.graph.getNode(parentId)
  if (!parent || parent.type === 'CANVAS') return context.fractionalPosition(childIndex)
  let cache = siblingOrderKeyCache.get(context)
  if (!cache) {
    cache = new Map()
    siblingOrderKeyCache.set(context, cache)
  }
  let entry = cache.get(parentId)
  if (!entry) {
    const siblings = context.graph.getChildren(parentId).filter((child) => !child.internalOnly)
    const keys = siblingOrderKeys(siblings.map((sibling) => sibling.source.orderKey))
    // Keyed by id: this runs once per child, so a scan per child would cost the parent O(n²).
    entry = { keyById: new Map(siblings.map((sibling, index) => [sibling.id, keys[index]])) }
    cache.set(parentId, entry)
  }
  return entry.keyById.get(node.id) ?? context.fractionalPosition(childIndex)
}

type KiwiBooleanOperation = NonNullable<NodeChange['booleanOperation']>

function toKiwiBooleanOperation(operation: SceneNode['booleanOperation']): KiwiBooleanOperation {
  return operation === 'EXCLUDE' ? 'XOR' : (operation ?? 'UNION')
}

/** Resolve effect variable asset refs when the Kiwi effect schema requires GUID aliases. */
export function buildAssetRefToVarGuidMap(
  graph: SceneGraph,
  varIdToGuid: Map<string, GUID>
): Map<string, GUID> {
  const map = new Map<string, GUID>()
  for (const [varId, variable] of graph.variables) {
    if (!variable.key) continue
    const guid = varIdToGuid.get(varId) ?? stringToGuid(varId)
    map.set(variable.key, guid)
    if (variable.version) map.set(`${variable.key}@${variable.version}`, guid)
  }
  return map
}

function componentPropertyTypeForKiwi(type: string) {
  if (type === 'BOOLEAN') return 'BOOL'
  return type
}

function serializeVariableModes(
  node: SceneNode,
  variableIdToGuid?: Map<string, GUID>,
  modeIdToGuid?: Map<string, GUID>
): NonNullable<KiwiNodeChange['variableModeBySetMap']> | undefined {
  const entries = Object.entries(node.variableModes).flatMap(([collectionId, modeId]) => {
    const collectionGuid = variableIdToGuid?.get(collectionId) ?? parseGuidOrNull(collectionId)
    const modeGuid = modeIdToGuid?.get(modeId) ?? parseGuidOrNull(modeId)
    if (!collectionGuid || !modeGuid) return []
    return [{ variableSetID: { guid: collectionGuid }, variableModeID: modeGuid }]
  })
  return entries.length > 0 ? { entries } : undefined
}

function applyVariableModes(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  record: KiwiNodeChange
): void {
  const modes = serializeVariableModes(node, context.varIdToGuid, context.modeIdToGuid)
  if (modes) record.variableModeBySetMap = modes
}

const FIGMA_PAYLOAD_VARIABLE_MAP_FIELDS = new Set([
  'variableConsumptionMap',
  'parameterConsumptionMap'
])
const FIGMA_PAYLOAD_PAINT_VARIABLE_FIELDS = new Set(['colorVar', 'opacityVar'])

const SUPPORTED_VARIABLE_DATA_TYPES = new Set([
  'BOOLEAN',
  'FLOAT',
  'STRING',
  'ALIAS',
  'COLOR',
  'SYMBOL_ID',
  'TEXT_DATA',
  'PROP_REF'
])

interface FigmaPayloadVariableMap {
  entries?: unknown[]
}

interface FigmaPayloadVariableMapEntry {
  variableData?: { dataType?: string; value?: { propRefValue?: unknown } }
}

interface ColorVarCarrier {
  colorVar?: {
    value?: {
      alias?: {
        guid?: GUID
        assetRef?: { key: string; version?: string }
      }
    }
  }
}

function isFigmaPayloadVariableMap(value: unknown): value is FigmaPayloadVariableMap {
  return !!value && typeof value === 'object' && !Array.isArray(value) && 'entries' in value
}

function isFigmaPayloadVariableMapEntry(value: unknown): value is FigmaPayloadVariableMapEntry {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}

function isSupportedVariableMapEntry(value: unknown): boolean {
  if (!isFigmaPayloadVariableMapEntry(value)) return false
  const entry = value
  const dataType = entry.variableData?.dataType
  return (
    (typeof dataType === 'string' && SUPPORTED_VARIABLE_DATA_TYPES.has(dataType)) ||
    !!entry.variableData?.value?.propRefValue
  )
}

function isPropRefVariableMapEntry(value: unknown): boolean {
  if (!isFigmaPayloadVariableMapEntry(value)) return false
  const entry = value
  return entry.variableData?.dataType === 'PROP_REF' || !!entry.variableData?.value?.propRefValue
}

function materializeSafeVariableMap(
  value: unknown,
  blobs: Uint8Array[],
  options: MaterializeFigmaPayloadOptions,
  predicate: (value: unknown) => boolean
): unknown {
  if (!isFigmaPayloadVariableMap(value)) return undefined
  const entries = value.entries?.filter(predicate) ?? []
  if (entries.length === 0) return undefined
  return { entries: entries.map((entry) => materializeFigmaPayload(entry, blobs, options)) }
}

interface MaterializeFigmaPayloadOptions {
  blobIndexByHex?: Map<string, number>
  includePaintVariables?: boolean
  includeVariableMaps?: boolean
}

function materializeFigmaBlob(
  value: { __pairdrawFigmaBlob?: Uint8Array | Record<string, number> },
  blobs: Uint8Array[],
  options: MaterializeFigmaPayloadOptions
): number {
  const blob = value.__pairdrawFigmaBlob
  const bytes = blob instanceof Uint8Array ? blob : new Uint8Array(Object.values(blob ?? {}))
  const key = bytesToHex(bytes)
  const existing = options.blobIndexByHex?.get(key)
  if (existing !== undefined) return existing
  const index = blobs.length
  blobs.push(bytes)
  options.blobIndexByHex?.set(key, index)
  return index
}

function normalizeFigmaPayloadValue(key: string, value: unknown): unknown {
  if (key === 'stackCounterAlignItems' && value === 'STRETCH') return 'MIN'
  if (
    (key === 'stackJustify' ||
      key === 'stackPrimaryAlignItems' ||
      key === 'stackCounterAlign' ||
      key === 'stackCounterAlignItems') &&
    value === 'SPACE_EVENLY'
  ) {
    return 'SPACE_BETWEEN'
  }
  return value
}

function materializeFigmaPayload(
  value: unknown,
  blobs: Uint8Array[],
  options: MaterializeFigmaPayloadOptions = {}
): unknown {
  if (value instanceof Uint8Array) return value
  if (Array.isArray(value))
    return value.map((item) => materializeFigmaPayload(item, blobs, options))
  if (!value || typeof value !== 'object') return value
  if ('__pairdrawFigmaBlob' in value) {
    return materializeFigmaBlob(
      value as { __pairdrawFigmaBlob?: Uint8Array | Record<string, number> },
      blobs,
      options
    )
  }

  const materialized: Record<string, unknown> = {}
  for (const [key, child] of Object.entries(value)) {
    if (FIGMA_PAYLOAD_PAINT_VARIABLE_FIELDS.has(key) && !options.includePaintVariables) continue
    if (FIGMA_PAYLOAD_VARIABLE_MAP_FIELDS.has(key)) {
      const variableMap = materializeSafeVariableMap(
        child,
        blobs,
        options,
        options.includeVariableMaps ? isSupportedVariableMapEntry : isPropRefVariableMapEntry
      )
      if (variableMap !== undefined) materialized[key] = variableMap
      continue
    }
    materialized[key] = normalizeFigmaPayloadValue(
      key,
      materializeFigmaPayload(child, blobs, options)
    )
  }
  return materialized
}

/**
 * Fields that are ALWAYS set by explicit serialization and must NOT be
 * overwritten by rawNodeFields (which may contain stale Figma defaults).
 * rawNodeFields is a fallback for fields NOT covered by the explicit path.
 *
 * Additionally, applyRawFigmaNodeFields skips any key already present on `nc`,
 * so conditionally-set fields (fontVariations, derivedTextData, strokeJoin,
 * strokeWeight, miterLimit, etc.) are automatically protected when set.
 *
 * NOTE: fillGeometry, strokeGeometry, and vectorData are deliberately NOT
 * listed here. When nodeForGeometryExport suppresses explicit serialization
 * (because raw geometry exists), rawNodeFields must supply these fields.
 */
const RAW_FIELDS_OVERRIDE_BLOCKLIST = new Set([
  // Fields that are structurally dangerous if overwritten by stale raw data:
  'pageType',
  'derivedSymbolData',
  'derivedSymbolDataLayoutVersion',
  'sourceLibraryKey',
  'minSize',
  'maxSize',
  // Variable consumption maps: explicit serialization always sets these when
  // bindings exist, and our VARIABLE_BINDING_FIELDS mapping may produce different
  // kiwi field names than the original raw data for library variable references.
  'variableConsumptionMap',
  'parameterConsumptionMap'
])

/**
 * Resize reflowed this path-text node (glyphs regenerated, strokeGeometry
 * cleared). The raw strokeGeometry silhouettes are still at the pre-resize
 * size, so exporting them would paint stale full-size outlines.
 */
function isReflowedStrokedPathText(node: SceneNode): boolean {
  if (node.type !== 'TEXT' || node.textPathData === null) return false
  if ((node.derivedTextGlyphs?.length ?? 0) === 0 || node.textPathBox === null) return false
  if (node.strokeGeometry.length !== 0) return false
  // Only when the node has stroke paint but its baked silhouettes were
  // cleared by reflow (see resize.ts). Fill-only path text (no stroke paint,
  // so strokeGeometry is always empty) is untouched and keeps its raw
  // derivedTextData verbatim.
  //
  // This must key off live node.strokes, not rawNodeFields.strokeGeometry:
  // clearResizedRawGeometry (resize.ts) deletes that raw field on every
  // resize commit, so it's already gone by the time a reflowed node reaches
  // export and can never be used to detect reflow here.
  return node.strokes.length > 0
}

/**
 * An imported path-text node that was edited after import — moving/rotating
 * clears rawTransform (see clearEditedSourceMetadata), so the transform + size
 * are recomputed from the node's post-expand box (exportNodeTransform /
 * exportNodeSize). But the raw derivedTextData + baked silhouettes are still the
 * PRE-expand (un-shifted) payload — exporting them against the shifted box
 * re-triggers the import expand on reimport and drifts the node. Rebuild
 * derivedTextData from the live (shifted) glyphs and re-derive silhouettes,
 * exactly like the reflow path. rawTransform === null is the "edited" signal;
 * pristine nodes keep rawTransform and their raw payload verbatim.
 */
function isEditedPathText(node: SceneNode): boolean {
  return (
    node.type === 'TEXT' &&
    node.textPathData !== null &&
    // "Edited" = the raw transform no longer backs the node. Editing does not
    // clear source.fig.rawTransform directly; effectiveFigmaSourcePayload
    // derives it from source.editedFields, so ask that, not the raw field.
    effectiveFigmaSourcePayload(node).rawTransform === null &&
    (node.derivedTextGlyphs?.length ?? 0) > 0
  )
}

function applyRawFigmaNodeFields(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange
): void {
  let rawFields = effectiveFigmaRawNodeFields(node)
  if (isReflowedStrokedPathText(node) || isEditedPathText(node)) {
    // Strip before materializing so the stale blobs never enter the file:
    // silhouettes are re-derived from glyphs by Figma/reimport, and
    // derivedTextData was rebuilt from the reflowed glyphs by
    // serializeTextProps (raw would clobber the new positions).
    rawFields = { ...rawFields }
    delete rawFields.strokeGeometry
    delete rawFields.derivedTextData
  }
  const materialized = materializeFigmaPayload(rawFields, context.blobs, {
    blobIndexByHex: context.blobIndexByHex,
    includePaintVariables: true,
    includeVariableMaps: true
  }) as Partial<KiwiNodeChange>
  for (const key of Object.keys(materialized) as (keyof KiwiNodeChange)[]) {
    if (RAW_FIELDS_OVERRIDE_BLOCKLIST.has(String(key))) continue
    // For paint arrays on imported nodes, the raw NC data preserves the
    // original opacity/color.a split (e.g. opacity=0 for invisible strokes).
    // The scene model may lose this distinction for instance children whose
    // strokes are resolved from component overrides. Prefer the raw data,
    // except for a bound color: Figma draws the color a paint saves, so it
    // takes what its variable resolves to now.
    if ((key === 'fillPaints' || key === 'strokePaints') && node.source.id) {
      const paints = materialized[key]
      const current = key === 'fillPaints' ? node.fills : node.strokes
      nc[key] = paints?.map((paint, index) => {
        const field = `${key === 'fillPaints' ? 'fills' : 'strokes'}/${index}/color`
        const bound = applyColorVariableBinding(context, node, paint, field)
        const resolved = node.boundVariables[field] ? current[index] : undefined
        return resolved
          ? { ...bound, color: context.safeColor(resolved.color), opacity: resolved.opacity }
          : bound
      })
      continue
    }
    if (
      key === 'effects' &&
      node.source.id &&
      context.assetRefToVarGuid &&
      context.assetRefToVarGuid.size > 0
    ) {
      nc[key] = convertColorVarAssetRefs(materialized[key], context.assetRefToVarGuid)
      continue
    }
    if (key === 'derivedTextData' && node.source.id) {
      nc.derivedTextData = materialized.derivedTextData
      continue
    }
    if (key === 'textDecorationFillPaints' && node.source.id) {
      nc.textDecorationFillPaints = materialized.textDecorationFillPaints
      continue
    }
    // Skip any key already set on nc — explicit serialization takes priority
    if (key in nc) continue
    nc[key] = materialized[key]
  }
}

/** Convert asset refs only for payloads whose Kiwi schema rejects asset-ref aliases. */
function convertColorVarAssetRefs<T>(values: T, assetRefToVarGuid: Map<string, GUID>): T {
  if (!Array.isArray(values)) return values
  const converted = values.map((value: ColorVarCarrier) => {
    const colorVar = value.colorVar
    const alias = colorVar?.value?.alias
    if (!colorVar || !alias || alias.guid || !alias.assetRef?.key) return value
    const assetRef = alias.assetRef
    const lookupKey = assetRef.version ? `${assetRef.key}@${assetRef.version}` : assetRef.key
    const guid = assetRefToVarGuid.get(lookupKey) ?? assetRefToVarGuid.get(assetRef.key)
    if (!guid) return value
    return {
      ...value,
      colorVar: {
        ...colorVar,
        value: { ...colorVar.value, alias: { guid } }
      }
    }
  })
  return converted.some((value, index) => value !== values[index]) ? (converted as T) : values
}

function applyInstancePayload(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange,
  localIdCounter: { value: number }
): void {
  if (node.type !== 'INSTANCE' || !node.componentId) return
  const symbolID = getOrCreateNodeGuid(
    context,
    resolveInstanceComponentId(context, node.componentId),
    localIdCounter
  )
  if (symbolID) {
    const symbolData: Record<string, unknown> = { symbolID }
    const symbolOverrides: KiwiSymbolOverridePayload[] = []
    if (node.source.fig.symbolOverrides.length > 0) {
      symbolOverrides.push(
        ...(materializeFigmaPayload(node.source.fig.symbolOverrides, context.blobs, {
          blobIndexByHex: context.blobIndexByHex,
          includePaintVariables: true,
          includeVariableMaps: true
        }) as KiwiSymbolOverridePayload[])
      )
    }
    mergeOverrides(
      symbolOverrides,
      serializeRuntimePropertyOverrides(context, node, localIdCounter, (target) =>
        overridableNodeFields(context, target)
      )
    )
    if (symbolOverrides.length > 0) symbolData.symbolOverrides = symbolOverrides
    if (!Number.isFinite(node.componentScale) || node.componentScale <= 0)
      throw new Error('Invalid instance uniform scale')
    if (node.componentScale !== 1 || node.source.fig.uniformScaleFactor != null) {
      symbolData.uniformScaleFactor = node.componentScale
    }
    nc.symbolData = symbolData as KiwiNodeChange['symbolData']
  }
  if (
    node.source.fig.componentPropAssignments.length > 0 &&
    !node.source.editedFields.includes('componentPropertyAssignments')
  ) {
    nc.componentPropAssignments = materializeFigmaPayload(
      node.source.fig.componentPropAssignments,
      context.blobs,
      {
        blobIndexByHex: context.blobIndexByHex,
        includePaintVariables: true,
        includeVariableMaps: true
      }
    )
  }
  const retainedGeometry = materializeFigmaPayload(
    node.source.fig.derivedSymbolData,
    context.blobs,
    {
      blobIndexByHex: context.blobIndexByHex,
      includePaintVariables: true,
      includeVariableMaps: true
    }
  ) as DerivedSymbolOverride[]
  nc.derivedSymbolData = snapshotInstanceGeometry(
    context.graph,
    node,
    instanceGuidResolver(context, localIdCounter),
    retainedGeometry,
    (target) => ({
      // Figma gives a size of its own only to an instance inside an instance; other layers show
      // their component's size, so a size here would be a claim Figma drops. A text keeps the size
      // its characters laid it out to, which the reader sizes it with until it lays text out again.
      ...(target.type === 'INSTANCE' || target.type === 'TEXT'
        ? { size: exportNodeSize(target) }
        : {}),
      transform: exportNodeTransform(context, target)
    })
  )
  if (node.source.fig.derivedSymbolDataLayoutVersion != null) {
    nc.derivedSymbolDataLayoutVersion = node.source.fig.derivedSymbolDataLayoutVersion
  }
}

function componentPropertyPreferredValues(
  definition: ComponentPropertyDefinition,
  context: SceneNodeToKiwiContext
) {
  if (
    (definition.type === 'INSTANCE_SWAP' || definition.type === 'SLOT') &&
    definition.preferredValues?.length
  ) {
    return {
      instanceSwapValues: definition.preferredValues.map((value) => {
        const target = context.graph.getNode(value)
        const key = target?.componentKey || target?.sourceLibraryKey || value
        return { type: 'COMPONENT', key }
      })
    }
  }
  if (definition.type === 'VARIANT' && definition.variantOptions?.length) {
    return { stringValues: [...definition.variantOptions] }
  }
  return undefined
}

function componentPropertyNodeField(field: ComponentPropertyReferenceField): string {
  if (field === 'TEXT') return 'TEXT_DATA'
  if (field === 'INSTANCE_SWAP') return 'OVERRIDDEN_SYMBOL_ID'
  if (field === 'SLOT_CONTENT') return 'SLOT_CONTENT_ID'
  return 'VISIBLE'
}

export function buildComponentPropIndex(
  graph: SceneGraph
): ReadonlyMap<string, ComponentPropertyDefinition> {
  const definitions = new Map<string, ComponentPropertyDefinition>()
  for (const candidate of graph.getAllNodes()) {
    for (const definition of candidate.componentPropertyDefinitions) {
      if (!definitions.has(definition.id)) definitions.set(definition.id, definition)
    }
  }
  return definitions
}

function shouldSerializeRawBackedField(
  node: SceneNode,
  rawField: string,
  hasValue: boolean,
  alreadySerialized = false
): boolean {
  return hasValue && !(rawField in effectiveFigmaRawNodeFields(node)) && !alreadySerialized
}

interface ExportedPropertyReference {
  defID: GUID
  componentPropNodeField: string
}
interface ExportedParameterEntry {
  variableField?: string
  variableData?: {
    value: { propRefValue: { defId: GUID } }
    dataType: string
    resolvedDataType: string
  }
}
function mergeParameterBindings(nc: KiwiNodeChange): void {
  const parameters = nc.parameterConsumptionMap
  const entries = parameters?.entries ?? []
  const fields = new Set(entries.map((entry) => entry.variableField))
  const variables = nc.variableConsumptionMap?.entries ?? []
  if (!variables.length) return
  nc.parameterConsumptionMap = {
    entries: [...variables.filter((entry) => !fields.has(entry.variableField)), ...entries]
  }
}

function applyParameterReferences(nc: KiwiNodeChange, refs: ExportedPropertyReference[]): void {
  if (!refs.length) return
  const existing = nc.parameterConsumptionMap as { entries?: ExportedParameterEntry[] } | undefined
  const fields = new Set(refs.map((ref) => ref.componentPropNodeField))
  const entries = (existing?.entries ?? []).filter(
    (entry) => !fields.has(entry.variableField ?? '')
  )
  const types: Record<string, string> = {
    VISIBLE: 'BOOLEAN',
    TEXT_DATA: 'STRING',
    OVERRIDDEN_SYMBOL_ID: 'SYMBOL_ID',
    SLOT_CONTENT_ID: 'SLOT_CONTENT_ID'
  }
  for (const ref of refs)
    entries.push({
      variableField: ref.componentPropNodeField,
      variableData: {
        value: { propRefValue: { defId: ref.defID } },
        dataType: 'PROP_REF',
        resolvedDataType: types[ref.componentPropNodeField]
      }
    })
  nc.parameterConsumptionMap = { entries }
}

function applyComponentMetadata(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange,
  localIdCounter: { value: number }
): void {
  if (node.componentKey) nc.componentKey = node.componentKey
  if (node.sourceLibraryKey) nc.sourceLibraryKey = node.sourceLibraryKey
  const publishId = node.publishId ? parseGuidOrNull(node.publishId) : null
  const overrideKey = node.overrideKey ? parseGuidOrNull(node.overrideKey) : null
  if (publishId) nc.publishID = publishId
  if (overrideKey) nc.overrideKey = overrideKey
  if (node.sharedSymbolVersion) nc.sharedSymbolVersion = node.sharedSymbolVersion
  if (node.publishedVersion) nc.publishedVersion = node.publishedVersion
  if (writesPublishFlag(node)) nc.isPublishable = node.isPublishable
  if (node.type === 'COMPONENT' || node.isSymbolPublishable) {
    nc.isSymbolPublishable = node.isSymbolPublishable
  }
  if (node.isExposedInstance) nc.propsAreBubbled = true
  if (node.symbolDescription) nc.symbolDescription = node.symbolDescription
  if (node.symbolLinks.length > 0) nc.symbolLinks = structuredClone(node.symbolLinks)
  const componentPropDefs = node.componentPropertyDefinitions.map((def) => {
    const record: Record<string, unknown> = {
      id: getOrCreatePropertyGuid(context, def.id, localIdCounter),
      name: def.name,
      type: componentPropertyTypeForKiwi(def.type),
      preferredValues: componentPropertyPreferredValues(def, context)
    }
    if (def.type === 'SLOT') Object.assign(record, slotDefinitionFields(def))
    else {
      record.initialValue = componentPropertyValue(
        def.type,
        def.defaultValue,
        context,
        localIdCounter
      )
      record.varValue = componentPropertyVariableValue(
        def.type,
        def.defaultValue,
        context,
        localIdCounter
      )
    }
    if (def.description) record.description = def.description
    return record
  })
  if (shouldSerializeRawBackedField(node, 'componentPropDefs', componentPropDefs.length > 0)) {
    nc.componentPropDefs = componentPropDefs
  }

  const parameterRefs = node.componentPropertyReferences.map((ref) => ({
    defID: getOrCreatePropertyGuid(context, ref.propertyId, localIdCounter),
    componentPropNodeField: componentPropertyNodeField(ref.field)
  }))
  // Figma binds a slot frame only through its parameter map, never a legacy property ref.
  const componentPropRefs = parameterRefs.filter(
    (ref) => ref.componentPropNodeField !== 'SLOT_CONTENT_ID'
  )
  if (shouldSerializeRawBackedField(node, 'componentPropRefs', componentPropRefs.length > 0)) {
    nc.componentPropRefs = componentPropRefs
  }

  applyParameterReferences(nc, parameterRefs)
  const componentPropAssignments = compact(
    Object.entries(node.componentPropertyAssignments).map(([propertyId, value]) =>
      componentPropAssignment(context, node, propertyId, value, localIdCounter)
    )
  )
  if (
    shouldSerializeRawBackedField(
      node,
      'componentPropAssignments',
      componentPropAssignments.length > 0,
      Boolean(nc.componentPropAssignments)
    )
  ) {
    nc.componentPropAssignments = componentPropAssignments
  }

  const variantPropSpecs = node.variantPropSpecs.map((spec) => ({
    propDefId: getOrCreatePropertyGuid(context, spec.propDefId, localIdCounter),
    value: spec.value
  }))
  if (shouldSerializeRawBackedField(node, 'variantPropSpecs', variantPropSpecs.length > 0)) {
    nc.variantPropSpecs = variantPropSpecs
  }
}

/** Whether the node is still saved in the box Figma gave it, not in its own. */
function savedInFigmaBox(node: SceneNode): boolean {
  const payload = effectiveFigmaSourcePayload(node)
  return !!payload.rawSize && !!payload.rawTransform
}

function exportNodeSize(node: SceneNode): Vector {
  // rawSize and rawTransform are a matched pair describing the ORIGINAL Figma
  // box. Once the transform no longer backs the node, exportNodeTransform
  // recomputes it from node dims via computeExportTransform; pairing that with
  // an un-expanded rawSize disagrees about the box (for rotation, a different
  // centre) and the node drifts on reimport. Use rawSize only while the
  // transform still backs it.
  const { rawSize } = effectiveFigmaSourcePayload(node)
  return rawSize && savedInFigmaBox(node) ? { ...rawSize } : { x: node.width, y: node.height }
}

function exportNodeTransform(context: SceneNodeToKiwiContext, node: SceneNode): Matrix {
  const rawTransform = effectiveFigmaSourcePayload(node).rawTransform
  return rawTransform ? { ...rawTransform } : context.computeExportTransform(node)
}

function hasRawGeometryPayload(node: SceneNode): boolean {
  const rawNodeFields = effectiveFigmaRawNodeFields(node)
  return 'fillGeometry' in rawNodeFields || 'strokeGeometry' in rawNodeFields
}

function hasRawVectorPayload(node: SceneNode): boolean {
  return 'vectorData' in effectiveFigmaRawNodeFields(node)
}

/** The `.fig` name of each effect type the export writes. */
const KIWI_EFFECT_TYPE: Record<Exclude<Effect['type'], 'SHADER'>, KiwiEffect['type']> = {
  DROP_SHADOW: 'DROP_SHADOW',
  INNER_SHADOW: 'INNER_SHADOW',
  LAYER_BLUR: 'FOREGROUND_BLUR',
  BACKGROUND_BLUR: 'BACKGROUND_BLUR',
  FOREGROUND_BLUR: 'FOREGROUND_BLUR',
  NOISE: 'NOISE',
  TEXTURE: 'GRAIN'
}

/**
 * An effect as its record writes it, `.fig` naming a layer blur a foreground blur and a texture a
 * grain, with the fields only a noise or texture effect has.
 */
function figmaEffect(
  context: SceneNodeToKiwiContext,
  effect: Exclude<Effect, ShaderEffect>
): KiwiEffect {
  const base: KiwiEffect = {
    type: KIWI_EFFECT_TYPE[effect.type],
    color: context.safeColor(effect.color),
    visible: effect.visible,
    blendMode: effect.blendMode ?? 'NORMAL'
  }
  if (effect.type === 'NOISE') {
    return { ...base, ...kiwiNoiseFields(effect.noise, effect.color) }
  }
  if (effect.type === 'TEXTURE') {
    return { ...base, radius: effect.radius, ...kiwiTextureFields(effect.texture) }
  }
  return {
    ...base,
    offset: effect.offset,
    radius: effect.radius,
    spread: effect.spread,
    showShadowBehindNode: effect.showShadowBehindNode
  }
}

/** The alias Figma keeps on the effect itself for a FLOAT binding on that effect's field. */
function floatAlias(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  field: string
): VariableDataEntry | undefined {
  const variableId = node.boundVariables[field]
  if (!variableId) return undefined
  return {
    dataType: 'ALIAS',
    resolvedDataType: 'FLOAT',
    value: { alias: variableAlias(context.graph, variableId, context.varIdToGuid) }
  }
}

/** An effect's numeric bindings written where Figma looks for them, not only in plugin data. */
function withEffectVariableBindings(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  effect: KiwiEffect,
  index: number
): KiwiEffect {
  const colorVariableId = node.boundVariables[`effects/${index}/color`]
  const colorAlias = colorVariableId
    ? {
        dataType: 'ALIAS',
        resolvedDataType: 'COLOR',
        value: { alias: variableAlias(context.graph, colorVariableId, context.varIdToGuid) }
      }
    : undefined
  const radiusVar = floatAlias(context, node, `effects/${index}/radius`)
  // Spread, offset and colour belong to a shadow; a blur has none of those fields in Figma.
  const shadow = isShadowEffect(node.effects[index] ?? { type: 'NONE' })
  const colorVar = shadow ? colorAlias : undefined
  const spreadVar = shadow ? floatAlias(context, node, `effects/${index}/spread`) : undefined
  const xVar = shadow ? floatAlias(context, node, `effects/${index}/offsetX`) : undefined
  const yVar = shadow ? floatAlias(context, node, `effects/${index}/offsetY`) : undefined
  if (!colorVar && !radiusVar && !spreadVar && !xVar && !yVar) return effect
  return { ...effect, colorVar, radiusVar, spreadVar, xVar, yVar }
}

interface GridVariableAliases {
  numSectionsVar?: VariableDataEntry
  offsetVar?: VariableDataEntry
  sectionSizeVar?: VariableDataEntry
  gutterSizeVar?: VariableDataEntry
}

/** A grid's numeric bindings written where Figma looks for them. */
function withGridVariableBindings(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  grid: LayoutGrid,
  index: number
): ReturnType<typeof kiwiLayoutGrid> & GridVariableAliases {
  return {
    ...kiwiLayoutGrid(grid),
    numSectionsVar: floatAlias(context, node, `layoutGrids/${index}/count`),
    offsetVar: floatAlias(context, node, `layoutGrids/${index}/offset`),
    sectionSizeVar: floatAlias(context, node, `layoutGrids/${index}/sectionSize`),
    gutterSizeVar: floatAlias(context, node, `layoutGrids/${index}/gutterSize`)
  }
}

/**
 * A noise effect's grain as Figma writes it: a duotone's second colour, its first where it has
 * none as the renderer draws it, and a multitone's opacity.
 */
function kiwiNoiseFields(noise: NoiseEffectParams, color: Color): Partial<KiwiEffect> {
  const fields: Partial<KiwiEffect> = {
    noiseType: noise.noiseType,
    noiseSize: { ...noise.noiseSize },
    density: noise.density
  }
  if (noise.noiseType === 'DUOTONE') fields.secondaryColor = { ...(noise.secondaryColor ?? color) }
  if (noise.noiseType === 'MULTITONE') fields.opacity = noise.opacity ?? 1
  if (noise.seed !== undefined) fields.seed = noise.seed
  return fields
}

/** A texture's grain under the `.fig` names; its strength is the effect's `radius`. */
function kiwiTextureFields(texture: TextureEffectParams): Partial<KiwiEffect> {
  const fields: Partial<KiwiEffect> = {
    noiseSize: { ...texture.noiseSize },
    clipToShape: texture.clipToShape
  }
  if (texture.seed !== undefined) fields.seed = texture.seed
  return fields
}

function nodeForGeometryExport(node: SceneNode): SceneNode {
  if (!hasRawGeometryPayload(node) && !hasRawVectorPayload(node)) return node
  return {
    ...node,
    fillGeometry: hasRawGeometryPayload(node) ? [] : node.fillGeometry,
    strokeGeometry: hasRawGeometryPayload(node) ? [] : node.strokeGeometry,
    vectorNetwork: hasRawVectorPayload(node) ? null : node.vectorNetwork
  }
}

/**
 * A layout guide as the archive stores it: stripes along an axis or a grid, whichever shape it was
 * given in, Figma's plugin names (`COLUMNS`, `count`, `alignment`) or the archive's own.
 */
function kiwiLayoutGrid(grid: LayoutGrid): LayoutGrid {
  const rows = grid.pattern === 'ROWS' || (grid.pattern !== 'COLUMNS' && grid.axis === 'Y')
  return {
    type: grid.type ?? grid.alignment ?? 'STRETCH',
    axis: rows ? 'Y' : 'X',
    visible: grid.visible ?? true,
    numSections: layoutGridCount(grid),
    offset: grid.offset ?? 0,
    // Figma's new grid is 10 px, the size the plugin API reports for one without a size.
    sectionSize: grid.sectionSize ?? (grid.pattern === 'GRID' ? 10 : 0),
    gutterSize: grid.gutterSize ?? 0,
    color: grid.color ?? { r: 1, g: 0, b: 0, a: 0.1 },
    pattern: grid.pattern === 'GRID' ? 'GRID' : 'STRIPES'
  }
}

function applySharedStyleProps(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange
): void {
  const reference = (id: string) => exportedStyleReference(context, id)
  if (node.fillStyleId) nc.styleIdForFill = reference(node.fillStyleId)
  if (node.strokeStyleId) nc.styleIdForStrokeFill = reference(node.strokeStyleId)
  if (node.textStyleId) nc.styleIdForText = reference(node.textStyleId)
  if (node.effectStyleId) nc.styleIdForEffect = reference(node.effectStyleId)
  if (node.gridStyleId) nc.styleIdForGrid = reference(node.gridStyleId)
  if (node.layoutGrids.length > 0)
    nc.layoutGrids = node.layoutGrids.map((grid, index) =>
      withGridVariableBindings(context, node, grid, index)
    )
  if (node.guides.length > 0) nc.guides = exportCanvasGuides(node.guides)
}

/**
 * The dash a record writes: a layer's strokes draw with their own pattern, as they do with their
 * weight and alignment, and a layer without strokes keeps its pattern for the next stroke.
 */
function nodeDashPattern(node: SceneNode): number[] {
  if (node.strokes.length === 0) return node.dashPattern
  return node.strokes[0].dashPattern ?? []
}

/** Writes the dash the layer's strokes draw, and clears one the raw fields still carry. */
function applyDashPattern(
  nc: NodeChange,
  node: SceneNode,
  rawNodeFields: Record<string, unknown>
): void {
  const dashPattern = nodeDashPattern(node)
  if (dashPattern.length > 0 || 'dashPattern' in rawNodeFields) nc.dashPattern = dashPattern
}

/**
 * A frame's overflow scrolling as `scrollDirection`. Figma's default is no scrolling, and only a
 * frame-like layer scrolls; an edited overflow already hides the stale raw field.
 */
function applyOverflow(node: SceneNode, nc: KiwiNodeChange): void {
  const scrolls = node.type === 'FRAME' || node.type === 'COMPONENT' || node.type === 'INSTANCE'
  if (scrolls && node.overflowDirection !== 'NONE') nc.scrollDirection = node.overflowDirection
}

/**
 * A layer's scroll behavior as `scrollBehavior`. The default scrolls, so a record that says
 * otherwise only keeps the field when the layer was given one.
 */
function applyScrollBehavior(node: SceneNode, nc: KiwiNodeChange): void {
  if (node.scrollBehavior === 'SCROLLS') delete nc.scrollBehavior
  else nc.scrollBehavior = scrollBehaviorToFigma(node.scrollBehavior)
}

function applyNodeVisualProps(
  context: SceneNodeToKiwiContext,
  node: SceneNode,
  nc: KiwiNodeChange
): void {
  if (node.independentStrokeWeights) {
    nc.borderStrokeWeightsIndependent = true
    nc.borderTopWeight = node.borderTopWeight
    nc.borderRightWeight = node.borderRightWeight
    nc.borderBottomWeight = node.borderBottomWeight
    nc.borderLeftWeight = node.borderLeftWeight
  }

  if (node.fills.length > 0) nc.fillPaints = createFillPaints(context, node)

  context.serializeCornerRadii(node, nc)
  // Figma draws a polygon or star from its count and inner scale; its clipboard has no geometry.
  if (node.type === 'POLYGON' || node.type === 'STAR') nc.count = node.pointCount
  if (node.type === 'STAR') nc.starInnerScale = node.starInnerRadius

  // Figma has no shader effect, so exporting one would write a shadow it does not have.
  const effects = node.effects.flatMap((effect, index) =>
    effect.type === 'SHADER' ? [] : [{ effect, index, kiwii: figmaEffect(context, effect) }]
  )
  if (effects.length > 0 && !hasUnmodeledEffects(node)) {
    nc.effects = effects.map(({ kiwii, index }) =>
      withEffectVariableBindings(context, node, kiwii, index)
    )
  }

  if (node.type === 'TEXT') serializeText(context, node, nc)

  if (node.type !== 'VECTOR') nc.frameMaskDisabled = !node.clipsContent
  applyOverflow(node, nc)
  applyScrollBehavior(node, nc)
  applySharedStyleProps(context, node, nc)
  if (node.horizontalConstraint !== 'MIN') nc.horizontalConstraint = node.horizontalConstraint
  if (node.verticalConstraint !== 'MIN') nc.verticalConstraint = node.verticalConstraint
  if (node.strokeCap !== 'NONE') nc.strokeCap = node.strokeCap
  const rawNodeFields = effectiveFigmaRawNodeFields(node)
  if (node.strokeJoin !== 'MITER' || 'strokeJoin' in rawNodeFields) {
    nc.strokeJoin = node.strokeJoin
  }
  if (node.strokeMiterLimit !== DEFAULT_STROKE_MITER_LIMIT || 'miterLimit' in rawNodeFields) {
    nc.miterLimit = node.strokeMiterLimit
  }
  applyDashPattern(nc, node, rawNodeFields)
  if (node.arcData) {
    nc.arcData = {
      startingAngle: node.arcData.startingAngle,
      endingAngle: node.arcData.endingAngle,
      innerRadius: node.arcData.innerRadius
    }
  }
  if (!node.autoRename) nc.autoRename = false
}

/**
 * Import maps TEXT_PATH → TEXT. Re-emit Kiwi type 41 only while path fidelity
 * remains (materialized path data + baked glyphs). After an edit that cannot
 * reflow glyphs, invalidation clears the path data so export falls back to TEXT.
 */
function exportKiwiNodeType(node: SceneNode, context: SceneNodeToKiwiContext): string {
  const isPathText =
    node.textPathData !== null && node.type === 'TEXT' && (node.derivedTextGlyphs?.length ?? 0) > 0
  if (isPathText) return 'TEXT_PATH'
  // A generated frame that lost its template's layers is kept as a frame; see `writesGeneratedFrame`.
  if (isGeneratedFrame(node) && !writesGeneratedFrame(context, node)) return 'FRAME'
  return context.mapToFigmaType(node.type)
}

/**
 * The node a record is written from. Serializing writes plugin data onto the node it is given,
 * and the export reads the live document, so each record gets a copy that lives only while it is
 * written, carrying any plugin data the export renamed.
 */
function nodeToSerialize(context: SceneNodeToKiwiContext, source: SceneNode): SceneNode {
  const resolved = exportedNode(context, source)
  return {
    ...resolved,
    pluginData: context.pluginDataOverrides?.get(source.id) ?? resolved.pluginData
  }
}

/**
 * An instance writes its contents on its own record, as a generated frame writes its sublayers;
 * a caller may write a record alone.
 */
function exportedChildren(node: SceneNode, context: SceneNodeToKiwiContext): SceneNode[] {
  if (
    node.type === 'INSTANCE' ||
    writesGeneratedFrame(context, node) ||
    context.writeChildren === false
  ) {
    return []
  }
  return context.graph
    .getChildren(node.id)
    .filter((child) => !child.internalOnly && child.sharedStyleType === null)
}

/** Stroke geometry and lock state, which a layer's record and its instance claims both write. */
function applyNodeStateProps(node: SceneNode, nc: KiwiNodeChange): void {
  // With strokes, their geometry is the node's. Without, the node keeps its own weight and
  // alignment, written when set or when the source file carried them.
  if (node.strokes.length > 0) {
    nc.strokeWeight = node.strokes[0].weight
    nc.strokeAlign = node.strokes[0].align
  } else {
    const rawNodeFields = effectiveFigmaRawNodeFields(node)
    if (node.strokeWeight !== DEFAULT_STROKE_WEIGHT || 'strokeWeight' in rawNodeFields) {
      nc.strokeWeight = node.strokeWeight
    }
    // Kiwi reads a missing alignment as centered.
    if (node.strokeAlign !== 'CENTER' || 'strokeAlign' in rawNodeFields) {
      nc.strokeAlign = node.strokeAlign
    }
  }
  if (node.locked) nc.locked = true
}

/**
 * The style fields of a layer as its own record writes them, for the instance override claims
 * that carry them. Text is written without derived glyphs: a claim never carries them.
 */
export function overridableNodeFields(
  context: SceneNodeToKiwiContext,
  source: SceneNode
): KiwiNodeChange {
  const node = nodeToSerialize(context, source)
  const nc: KiwiNodeChange = {}
  if (node.blendMode !== 'PASS_THROUGH') nc.blendMode = node.blendMode
  applyNodeStateProps(node, nc)
  applyNodeVisualProps({ ...context, fontDigestMap: undefined }, node, nc)
  context.serializeLayoutProps(node, nc)
  applyVariableModes(context, node, nc)
  return nc
}

/**
 * A style record carries its publish flag both ways, as Figma writes it; a component only when set.
 */
function writesPublishFlag(node: SceneNode): boolean {
  return node.type === 'COMPONENT_SET' || node.isPublishable || node.sharedStyleType !== null
}

export function sceneNodeToKiwiWithContext(
  source: SceneNode,
  parentGuid: GUID,
  childIndex: number,
  localIdCounter: { value: number },
  context: SceneNodeToKiwiContext
): KiwiNodeChange[] {
  const node = nodeToSerialize(context, source)
  applyMeshFillsPluginData(node)
  const guid = getOrCreateNodeGuid(context, node.id, localIdCounter) ?? {
    sessionID: 1,
    localID: localIdCounter.value++
  }

  const strokePaints = createStrokePaints(context, node)

  const exportType = exportKiwiNodeType(node, context)

  const nc: KiwiNodeChange = {
    guid,
    parentIndex: {
      guid: parentGuid,
      position: exportOrderKey(context, node, childIndex)
    },
    type: exportType,
    name: node.name,
    visible: node.visible,
    opacity: node.opacity,
    phase: 'CREATED',
    size: exportNodeSize(node),
    transform: exportNodeTransform(context, node)
  }
  if (node.sharedStyleType) nc.styleType = node.sharedStyleType
  // Readers take a missing blend mode as pass-through, the layer default.
  if (node.blendMode !== 'PASS_THROUGH') nc.blendMode = node.blendMode
  if (node.type === 'GROUP') {
    nc.resizeToFit = true
  }
  applyNodeStateProps(node, nc)
  applyNodeVisualProps(context, node, nc)
  applyComponentMetadata(context, node, nc, localIdCounter)
  applyInstancePayload(context, node, nc, localIdCounter)
  applyReplacedLayersPluginData(context, node, localIdCounter)
  if (node.type === 'COMPONENT_SET' || node.type === 'SCRIPT')
    node.pluginData = withPluginData(node.pluginData, PAIRDRAW_PLUGIN_DATA.nodeType, node.type)
  if (nc.type === 'CANVAS') nc.pageType = 'DESIGN'
  if (node.type === 'BOOLEAN_OPERATION')
    nc.booleanOperation = toKiwiBooleanOperation(node.booleanOperation)
  if (strokePaints.length > 0) nc.strokePaints = strokePaints

  context.serializeLayoutProps(node, nc)
  context.serializeGridLayout(node, nc, guid, parentGuid)
  context.serializeGeometry(nodeForGeometryExport(node), nc, context.blobs)
  context.serializeVariableBindings(node, nc, context.graph, context.varIdToGuid)
  mergeParameterBindings(nc)
  // Before the raw pass: an explicit record keeps the raw payload from overwriting it.
  applyPrototypeReactions(context, node, nc, localIdCounter)
  if (node.annotations.length > 0) nc.annotations = node.annotations.map(annotationToChange)
  if (node.measurements.length > 0) {
    nc.measurements = node.measurements.map((measurement) =>
      measurementToChange(measurement, (id) => context.nodeIdToGuid?.get(id) ?? stringToGuid(id))
    )
  }
  applyRawFigmaNodeFields(context, node, nc)
  applyPrototypeDestination(context, node, nc)
  applyVariableModes(context, node, nc)

  applyExportSettingsPluginData(node)
  applyLibrarySourcePluginData(node)
  serializeNodeStatus(node, nc)
  applyTextPathBoxPluginData(node, savedInFigmaBox(node))
  const pluginData = mergePluginData(node.pluginData)
  if (pluginData.length > 0) nc.pluginData = pluginData
  if (node.pluginRelaunchData.length > 0) {
    nc.pluginRelaunchData = serializePluginRelaunchData(node.pluginRelaunchData)
  }

  const result: KiwiNodeChange[] = [generatedFrameRecord(context, node, nc) ?? nc]
  const children = exportedChildren(node, context)
  for (let i = 0; i < children.length; i++) {
    result.push(...context.sceneNodeToKiwi(children[i], guid, i, localIdCounter, context))
  }
  return result
}
