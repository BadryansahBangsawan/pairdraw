/**
 * Parity driver for slice S5 part 1 of the Rust SceneGraph: the graph- and node-taking exports of
 * `plugin-data/`, `statuses/`, `design-memory/`, `behaviours/`, `icons/`, `color/okhcl.ts` and
 * `figjam/`, as ops on
 * top of every S1 op (`runGraphScriptWith` in `core.ts`).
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
import { behaviourOwner, readBehaviour, withBehaviour } from '../../../packages/scene-graph/src/behaviours/model.ts'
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
  getStrokeOkHCL
} from '../../../packages/scene-graph/src/color/okhcl.ts'
import { figJamLineStyle } from '../../../packages/scene-graph/src/figjam/palette.ts'
import { figJamTextSize, figJamTypeface } from '../../../packages/scene-graph/src/figjam/text.ts'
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
import type { PluginDataEntry, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { encode } from './core/codec.ts'
import { InvalidOpError, num, runGraphScriptWith, text, textList, type ExtraOps, type Op } from './core.ts'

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
  'iconTint'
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
    default:
      return undefined
  }
}

/** Runs `script` with every S1 op plus this slice's; see the file comment and `core.ts`. */
export function runFeaturesScript(script: string): string {
  return runGraphScriptWith(script, featureOps)
}
