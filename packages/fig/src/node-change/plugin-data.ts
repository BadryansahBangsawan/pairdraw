import { omit } from 'es-toolkit/object'

import type { NodeChange, PluginData, PluginRelaunchData } from '@pairdraw/kiwi/fig/codec'
import { guidToString } from '@pairdraw/kiwi/fig/guid'
import type {
  ExportSetting,
  PluginDataEntry,
  PluginRelaunchDataEntry,
  SceneNode
} from '@pairdraw/scene-graph'
import type { ExportFormatId } from '@pairdraw/scene-graph/export-format'
import { clampExportScale } from '@pairdraw/scene-graph/export-scale'
import {
  hasPluginData,
  PAIRDRAW_PLUGIN_DATA,
  PAIRDRAW_PLUGIN_ID,
  withPluginData,
  type PluginDataField,
  type StoredMeshFill
} from '@pairdraw/scene-graph/plugin-data'
import type { Rect } from '@pairdraw/scene-graph/primitives'
import { paintBindingTarget } from '@pairdraw/scene-graph/variables'

import { readEffectiveFigmaRawField } from '../source-metadata'
import { modeledEffectIndexes } from './paint'
import {
  resolveVariableConsumptionEntry,
  variableConsumptionEntries,
  VARIABLE_BINDING_FIELDS_INVERSE,
  referencesVariable
} from './variable/bindings'

const { boundVariables, exportSettings, librarySource, meshFills, textPathBox } =
  PAIRDRAW_PLUGIN_DATA

const NATIVE_EXPORT_FORMATS: Record<string, ExportFormatId> = {
  PNG: 'png',
  JPEG: 'jpg',
  SVG: 'svg',
  PDF: 'pdf'
}

/** A Pairdraw plugin-data value on a record read from a `.fig` file. */
export function readNodeChangePluginData<T>(
  nc: Pick<NodeChange, 'pluginData'>,
  field: PluginDataField<T>
): T | undefined {
  return field.decode(
    nc.pluginData?.find((entry) => entry.pluginID === PAIRDRAW_PLUGIN_ID && entry.key === field.key)
      ?.value
  )
}

export function applyExportSettingsPluginData(
  node: Pick<SceneNode, 'exportSettings' | 'pluginData' | 'source'>
): void {
  if (node.exportSettings.length === 0) return
  if (
    !hasPluginData(node.pluginData, exportSettings) &&
    Array.isArray(readEffectiveFigmaRawField(node, 'exportSettings'))
  ) {
    return
  }
  node.pluginData = withPluginData(node.pluginData, exportSettings, node.exportSettings)
}

/**
 * textPathBox is Pairdraw-only state (the node-local rect the TEXT_PATH
 * layout path maps onto, after import-time box expansion and resize scaling).
 * The Kiwi schema has no home for it, and reconstructing it from an expanded,
 * resized node is ambiguous — persist it as plugin data so save/reopen keeps
 * reflow anchored correctly. A node still saved in its Figma box gets none: the
 * reader rebuilds the box from that, and this one, in the expanded node's
 * coordinates, would shift the path off the lettering a second time.
 */
export function applyTextPathBoxPluginData(
  node: {
    textPathBox: Rect | null
    pluginData: PluginDataEntry[]
  },
  savedInFigmaBox: boolean
): void {
  if (!node.textPathBox) return
  node.pluginData = withPluginData(
    node.pluginData,
    textPathBox,
    savedInFigmaBox ? undefined : node.textPathBox
  )
}

export function extractTextPathBox(nc: NodeChange): Rect | null {
  return readNodeChangePluginData(nc, textPathBox) ?? null
}

/** Mesh paints a record carries as a solid fallback, with their grids in plugin data. */
export function extractMeshFills(nc: NodeChange): StoredMeshFill[] {
  return readNodeChangePluginData(nc, meshFills) ?? []
}

/** A binding on an effect, keyed by the effect's position: `effects/0/radius`. */
const EFFECT_BINDING = /^effects\/(\d+)\/(.+)$/

/**
 * Bindings once the effects the scene graph models stand in for the file's own: a binding keeps
 * the position its effect has among the modeled ones, and a binding on an effect the scene graph
 * leaves out, such as a repeat, goes with it. Every other binding passes through.
 */
