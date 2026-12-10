/**
 * Parity driver for the `.fig` package's SceneGraph-taking exports (`packages/fig`): chains
 * `runGraphScriptWith` with `instanceOps` (S4/S6) and `variableOps` (S3) plus 21 named `fn` ops
 * for `packages/fig`'s graph-taking functions. The Rust counterpart is `rust/fig-graph-rs` over
 * `rust/shared/fig-graph`.
 */
import { applyDocumentLayoutBindings } from '../../../packages/fig/src/document/bindings/layout.ts'
import { applyDocumentPaintBindings } from '../../../packages/fig/src/document/bindings/paint.ts'
import { applyDocumentValueBindings } from '../../../packages/fig/src/document/bindings/values.ts'
import { applyDocumentMetadata } from '../../../packages/fig/src/document/metadata.ts'
import {
  linkComponentPropertyValues,
  resolveVariantPropertyValues
} from '../../../packages/fig/src/document/component/values.ts'
import { syncInstancesOfReplacingComponents } from '../../../packages/fig/src/document/replaced-layers.ts'
import {
  reconcileLiveComponentEdits,
  syncSourceLayers
} from '../../../packages/fig/src/instance-overrides/live-component-edits.ts'
import type { MaterializedInstance } from '../../../packages/fig/src/instance-overrides/materialize-instance.ts'
import type { DerivedSymbolOverride } from '../../../packages/fig/src/instance-overrides/types.ts'
import type { KiwiNodeChange } from '../../../packages/fig/src/node-change/export/context.ts'
import {
  fillsOwnSizingAxis,
  type OwnSizingField
} from '../../../packages/fig/src/node-change/export/fill-sizing.ts'
import {
  buildAssetRefToVarGuidMap,
  buildComponentPropIndex
} from '../../../packages/fig/src/node-change/export/node.ts'
import { exportedNode } from '../../../packages/fig/src/node-change/export/resolved-bindings.ts'
import { relinkConnectorEnds } from '../../../packages/fig/src/node-change/generated/connector.ts'
import {
  definitionSource,
  instanceExportAddress,
  snapshotInstanceGeometry
} from '../../../packages/fig/src/node-change/instance/geometry.ts'
import { linkImportedInstanceChildren } from '../../../packages/fig/src/node-change/instance/linkage/index.ts'
import {
  exportedVariableConsumptionEntries,
  overrideVariableBindingEntry,
  textRunVariableEntries,
  variableAlias,
  variableBindingEntry
} from '../../../packages/fig/src/node-change/variable/bindings.ts'
import type { NodeChange } from '../../../packages/kiwi/src/fig/codec.ts'
import { stringToGuid } from '../../../packages/kiwi/src/fig/guid.ts'
import type { GUID } from '../../../packages/kiwi/src/fig/types.ts'
import type { CharacterStyleOverride, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { decode, encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  encodeNode,
  optionalBool,
  optionalText,
  runGraphScriptWith,
  text,
  textList
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { canonicalNodeFields } from '../scene-graph/types/check.ts'
import { variableOps } from '../scene-graph/variables.ts'

function nodeOf(graph: Parameters<ExtraOps>[2]['graph'], op: Op, key: string): SceneNode {
  const id = text(op, key)
  const node = graph.getNode(id)
  if (!node) throw new InvalidOpError('no such node')
  return node
}

function nodeList(graph: Parameters<ExtraOps>[2]['graph'], op: Op, key: string): SceneNode[] {
  return textList(op, key).map((id) => {
    const node = graph.getNode(id)
    if (!node) throw new InvalidOpError('no such node')
    return node
  })
}

function nullableText(op: Op, key: string): string | null {
  const value = op[key]
  if (value === null || value === undefined) return null
  if (typeof value !== 'string') throw new InvalidOpError(`"${key}" must be a string or null`)
  return value
}

function optionalNum(op: Op, key: string): number | undefined {
  const value = op[key]
  if (value === undefined) return undefined
  const decoded = decode(value)
  if (typeof decoded !== 'number') throw new InvalidOpError(`"${key}" must be a number`)
  return decoded
}

function readGuid(value: unknown, label: string): GUID {
  if (!isRecord(value) || typeof value.sessionID !== 'number' || typeof value.localID !== 'number') {
    throw new InvalidOpError(`${label} must be {sessionID, localID}`)
  }
  return { sessionID: value.sessionID, localID: value.localID }
}

function optionalGuidMap(op: Op, key: string): Map<string, GUID> | undefined {
  const raw = op[key]
  if (raw === undefined) return undefined
  if (!isRecord(raw)) throw new InvalidOpError(`"${key}" must be an object`)
  const out = new Map<string, GUID>()
  for (const [id, entry] of Object.entries(raw)) {
    out.set(id, readGuid(decode(entry), `"${key}.${id}"`))
  }
  return out
}

function guidMap(op: Op, key: string): Map<string, GUID> {
  return optionalGuidMap(op, key) ?? new Map()
}

function stringMap(op: Op, key: string, required: boolean): Map<string, string> | undefined {
  const raw = op[key]
  if (raw === undefined) {
    if (required) throw new InvalidOpError(`"${key}" must be an object`)
    return undefined
  }
  if (!isRecord(raw)) throw new InvalidOpError(`"${key}" must be an object`)
  const out = new Map<string, string>()
  for (const [k, v] of Object.entries(raw)) {
    if (typeof v !== 'string') throw new InvalidOpError(`"${key}.${k}" must be a string`)
    out.set(k, v)
  }
  return out
}

function numberMap(op: Op, key: string): Map<string, number> {
  const raw = op[key]
  const out = new Map<string, number>()
  if (raw === undefined) return out
  if (!isRecord(raw)) throw new InvalidOpError(`"${key}" must be an object`)
  for (const [k, v] of Object.entries(raw)) {
    const decoded = decode(v)
    if (typeof decoded !== 'number') throw new InvalidOpError(`"${key}.${k}" must be a number`)
    out.set(k, decoded)
  }
  return out
}

function optionalTextSet(op: Op, key: string): Set<string> | undefined {
  if (op[key] === undefined) return undefined
  return new Set(textList(op, key))
}

function makeResolver(op: Op): (id: string) => GUID | undefined {
  const mode = op.resolver ?? 'map'
  if (mode !== 'map' && mode !== 'parse' && mode !== 'mapOrParse') {
    throw new InvalidOpError('"resolver" must be "map", "parse", or "mapOrParse"')
  }
  const guids = guidMap(op, 'guids')
  if (mode === 'parse') return (id) => stringToGuid(id)
  if (mode === 'mapOrParse') return (id) => guids.get(id) ?? stringToGuid(id)
  return (id) => guids.get(id)
}

function makeGeometry(
  op: Op
): (node: SceneNode) => Pick<DerivedSymbolOverride, 'size' | 'transform'> {
  const mode = op.geometry ?? 'box'
  if (mode !== 'box') {
    throw new InvalidOpError('"geometry" must be "box"')
  }
  return (node) => ({
    size: { x: node.width, y: node.height },
    transform: { m00: 1, m01: 0, m02: node.x, m10: 0, m11: 1, m12: node.y }
  })
}

function objectArray<T>(op: Op, key: string, required: boolean): T[] {
  const raw = op[key]
  if (raw === undefined) {
    if (required) throw new InvalidOpError(`"${key}" must be an array`)
    return []
  }
  if (!Array.isArray(raw)) throw new InvalidOpError(`"${key}" must be an array`)
  return raw.map((item, i) => {
    const decoded = decode(item)
    if (!isRecord(decoded)) throw new InvalidOpError(`"${key}[${i}]" must be an object`)
    return decoded as T
  })
}

function plainObject<T>(op: Op, key: string): T {
  const raw = op[key]
  const decoded = decode(raw)
  if (!isRecord(decoded)) throw new InvalidOpError(`"${key}" must be an object`)
  return decoded as T
}

function optionalPlainObject<T>(op: Op, key: string): T | undefined {
  const raw = op[key]
  if (raw === undefined || raw === null) return undefined
  const decoded = decode(raw)
  if (!isRecord(decoded)) throw new InvalidOpError(`"${key}" must be an object`)
  return decoded as T
}

const figOps: ExtraOps = (name, op, run) => {
  switch (name) {
    // Wave 1: layout sizing, export index, connector relink, instance geometry
    case 'fillsOwnSizingAxis': {
      const node = nodeOf(run.graph, op, 'id')
      const field = text(op, 'field')
      if (field !== 'stackPrimarySizing' && field !== 'stackCounterSizing') {
        throw new InvalidOpError('"field" must be "stackPrimarySizing" or "stackCounterSizing"')
      }
      return encode(fillsOwnSizingAxis(run.graph, node, field as OwnSizingField))
    }
    case 'buildComponentPropIndex': {
      const index = buildComponentPropIndex(run.graph)
      return canonicalNodeFields({ componentPropertyDefinitions: [...index.values()] })
    }
    case 'relinkConnectorEnds': {
      const records = objectArray<KiwiNodeChange>(op, 'records', true)
      const nodeIdToGuid = guidMap(op, 'nodeIdToGuid')
      relinkConnectorEnds(records, run.graph, nodeIdToGuid)
      return encode(records)
    }
    case 'definitionSource': {
      const id = nullableText(op, 'id')
      return encode(definitionSource(run.graph, id))
    }
    case 'instanceExportAddress': {
      const owner = nodeOf(run.graph, op, 'ownerId')
      const target = nodeOf(run.graph, op, 'targetId')
      const resolveGuid = makeResolver(op)
      return encode(instanceExportAddress(run.graph, owner, target, resolveGuid))
    }
    case 'snapshotInstanceGeometry': {
      const owner = nodeOf(run.graph, op, 'ownerId')
      const resolveGuid = makeResolver(op)
      const retained = objectArray<DerivedSymbolOverride>(op, 'retained', false)
      const geometry = makeGeometry(op)
      return encode(snapshotInstanceGeometry(run.graph, owner, resolveGuid, retained, geometry))
    }

    // Wave 2: variables & bindings
    case 'buildAssetRefToVarGuidMap': {
      const varIdToGuid = guidMap(op, 'varIdToGuid')
      return encode(buildAssetRefToVarGuidMap(run.graph, varIdToGuid))
    }
    case 'variableAlias': {
      const variableId = text(op, 'variableId')
      const ids = optionalGuidMap(op, 'ids')
      return encode(variableAlias(run.graph, variableId, ids))
    }
    case 'variableBindingEntry': {
      const field = text(op, 'field')
      const variableId = optionalText(op, 'variableId')
      const ids = optionalGuidMap(op, 'ids')
      const multiplier = optionalNum(op, 'multiplier') ?? 1
      const expression = optionalBool(op, 'expression') ?? false
      return encode(
        variableBindingEntry(field, variableId, run.graph, ids, multiplier, expression)
      )
    }
    case 'textRunVariableEntries': {
      const node = nodeOf(run.graph, op, 'nodeId')
      const style = plainObject<
        Pick<CharacterStyleOverride, 'boundVariables' | 'variableBindingScales'>
      >(op, 'style')
      const ids = optionalGuidMap(op, 'ids')
      return encode(textRunVariableEntries(node, style, run.graph, ids))
    }
    case 'overrideVariableBindingEntry': {
      const field = text(op, 'field')
      const target = nodeOf(run.graph, op, 'targetId')
      const owner = nodeOf(run.graph, op, 'ownerId')
      const ids = optionalGuidMap(op, 'ids')
      return encode(overrideVariableBindingEntry(field, target, owner, run.graph, ids))
    }
    case 'exportedVariableConsumptionEntries': {
      const node = nodeOf(run.graph, op, 'nodeId')
      const ids = optionalGuidMap(op, 'ids')
      return encode(exportedVariableConsumptionEntries(node, run.graph, ids))
    }
    case 'exportedNode': {
      const node = nodeOf(run.graph, op, 'nodeId')
      return encodeNode(exportedNode({ graph: run.graph }, node))
    }
    case 'applyDocumentValueBindings': {
      const nodes = nodeList(run.graph, op, 'nodeIds')
      applyDocumentValueBindings(run.graph, nodes)
      return encode(undefined)
    }
    case 'applyDocumentLayoutBindings': {
      const savedSizeNodes = optionalTextSet(op, 'savedSizeNodes') ?? new Set<string>()
      const nodes = nodeList(run.graph, op, 'nodeIds')
      const layoutScales = numberMap(op, 'layoutScales')
      applyDocumentLayoutBindings(run.graph, savedSizeNodes, nodes, layoutScales)
      return encode(undefined)
    }
    case 'applyDocumentPaintBindings': {
      const nodes = nodeList(run.graph, op, 'nodeIds')
      applyDocumentPaintBindings(run.graph, nodes)
      return encode(undefined)
    }
    case 'applyDocumentMetadata': {
      const document = optionalPlainObject<NodeChange>(op, 'document')
      applyDocumentMetadata(run.graph, document)
      return encode({
        annotationCategories: run.graph.annotationCategories,
        enabledLibraries: run.graph.enabledLibraries
      })
    }

    // Wave 3: instances, components, linkage, replaced layers
    case 'linkImportedInstanceChildren': {
      const instanceIds = optionalTextSet(op, 'instanceIds')
      linkImportedInstanceChildren(run.graph, instanceIds)
      return encode(undefined)
    }
    case 'syncSourceLayers': {
      const target = nodeOf(run.graph, op, 'targetId')
      return encode(syncSourceLayers(run.graph, target).map((n) => n.id))
    }
    case 'reconcileLiveComponentEdits': {
      const nodes = nodeList(run.graph, op, 'nodeIds')
      const materialized = {
        nodes: new Map(nodes.map((n) => [n.id, n]))
      } as unknown as MaterializedInstance
      reconcileLiveComponentEdits(run.graph, materialized)
      return encode(undefined)
    }
    case 'linkComponentPropertyValues': {
      const sources = stringMap(op, 'sources', true)!
      const nodes = nodeList(run.graph, op, 'nodeIds')
      const definitionTypes = stringMap(op, 'definitionTypes', false)
      linkComponentPropertyValues(run.graph, sources, nodes, definitionTypes)
      return encode(undefined)
    }
    case 'resolveVariantPropertyValues': {
      const nodes = nodeList(run.graph, op, 'nodeIds')
      resolveVariantPropertyValues(run.graph, nodes)
      return encode(undefined)
    }
    case 'syncInstancesOfReplacingComponents': {
      const nodes = nodeList(run.graph, op, 'nodeIds')
      return encode(syncInstancesOfReplacingComponents(run.graph, nodes))
    }

    default:
      return instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** Runs `script` with S1, S3, S4/S6 and `.fig` graph operations on a fresh graph. */
export function runFigScript(script: string): string {
  return runGraphScriptWith(script, figOps)
}
