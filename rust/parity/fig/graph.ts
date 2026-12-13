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
import { materializeVariableResources } from '../../../packages/fig/src/document/variables.ts'
import {
  linkComponentPropertyValues,
  resolveVariantPropertyValues
} from '../../../packages/fig/src/document/component/values.ts'
import { syncInstancesOfReplacingComponents } from '../../../packages/fig/src/document/replaced-layers.ts'
import {
  reconcileLiveComponentEdits,
  syncSourceLayers
} from '../../../packages/fig/src/instance-overrides/live-component-edits.ts'
import {
  checkpointComponent,
  restoreComponentCheckpoint,
  type ComponentCheckpoint
} from '../../../packages/fig/src/document/component/checkpoint.ts'
import type { InstanceOccurrence } from '../../../packages/fig/src/instance-overrides/occurrence/types.ts'
import {
  linkInstanceSourceChildren,
  mapInstanceSourceChildren,
  mapMaterializedComponentNodes,
  reconcileOccurrenceStructure,
  type MaterializedComponentOccurrence
} from '../../../packages/fig/src/instance-overrides/source-children.ts'
import {
  materializeInstance,
  type MaterializedInstance
} from '../../../packages/fig/src/instance-overrides/materialize-instance.ts'
import { materializeComponentClosure } from '../../../packages/fig/src/instance-overrides/component-closure.ts'
import {
  createOccurrenceInterpreter,
  resolveOccurrencePath
} from '../../../packages/fig/src/instance-overrides/interpret.ts'
import type { InterpretInstanceOptions } from '../../../packages/fig/src/instance-overrides/occurrence/types.ts'
import {
  derivedSymbolDataOf,
  symbolDataOf,
  type DerivedSymbolOverride
} from '../../../packages/fig/src/instance-overrides/types.ts'
import { figFontEntries } from '../../../packages/fig/src/fonts.ts'
import { textStyleOverrides } from '../../../packages/fig/src/node-change/text/data-export.ts'
import { variableMetadataNodeChange } from '../../../packages/fig/src/node-change/variable/metadata.ts'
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
import { nodeChangeToProps } from '../../../packages/fig/src/node-change/convert.ts'
import { sceneNodeToKiwi } from '../../../packages/fig/src/node-change/serialize.ts'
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
import { canonicalNodeFields, checkNodeFields } from '../scene-graph/types/check.ts'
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

/**
 * The Rust variable model holds numbers, strings, booleans and colours of four numeric channels;
 * a resource that puts anything else where one of those goes is refused by the op on both sides
 * (the real function would store the stray value as it is).
 */