export function remapEffectBindings(
  bindings: Record<string, string>,
  effects: readonly unknown[] | undefined
): Record<string, string> {
  if (!effects) return bindings
  const modeled = modeledEffectIndexes(effects)
  return moveEffectBindings(bindings, (index) => modeled[index] ?? undefined)
}

/**
 * `bindings` with each effect binding moved to the index `move` gives its effect's index, and
 * left out where it gives none. Every other binding passes through.
 */
function moveEffectBindings(
  bindings: Record<string, string>,
  move: (index: number) => number | undefined
): Record<string, string> {
  const remapped: Record<string, string> = {}
  for (const [field, variableId] of Object.entries(bindings)) {
    const match = EFFECT_BINDING.exec(field)
    if (!match) {
      remapped[field] = variableId
      continue
    }
    const index = move(Number(match[1]))
    if (index === undefined) continue
    remapped[`effects/${index}/${match[2]}`] = variableId
  }
  return remapped
}

/**
 * Bindings back at the positions a record's own effects have, for a record written from its raw
 * payload: a binding on a modeled effect moves to the index that effect has in the record, and a
 * binding whose effect is not in the record is left out.
 */
export function remapEffectBindingsToRaw(
  bindings: Record<string, string>,
  effects: readonly unknown[] | undefined
): Record<string, string> {
  if (!effects) return bindings
  const rawOfModeled = new Map<number, number>()
  modeledEffectIndexes(effects).forEach((modeled, raw) => {
    if (modeled !== null) rawOfModeled.set(modeled, raw)
  })
  return moveEffectBindings(bindings, (index) => rawOfModeled.get(index))
}

/**
 * Whether a record keeps an effect the scene graph does not model, so an export writes the
 * record's own effect list instead of the modeled one.
 */
export function hasUnmodeledEffects(node: SceneNode): boolean {
  const effects = readEffectiveFigmaRawField(node, 'effects')
  return Array.isArray(effects) && modeledEffectIndexes(effects).some((index) => index === null)
}

export function extractBoundVariables(nc: NodeChange): Record<string, string> {
  let bindings = readNodeChangePluginData(nc, boundVariables) ?? {}
  // Each paint carries its colour's alias. An instance's copy pairs its component's plugin data
  // with paints an override set, so the plugin data can name a binding those paints dropped.
  const decidedByPaints = (field: string) => {
    const list = paintBindingTarget(field)?.list
    return list === 'fills'
      ? nc.fillPaints !== undefined
      : list === 'strokes' && nc.strokePaints !== undefined
  }
  bindings = Object.fromEntries(
    Object.entries(bindings).filter(([field]) => !decidedByPaints(field))
  )
  for (const entry of variableConsumptionEntries(nc)) {
    const binding = resolveVariableConsumptionEntry(entry)
    if (binding) bindings[binding.field] = binding.variableId
    else if (entry.variableField && !referencesVariable(entry.variableData?.dataType)) {
      const field = VARIABLE_BINDING_FIELDS_INVERSE[entry.variableField]
      if (field) bindings = omit(bindings, [field])
    }
  }
  nc.fillPaints?.forEach((paint, i) => {
    const variableGuid = paint.colorVar?.value?.alias?.guid
    if (variableGuid) bindings[`fills/${i}/color`] = guidToString(variableGuid)
  })
  nc.strokePaints?.forEach((paint, i) => {
    const variableGuid = paint.colorVar?.value?.alias?.guid
    if (variableGuid) bindings[`strokes/${i}/color`] = guidToString(variableGuid)
  })
  bindings = remapEffectBindings(bindings, nc.effects)
  // Figma keeps effect and grid bindings on the item itself. When it changed one there, that
  // field decides, even if our plugin-data map still names another variable.
  addNativeEffectBindings(nc.effects, bindings)
  addNativeGridBindings(nc.layoutGrids, bindings)
  return bindings
}

function aliasGuid(data: unknown): string | null {
  const guid = (data as { value?: { alias?: { guid?: unknown } } } | null)?.value?.alias?.guid
  return guid ? guidToString(guid as Parameters<typeof guidToString>[0]) : null
}