function holdsOnlyModelableValues(value: unknown): boolean {
  if (Array.isArray(value)) return value.every(holdsOnlyModelableValues)
  if (!isRecord(value)) return true
  const kind = (key: string, type: string) => value[key] === undefined || typeof value[key] === type
  if (!kind('boolValue', 'boolean') || !kind('floatValue', 'number') || !kind('textValue', 'string'))
    return false
  const color = value.colorValue
  if (color) {
    if (!isRecord(color)) return false
    for (const channel of ['r', 'g', 'b', 'a']) if (typeof color[channel] !== 'number') return false
  }
  if (Array.isArray(value.variableSetModes)) {
    for (const mode of value.variableSetModes) {
      if (!isRecord(mode) || typeof mode.name !== 'string') return false
      if (mode.sortPosition && typeof mode.sortPosition !== 'string') return false
    }
  }
  return Object.values(value).every(holdsOnlyModelableValues)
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


/** An occurrence tree as a script gives it: only the fields the checkpoint and reconcile read. */
interface TreeSpec {
  sourceId: string
  mainComponentId: string | null
  slotContentId?: string
  children: TreeSpec[]
}

interface BuiltTree {
  root: InstanceOccurrence
  /** Pre-order position of each occurrence, which scripts and results name them by. */
  list: InstanceOccurrence[]
  index: Map<InstanceOccurrence, number>
}

function readTree(raw: unknown, label: string): BuiltTree {
  const list: InstanceOccurrence[] = []
  const build = (value: unknown): InstanceOccurrence => {
    if (!isRecord(value)) throw new InvalidOpError(`${label} must be an occurrence object`)
    if (typeof value.sourceId !== 'string') throw new InvalidOpError(`${label}.sourceId must be a string`)
    const main = value.mainComponentId
    if (main !== null && typeof main !== 'string') {
      throw new InvalidOpError(`${label}.mainComponentId must be a string or null`)
    }
    if (!Array.isArray(value.children)) throw new InvalidOpError(`${label}.children must be an array`)
    const occurrence = {
      sourceId: value.sourceId,
      mainComponentId: main,
      children: [] as InstanceOccurrence[],
      ...(typeof value.slotContentId === 'string' ? { slotContentId: value.slotContentId } : {})
    } as InstanceOccurrence
    list.push(occurrence)
    occurrence.children = value.children.map(build)
    return occurrence
  }
  const root = build(raw)
  return { root, list, index: new Map(list.map((o, i) => [o, i])) }
}

function readTreeNodes(
  graph: Parameters<ExtraOps>[2]['graph'],
  built: BuiltTree,
  raw: unknown,
  label: string
): Map<InstanceOccurrence, SceneNode> {
  if (!Array.isArray(raw)) throw new InvalidOpError(`${label} must be an array`)
  const nodes = new Map<InstanceOccurrence, SceneNode>()
  for (const pair of raw) {
    if (!Array.isArray(pair) || typeof pair[0] !== 'number' || typeof pair[1] !== 'string') {
      throw new InvalidOpError(`${label} entries must be [index, nodeId]`)
    }
    const occurrence = built.list[pair[0]]
    const node = graph.getNode(pair[1])
    if (!occurrence || !node) throw new InvalidOpError(`${label} names a missing occurrence or node`)
    nodes.set(occurrence, node)
  }
  return nodes
}


const TREE_KEYS = ['overrideKey', 'mainComponentOverrideKey', 'sourceComponentOverrideKey', 'sourceComponentId'] as const

function numberPair(value: unknown, label: string): { x: number; y: number } {
  if (!isRecord(value) || typeof value.x !== 'number' || typeof value.y !== 'number') {
    throw new InvalidOpError(`${label} must be {x, y} numbers`)
  }
  return { x: value.x, y: value.y }
}

/** A tree of full occurrences, with the records and claims `materializeInstance` reads. */
function readFullTree(raw: unknown, label: string): BuiltTree {
  const list: InstanceOccurrence[] = []
  const build = (value: unknown): InstanceOccurrence => {
    if (!isRecord(value)) throw new InvalidOpError(`${label} must be an occurrence object`)
    if (typeof value.sourceId !== 'string') throw new InvalidOpError(`${label}.sourceId must be a string`)
    const main = value.mainComponentId
    if (main !== null && typeof main !== 'string') {
      throw new InvalidOpError(`${label}.mainComponentId must be a string or null`)
    }
    if (!Array.isArray(value.children)) throw new InvalidOpError(`${label}.children must be an array`)
    if (!isRecord(value.properties)) throw new InvalidOpError(`${label}.properties must be an object`)
    const claims = value.propertyClaims === undefined ? [] : value.propertyClaims
    if (!Array.isArray(claims)) throw new InvalidOpError(`${label}.propertyClaims must be an array`)
    const bindingClaims = value.bindingClaims === undefined ? [] : value.bindingClaims
    if (!Array.isArray(bindingClaims)) throw new InvalidOpError(`${label}.bindingClaims must be an array`)
    const occurrence = {
      sourceId: value.sourceId,
      overrideKey: undefined,
      mainComponentId: main,
      properties: value.properties,
      children: [] as InstanceOccurrence[],
      propertyClaims: claims.map((claim, at) => {
        if (!isRecord(claim) || !Array.isArray(claim.path) || !isRecord(claim.properties)) {
          throw new InvalidOpError(`${label}.propertyClaims[${at}] must be {path, properties}`)
        }
        return { declaredBy: String(claim.declaredBy), path: claim.path, properties: claim.properties }
      }),
      bindingClaims: bindingClaims.map((claim, at) => {
        if (!isRecord(claim) || typeof claim.field !== 'string' || typeof claim.origin !== 'string') {
          throw new InvalidOpError(`${label}.bindingClaims[${at}] must be {field, origin}`)
        }
        return claim
      }),
      hasOwnName: false,
      ...(typeof value.slotContentId === 'string' ? { slotContentId: value.slotContentId } : {})
    } as unknown as InstanceOccurrence
    for (const key of TREE_KEYS) {
      const guid = value[key]
      if (guid === undefined) continue
      if (!isRecord(guid)) throw new InvalidOpError(`${label}.${key} must be a GUID object`)
      ;(occurrence as unknown as Record<string, unknown>)[key] = guid
    }
    if (value.derivedSize !== undefined) {
      occurrence.derivedSize = numberPair(value.derivedSize, `${label}.derivedSize`)
    }
    if (value.inheritedOutlineScale !== undefined) {
      const scale = value.inheritedOutlineScale
      if (!isRecord(scale)) throw new InvalidOpError(`${label}.inheritedOutlineScale must be an object`)
      occurrence.inheritedOutlineScale = {
        fill: numberPair(scale.fill, `${label}.inheritedOutlineScale.fill`),
        stroke: numberPair(scale.stroke, `${label}.inheritedOutlineScale.stroke`)
      }
    }
    if (value.layoutScale !== undefined) {
      if (typeof value.layoutScale !== 'number') {
        throw new InvalidOpError(`${label}.layoutScale must be a number`)
      }
      occurrence.layoutScale = value.layoutScale
    }
    if (value.variableBindingScales !== undefined) {
      if (!isRecord(value.variableBindingScales)) {
        throw new InvalidOpError(`${label}.variableBindingScales must be an object`)
      }
      occurrence.variableBindingScales = value.variableBindingScales as Record<string, number>
    }
    list.push(occurrence)
    occurrence.children = value.children.map(build)
    return occurrence
  }
  const root = build(raw)
  return { root, list, index: new Map(list.map((o, i) => [o, i])) }
}

/** `[index, value]` pairs naming occurrences of a tree. */
function readPairs(raw: unknown, built: BuiltTree, label: string): Array<[InstanceOccurrence, string]> {
  if (raw === undefined) return []
  if (!Array.isArray(raw)) throw new InvalidOpError(`${label} must be an array`)
  return raw.map((pair) => {
    if (!Array.isArray(pair) || typeof pair[0] !== 'number' || typeof pair[1] !== 'string') {
      throw new InvalidOpError(`${label} entries must be [index, string]`)
    }
    const occurrence = built.list[pair[0]]
    if (!occurrence) throw new InvalidOpError(`${label} names a missing occurrence`)
    return [occurrence, pair[1]]
  })
}

function readComponents(
  graph: Parameters<ExtraOps>[2]['graph'],
  raw: unknown
): Map<string, MaterializedComponentOccurrence> {
  if (!isRecord(raw)) throw new InvalidOpError('"components" must be an object')
  const components = new Map<string, MaterializedComponentOccurrence>()
  for (const [id, entry] of Object.entries(raw)) {
    if (!isRecord(entry)) throw new InvalidOpError(`"components.${id}" must be an object`)
    const built = readTree(entry.tree, `"components.${id}.tree"`)
    const nodes = readTreeNodes(graph, built, entry.nodes, `"components.${id}.nodes"`)
    components.set(id, {
      occurrence: built.root,
      materialized: { root: nodes.get(built.root) as SceneNode, nodes }
    })
  }
  return components
}

/** The graph's writers refuse a node field of the wrong type, as a script's own ops do. */
function withTypedWrites<T>(graph: Parameters<ExtraOps>[2]['graph'], body: () => T): T {
  const target = graph as unknown as Record<string, unknown>
  const originals = {
    createNode: graph.createNode,
    createNodeWithId: graph.createNodeWithId,
    updateNode: graph.updateNode
  }
  const check = (props: unknown): void => {
    const problem = checkNodeFields(props as Record<string, unknown>)
    if (problem !== null) {
      throw Object.assign(new Error(problem.slice('InvalidField: '.length)), { name: 'InvalidField' })
    }
  }
  target.createNode = (type: never, parent: never, props: Partial<SceneNode>) => {
    check(props)
    return originals.createNode.call(graph, type, parent, props)
  }
  target.createNodeWithId = (id: never, type: never, parent: never, props: Partial<SceneNode>) => {
    check(props)
    return originals.createNodeWithId.call(graph, id, type, parent, props)
  }
  target.updateNode = (id: never, props: Partial<SceneNode>) => {
    check(props)
    return originals.updateNode.call(graph, id, props)
  }
  try {
    return body()
  } finally {
    delete target.createNode
    delete target.createNodeWithId
    delete target.updateNode
  }
}

function writeTree(built: BuiltTree, current: InstanceOccurrence): unknown {
  return {
    index: built.index.get(current),
    sourceId: current.sourceId,
    children: current.children.map((child) => writeTree(built, child))
  }
}

/** Two 32-bit hashes and the length of `text` as UTF-8: a stand-in for the text in big results. */
function digestOf(text: string): { length: number; h1: number; h2: number } {
  const bytes = Buffer.from(text, 'utf8')
  let h1 = 0x811c9dc5
  let h2 = 7
  for (const b of bytes) {
    h1 = Math.imul(h1 ^ b, 16777619) >>> 0
    h2 = (Math.imul(h2, 31) + b + 1) >>> 0
  }
  return { length: bytes.length, h1, h2 }
}

/** The interpreter's options from an op's flags, with what each callback received. */
function interpreterOptions(op: Op) {
  const seen = {
    unresolvedProperty: [] as unknown[],
    unresolvedAssignment: [] as unknown[],
    missingComponent: [] as unknown[],
    missingSlotContent: [] as unknown[],
    progress: 0
  }
  const options: InterpretInstanceOptions = {
    derivedBounds: optionalBool(op, 'derivedBounds'),
    onUnresolvedProperty: optionalBool(op, 'onUnresolvedProperty')
      ? (d) => seen.unresolvedProperty.push(d)
      : undefined,
    onUnresolvedAssignment: optionalBool(op, 'onUnresolvedAssignment')
      ? (d) => seen.unresolvedAssignment.push(d)
      : undefined,
    onMissingComponent: optionalBool(op, 'onMissingComponent')
      ? (d) => seen.missingComponent.push(d)
      : undefined,
    onMissingSlotContent: optionalBool(op, 'onMissingSlotContent')
      ? (d) => seen.missingSlotContent.push(d)
      : undefined,
    onProgress: () => {
      seen.progress++
    }
  }
  return { options, seen }
}

/** A result value as it is written, or its digest when the op asks for one. */
function bigValue(value: unknown, digest: boolean): string {
  const text = encode(value)
  return digest ? encode(digestOf(text)) : text
}

/** `{"key":text,...}` over values already written. */
function joined(fields: Array<[string, string]>): string {
  return `{${fields.map(([key, value]) => `${JSON.stringify(key)}:${value}`).join(',')}}`
}

function seenFields(seen: ReturnType<typeof interpreterOptions>['seen']): Array<[string, string]> {
  return Object.entries(seen).map(([key, value]) => [key, encode(value)])
}

function records(op: Op): NodeChange[] {
  return objectArray<NodeChange>(op, 'records', true)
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

    // Wave 4: Kiwi serializer
    case 'sceneNodeToKiwi': {
      const node = nodeOf(run.graph, op, 'id')
      const parentGuid =
        op.parentGuid !== undefined
          ? readGuid(decode(op.parentGuid), '"parentGuid"')
          : { sessionID: 0, localID: 1 }
      const childIndex = optionalNum(op, 'childIndex') ?? 0
      const counter = { value: optionalNum(op, 'localIdStart') ?? 100 }
      const blobs: Uint8Array[] = []
      const nodeIdToGuid = optionalGuidMap(op, 'nodeIdToGuid')
      const varIdToGuid = optionalGuidMap(op, 'varIdToGuid')
      const modeIdToGuid = optionalGuidMap(op, 'modeIdToGuid')
      const propertyIdToGuid = optionalGuidMap(op, 'propertyIdToGuid')
      const recordOwners = stringMap(op, 'recordOwners', false)
      const orderKeys = stringMap(op, 'orderKeys', false)
      const writeChildren = optionalBool(op, 'writeChildren')
      const collectSlotContent = optionalBool(op, 'collectSlotContent') ?? false
      const slotContentRecords: KiwiNodeChange[] | undefined = collectSlotContent ? [] : undefined
      let fontDigestMap: Map<string, Uint8Array> | undefined
      if (op.fontDigestMap !== undefined) {
        const raw = decode(op.fontDigestMap)
        if (!isRecord(raw)) throw new InvalidOpError('"fontDigestMap" must be an object')
        fontDigestMap = new Map()
        for (const [k, v] of Object.entries(raw)) {
          if (!(v instanceof Uint8Array)) {
            throw new InvalidOpError(`"fontDigestMap.${k}" must be Uint8Array`)
          }
          fontDigestMap.set(k, v)
        }
      }
      const records = sceneNodeToKiwi(node, parentGuid, childIndex, counter, run.graph, blobs, {
        nodeIdToGuid,
        varIdToGuid,
        modeIdToGuid,
        propertyIdToGuid,
        recordOwners,
        orderKeys,
        writeChildren,
        slotContentRecords,
        fontDigestMap
      })
      return encode({
        records,
        nextLocalId: counter.value,
        blobs,
        ...(slotContentRecords ? { slotContentRecords } : {})
      })
    }

    // Lane F3c: a record as scene node props.
    case 'nodeChangeToProps': {
      const record = decode(op.record)
      if (!isRecord(record)) throw new InvalidOpError('"record" must be an object')
      const blobs = op.blobs === undefined ? [] : decode(op.blobs)
      // Kiwi blobs are byte arrays: a list that holds anything else is not a blob table.
      if (!Array.isArray(blobs) || !blobs.every((blob) => blob instanceof Uint8Array)) {
        throw new InvalidOpError('"blobs" must be a list of byte arrays')
      }
      const metadata = op.metadata === 'occurrence' ? 'occurrence' : 'source'
      const placements = optionalPlainObject<Record<string, string>>(op, 'placements')
      const placementOf = placements
        ? (id: string) => (Object.hasOwn(placements, id) ? placements[id] : undefined)
        : undefined
      const { nodeType, ...rest } = nodeChangeToProps(
        record as NodeChange,
        blobs as Uint8Array[],
        metadata,
        placementOf as never
      )
      // The props go through the same type check a script's `updateNode` fields do.
      const problem = checkNodeFields(rest as Record<string, unknown>)
      if (problem !== null) {
        throw Object.assign(new Error(problem.slice('InvalidField: '.length)), { name: 'InvalidField' })
      }
      return `{"nodeType":${JSON.stringify(nodeType)},"fields":${canonicalNodeFields(rest as Record<string, unknown>)}}`
    }


    // Lane F3c: the instance materializer and the source-child functions.
    case 'materializeInstance': {
      const parentId = text(op, 'parentId')
      const built = readFullTree(decode(op.tree), '"tree"')
      const rawComponents = decode(op.components)
      if (!isRecord(rawComponents)) throw new InvalidOpError('"components" must be an object')
      const components = new Map<string, string>()
      for (const [id, nodeId] of Object.entries(rawComponents)) {
        if (typeof nodeId !== 'string') throw new InvalidOpError(`"components.${id}" must be a string`)
        components.set(id, nodeId)
      }
      const blobs = op.blobs === undefined ? [] : decode(op.blobs)
      if (!Array.isArray(blobs) || !blobs.every((blob) => blob instanceof Uint8Array)) {
        throw new InvalidOpError('"blobs" must be a list of byte arrays')
      }
      const sourceChildren = new Map(readPairs(op.sourceChildren, built, '"sourceChildren"'))
      const recordIds = new Map(readPairs(op.recordIds, built, '"recordIds"'))
      const existingNodes = new Map<InstanceOccurrence, SceneNode>()
      for (const [occurrence, id] of readPairs(op.existingNodes, built, '"existingNodes"')) {
        const node = run.graph.getNode(id)
        if (!node) throw new InvalidOpError('"existingNodes" names a missing node')
        existingNodes.set(occurrence, node)
      }
      const result = withTypedWrites(run.graph, () =>
        materializeInstance(run.graph, parentId, built.root, components, {
          blobs: blobs as Uint8Array[],
          sourceChildren,
          existingNodes,
          recordId: (occurrence) => recordIds.get(occurrence)
        })
      )
      return encode({
        root: result.root.id,
        nodes: [...result.nodes].map(([occurrence, node]) => [built.index.get(occurrence), node.id])
      })
    }
    case 'linkInstanceSourceChildren': {
      const built = readTree(decode(op.tree), '"tree"')
      const nodes = readTreeNodes(run.graph, built, decode(op.nodes), '"nodes"')
      const components = readComponents(run.graph, decode(op.components))
      linkInstanceSourceChildren(
        built.root,
        { root: nodes.get(built.root) as SceneNode, nodes },
        components
      )
      return encode(null)
    }
    case 'mapInstanceSourceChildren': {
      const built = readTree(decode(op.tree), '"tree"')
      const components = readComponents(run.graph, decode(op.components))
      const mapped = mapInstanceSourceChildren(built.root, components)
      return encode([...mapped].map(([occurrence, id]) => [built.index.get(occurrence), id]))
    }
    case 'mapMaterializedComponentNodes': {
      const built = readTree(decode(op.tree), '"tree"')
      const component = readComponents(run.graph, { component: decode(op.component) }).get('component')
      const mapped = mapMaterializedComponentNodes(built.root, component as MaterializedComponentOccurrence)
      return encode([...mapped].map(([occurrence, node]) => [built.index.get(occurrence), node.id]))
    }

    // Lane F4: the occurrence interpreter and the component closure.
    case 'interpretOccurrence': {
      const changes = records(op)
      const kind = text(op, 'kind')
      if (kind !== 'instance' && kind !== 'component' && kind !== 'page') {
        throw new InvalidOpError('"kind" must be "instance", "component" or "page"')
      }
      const { options, seen } = interpreterOptions(op)
      const occurrence = createOccurrenceInterpreter(changes)[kind](text(op, 'id'), options)
      return joined([['occurrence', bigValue(occurrence, optionalBool(op, 'digest'))], ...seenFields(seen)])
    }
    case 'resolveOccurrencePath': {
      const built = readFullTree(decode(op.tree), '"tree"')
      const path = decode(op.path)
      if (!Array.isArray(path)) throw new InvalidOpError('"path" must be an array')
      const found = resolveOccurrencePath(
        built.root,
        path.map((guid, i) => readGuid(guid, `"path[${i}]"`))
      )
      return encode(built.index.get(found))
    }
    case 'materializeComponentClosure': {
      const changes = records(op)
      const parentId = text(op, 'parentId')
      const blobs = op.blobs === undefined ? [] : decode(op.blobs)
      if (!Array.isArray(blobs) || !blobs.every((blob) => blob instanceof Uint8Array)) {
        throw new InvalidOpError('"blobs" must be a list of byte arrays')
      }
      const digest = optionalBool(op, 'digest')
      const { options, seen } = interpreterOptions(op)
      const root = createOccurrenceInterpreter(changes).instance(text(op, 'id'), options)
      const closure = withTypedWrites(run.graph, () =>
        materializeComponentClosure(run.graph, parentId, changes, root, blobs as Uint8Array[], options)
      )
      const components = [...closure].map(([id, entry]) => {
        const nodes = new Map<unknown, number>()
        const list: unknown[] = []
        const walk = (o: { children: unknown[] }): void => {
          nodes.set(o, list.length)
          list.push(o)
          for (const child of o.children as Array<{ children: unknown[] }>) walk(child)
        }
        walk(entry.occurrence as unknown as { children: unknown[] })
        return `[${JSON.stringify(id)},${joined([
          ['rootId', encode(entry.materialized.root.id)],
          ['nodes', encode([...entry.materialized.nodes].map(([o, node]) => [nodes.get(o), node.id]))],
          ['occurrence', bigValue(entry.occurrence, digest)]
        ])}]`
      })
      return joined([
        ['root', bigValue(root, digest)],
        ['components', `[${components.join(',')}]`],
        ['externalPreferredKeys', encode([...closure.externalPreferredKeys])],
        ...seenFields(seen)
      ])
    }

    // Wave 5: materializers
    case 'materializeVariableResources': {
      const resources = objectArray<NodeChange>(op, 'resources', true)
      if (!holdsOnlyModelableValues(resources))
        throw new InvalidOpError('"resources" hold a value the typed variable model cannot hold')
      const unsupported: NodeChange[] = []
      const expressions: unknown[] = []
      const types: NodeChange[] = []
      materializeVariableResources(run.graph, resources, {
        onUnsupported: optionalBool(op, 'onUnsupported') ? (r) => unsupported.push(r) : undefined,
        onUnsupportedExpression: optionalBool(op, 'onUnsupportedExpression')
          ? (d) => expressions.push(d)
          : undefined,
        onUnsupportedType: optionalBool(op, 'onUnsupportedType') ? (r) => types.push(r) : undefined
      })
      return encode({ unsupported, expressions, types })
    }

    case 'reconcileOccurrenceStructure': {
      const target = readTree(decode(op.target), '"target"')
      const raw = decode(op.components)
      if (!isRecord(raw)) throw new InvalidOpError('"components" must be an object')
      const components = new Map<string, MaterializedComponentOccurrence>()
      for (const [id, entry] of Object.entries(raw)) {
        if (!isRecord(entry)) throw new InvalidOpError(`"components.${id}" must be an object`)
        const built = readTree(entry.tree, `"components.${id}.tree"`)
        const nodes = readTreeNodes(run.graph, built, entry.nodes, `"components.${id}.nodes"`)
        components.set(id, {
          occurrence: built.root,
          materialized: { root: nodes.get(built.root) as SceneNode, nodes }
        })
      }
      reconcileOccurrenceStructure(target.root, run.graph, components)
      return encode(writeTree(target, target.root))
    }
    case 'checkpointComponent': {
      const built = readTree(decode(op.tree), '"tree"')
      const nodes = readTreeNodes(run.graph, built, decode(op.nodes), '"nodes"')
      const rootNode = nodes.get(built.root)
      const checkpoint = checkpointComponent({
        occurrence: built.root,
        materialized: { root: rootNode as SceneNode, nodes }
      })
      return encode(checkpoint)
    }
    case 'restoreComponentCheckpoint': {
      const built = readTree(decode(op.tree), '"tree"')
      const checkpoint = plainObject<ComponentCheckpoint>(op, 'checkpoint')
      const restored = restoreComponentCheckpoint(run.graph, built.root, checkpoint)
      return encode({
        rootId: restored.materialized.root.id,
        nodes: [...restored.materialized.nodes].map(([occurrence, node]) => [
          built.index.get(occurrence),
          node.id
        ])
      })
    }
    case 'figFontEntries': {
      const raw = op.fonts
      if (!Array.isArray(raw)) throw new InvalidOpError('"fonts" must be an array')
      const fonts = raw.map((item, i) => {
        const obj = decode(item)
        if (!isRecord(obj)) throw new InvalidOpError(`"fonts[${i}]" must be an object`)
        if (typeof obj.family !== 'string') throw new InvalidOpError(`"fonts[${i}].family" must be a string`)
        if (typeof obj.style !== 'string') throw new InvalidOpError(`"fonts[${i}].style" must be a string`)
        const data = obj.data
        if (!(data instanceof Uint8Array)) throw new InvalidOpError(`"fonts[${i}].data" must be bytes`)
        return { family: obj.family, style: obj.style, data }
      })
      return encode(figFontEntries(fonts))
    }
    case 'symbolDataOf': {
      const record = plainObject<NodeChange>(op, 'record')
      return encode(symbolDataOf(record))
    }
    case 'derivedSymbolDataOf': {
      const record = plainObject<NodeChange>(op, 'record')
      return encode(derivedSymbolDataOf(record))
    }
    case 'textStyleOverrides': {
      const node = nodeOf(run.graph, op, 'id')
      return encode(textStyleOverrides(node))
    }
    case 'variableMetadataNodeChange': {
      const id = text(op, 'id')
      const variable = run.graph.variables.get(id)
      if (!variable) throw new InvalidOpError('no such variable')
      const modeMap = optionalPlainObject<Record<string, string>>(op, 'modes')
      const modeKey = (modeId: string) => (modeMap && typeof modeMap[modeId] === 'string' ? modeMap[modeId] : modeId)
      return encode(variableMetadataNodeChange(variable, modeKey))
    }

    case 'setImage': {
      const value = op.bytes
      if (!Array.isArray(value) && !(value instanceof Uint8Array))
        throw new InvalidOpError('"bytes" must be an array')
      run.graph.images.set(
        text(op, 'hash'),
        value instanceof Uint8Array ? value : Uint8Array.from(value)
      )
      return encode(undefined)
    }
    default:
      return instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** Runs `script` with S1, S3, S4/S6 and `.fig` graph operations on a fresh graph. */
export function runFigScript(script: string): string {
  return runGraphScriptWith(script, figOps)
}