/** Figma's per-effect aliases, at the positions the scene graph models. */
function addNativeEffectBindings(
  effects: readonly unknown[] | undefined,
  bindings: Record<string, string>
): void {
  if (!effects) return
  const modeled = modeledEffectIndexes(effects)
  effects.forEach((effect, rawIndex) => {
    const index = modeled[rawIndex]
    if (index === null || index === undefined) return
    const fields = effect as {
      radiusVar?: unknown
      spreadVar?: unknown
      xVar?: unknown
      yVar?: unknown
    } | null
    const aliases: [unknown, string][] = [
      [(fields as { colorVar?: unknown } | null)?.colorVar, 'color'],
      [fields?.radiusVar, 'radius'],
      [fields?.spreadVar, 'spread'],
      [fields?.xVar, 'offsetX'],
      [fields?.yVar, 'offsetY']
    ]
    for (const [data, field] of aliases) {
      const guid = aliasGuid(data)
      if (guid) bindings[`effects/${index}/${field}`] = guid
    }
  })
}

/** Figma's per-grid aliases: the count, offset, section size and gutter it binds. */
function addNativeGridBindings(
  grids: readonly unknown[] | undefined,
  bindings: Record<string, string>
): void {
  if (!grids) return
  grids.forEach((grid, index) => {
    const fields = grid as {
      numSectionsVar?: unknown
      offsetVar?: unknown
      sectionSizeVar?: unknown
      gutterSizeVar?: unknown
    } | null
    const aliases: [unknown, string][] = [
      [fields?.numSectionsVar, 'count'],
      [fields?.offsetVar, 'offset'],
      [fields?.sectionSizeVar, 'sectionSize'],
      [fields?.gutterSizeVar, 'gutterSize']
    ]
    for (const [data, field] of aliases) {
      const guid = aliasGuid(data)
      if (guid) bindings[`layoutGrids/${index}/${field}`] = guid
    }
  })
}

function mapNativeImageType(imageType: unknown): ExportFormatId | null {
  if (typeof imageType === 'string') return NATIVE_EXPORT_FORMATS[imageType] ?? null
  if (imageType === 0) return 'png'
  if (imageType === 1) return 'jpg'
  if (imageType === 2) return 'svg'
  if (imageType === 3) return 'pdf'
  return null
}

function extractNativeConstraintScale(constraint: unknown): number {
  if (!constraint || typeof constraint !== 'object' || Array.isArray(constraint)) return 1
  const type = (constraint as { type?: unknown }).type
  if (type !== 'CONTENT_SCALE' && type !== 0) return 1
  const value = (constraint as { value?: unknown }).value
  // Clamp native CONTENT_SCALE too: malformed .fig data can carry huge multipliers.
  return typeof value === 'number' && Number.isFinite(value) ? clampExportScale(value) : 1
}

export function extractExportSettings(nc: NodeChange): ExportSetting[] {
  const pluginSettings = readNodeChangePluginData(nc, exportSettings)
  if (pluginSettings) return pluginSettings

  return (nc.exportSettings ?? []).flatMap((entry): ExportSetting[] => {
    if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return []
    const format = mapNativeImageType((entry as { imageType?: unknown }).imageType)
    if (!format) return []
    return [
      {
        scale: extractNativeConstraintScale((entry as { constraint?: unknown }).constraint),
        format
      }
    ]
  })
}

export function extractPluginData(nc: NodeChange): PluginDataEntry[] {
  return (nc.pluginData ?? []).map((entry) => ({
    pluginId: entry.pluginID,
    key: entry.key,
    value: entry.value
  }))
}

export function extractLibrarySource(nc: NodeChange): SceneNode['librarySource'] {
  return readNodeChangePluginData(nc, librarySource) ?? null
}

export function applyLibrarySourcePluginData(node: SceneNode): void {
  node.pluginData = withPluginData(node.pluginData, librarySource, node.librarySource ?? undefined)
}

export function extractPluginRelaunchData(nc: NodeChange): PluginRelaunchDataEntry[] {
  return (nc.pluginRelaunchData ?? []).map((entry) => ({
    pluginId: entry.pluginID,
    command: entry.command,
    message: entry.message,
    isDeleted: entry.isDeleted
  }))
}

export function mergePluginData(pluginData: PluginDataEntry[]): PluginData[] {
  return pluginData.map((entry) => ({
    pluginID: entry.pluginId,
    key: entry.key,
    value: entry.value
  }))
}

export function serializePluginRelaunchData(
  entries: PluginRelaunchDataEntry[]
): PluginRelaunchData[] {
  return entries.map((entry) => ({
    pluginID: entry.pluginId,
    command: entry.command,
    message: entry.message,
    isDeleted: entry.isDeleted
  }))
}
