/**
 * Parity driver for slice S4 of the Rust SceneGraph (instances): every S1 operation (`core.ts`)
 * plus the instance members of `SceneGraph`, the `instances/` helpers that take the graph, and
 * the component and slot readers of `components/` and `slots/`. The Rust counterpart is `rust/sg-instances-graph-rs`.
 *
 * Ported here: creating, populating, detaching, syncing (`syncInstances`,
 * `syncInstancesTogether`, `syncInstance`) and swapping (`swapInstanceComponent`) instances, the
 * component and instance readers, cycles, replaced layers (reading, replacing, restoring),
 * assignment overrides and the instance override readers, recording edits as overrides, the
 * component property readers and writers (applying and removing properties), exposure, the variant sets around a layer, the library definitions page, and the slot frame and
 * limit readers, slot authoring (`createSlotProperty` takes the property id from the op, so the
 * random `createComponentPropertyId` is never called; ADR-024), the slot content writers, the slot
 * claim snapshots (`snapshotSlotClaim`; `restoreSlotClaim` snapshots the slot, runs the nested
 * `ops`, then restores the snapshot, as one undo step does), the duplicate slot content repair of
 * `slots/owners.ts`, and the instance guard.
 * Slice S6 adds the sets of variations and the scaling members that read instances
 * (`instances/variations.ts`).
 * Operations neither S4, S6 nor S1 knows go to the S3 variable operations (`variables.ts`), so
 * instance scripts can bind variables. `instanceOps` (S4 and S6 alone) is exported for drivers
 * that chain it, as `variableOps` is.
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import {
  assignmentOverrideOwner,
  canCreateInstance,
  canReplaceInstanceLayer,
  copyInstanceComponentProps,
  createsComponentCycle,
  cycleSafeParent,
  hasInstanceOverride,
  instanceMainComponent,
  instanceOverrideFields,
  isInShownReplacedLayer,
  isReplacedLayer,
  owningInstance,
  recordAssignmentOverride,
  recordInstanceOverride,
  replaceInstanceLayer,
  replacedComponentLayerId,
  restoreAssignmentOverrideState,
  restoreReplacedLayer,
  showsReplacedLayer,
  takeAssignmentOverrideState,
  takesOwnSize,
  walkInstanceSources
} from '../../../packages/scene-graph/src/instances/index.ts'
import {
  copiedComponentLayerId,
  forEachInstanceOverride
} from '../../../packages/scene-graph/src/instances/overrides.ts'
import { replacedLayerMatch } from '../../../packages/scene-graph/src/instances/replacements.ts'
import {
  applyComponentPropertyValue,
  compareCanvasPosition,
  componentPropertyDefinitions,
  componentPropertyOwners,
  defaultVariant,
  exposableInstances,
  exposedInstances,
  findComponentPropertyTarget,
  findComponentPropertyTargets,
  instanceExposureIssue,
  libraryDefinitionsPage,
  propertyOwner,
  removeComponentProperty,
  resolveComponentPropertyValue,
  restingVariant,
  variantDefaultValue,
  variantInstanceFor,
  variantSetsAround
} from '../../../packages/scene-graph/src/components/index.ts'
import {
  assertChildPlacement,
  assertGroupPlacement,
  assertNodeMovable,
  canCreateSlot,
  childPlacementRefusal,
  claimSlotContent,
  clearSlotContent,
  createSlotProperty,
  enclosingSlotScope,
  groupPlacementRefusal,
  instanceSlotFrames,
  isPreferredComponent,
  dropDuplicateSlotContentAssignments,
  nodeMovementRefusal,
  nonPreferredLayers,
  ownsSlotContent,
  resetSlotContent,
  restoreSlotClaim,
  type SlotClaimSnapshot,
  snapshotSlotClaim,
  type SlotPropertyPatch,
  type SlotScope,
  slotLimitViolations,
  slotOwner,
  slotPropertyId,
  slotScope,
  updateSlotProperty
} from '../../../packages/scene-graph/src/slots/index.ts'
import type { ComponentPropertyDefinition, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { canonicalNodeFields } from './types/check.ts'
import { encode } from './core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  nodeFields,
  opList,
  optionalBool,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  text,
  textList
} from './core.ts'
import { variableOps } from './variables.ts'
import { variationOps } from './instances/variations.ts'

/** The swap options an op carries: `options`, an object of optional booleans. */
function swapOptions(op: Op): { keepName?: boolean; restoreOverrides?: boolean } {
  const options = op.options
  if (options === undefined) return {}
  if (typeof options !== 'object' || options === null || Array.isArray(options))
    throw new InvalidOpError('"options" must be an object')
  const given: Op = { ...options }
  return {
    keepName: optionalBool(given, 'keepName'),
    restoreOverrides: optionalBool(given, 'restoreOverrides')
  }
}

function nodeOf(graph: SceneGraph, op: Op, key = 'id'): SceneNode {
  const node = graph.getNode(text(op, key))
  if (!node) throw new InvalidOpError('no such node')
  return node
}

const id = (node: SceneNode | null | undefined) => encode(node?.id ?? node)

function cloneMode(op: Op): 'deep' | 'fig-import' {
  const mode = op.mode ?? 'deep'
  if (mode !== 'deep' && mode !== 'fig-import')
    throw new InvalidOpError('"mode" must be "deep" or "fig-import"')
  return mode
}

/** The instance override state an op carries, checked as the `instanceOverrides` node field. */
function overrideState(op: Op) {
  const fields = nodeFields({ fields: { instanceOverrides: op.overrides } }, 'fields')
  const state = fields.instanceOverrides
  if (state === undefined) throw new InvalidOpError('"overrides" must be an InstanceOverrideState')
  return state
}

/** The slot definition `propertyId` of node `ownerId`, and the content layers `content`. */
function slotOf(graph: SceneGraph, op: Op): [ComponentPropertyDefinition, SceneNode[]] {
  const propertyId = text(op, 'propertyId')
  const definition = nodeOf(graph, op, 'ownerId').componentPropertyDefinitions.find(
    (candidate) => candidate.id === propertyId
  )
  if (!definition) throw new InvalidOpError('no such definition')
  const content = textList(op, 'content').map((contentId) => {
    const node = graph.getNode(contentId)
    if (!node) throw new InvalidOpError('no such node')
    return node
  })
  return [definition, content]
}

const ids = (nodes: SceneNode[]) => encode(nodes.map((node) => node.id))

/** A slot scope as a list: its kind, then the ids it names. */
function scopeList(scope: SlotScope | null): string[] | null {
  if (!scope) return null
  if (scope.kind === 'free') return ['free']
  if (scope.kind === 'locked') return ['locked', scope.owner.id]
  return ['slot', scope.frame.id, scope.instance.id, scope.propertyId]
}

/** An object field of an op, or `{}` when it is left out. */
function objectField(op: Op, key: string): Op {
  const value = op[key]
  if (value === undefined) return {}
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new InvalidOpError(`"${key}" must be an object`)
  return { ...value }
}

/** The slot property patch an op carries in `patch`: only the fields it gives. */
function slotPatch(op: Op): SlotPropertyPatch {
  const given = objectField(op, 'patch')
  const patch: SlotPropertyPatch = {}
  const name = optionalText(given, 'name')
  if (name !== undefined) patch.name = name
  const description = optionalText(given, 'description')
  if (description !== undefined) patch.description = description
  if (given.preferredValues !== undefined) patch.preferredValues = textList(given, 'preferredValues')
  if (given.slotSettings !== undefined) {
    const settings = objectField(given, 'slotSettings')
    const next: NonNullable<SlotPropertyPatch['slotSettings']> = {}
    const allow = optionalBool(settings, 'allowPreferredValuesOnly')
    if (allow !== undefined) next.allowPreferredValuesOnly = allow
    const empty = optionalBool(settings, 'displayEmptyByDefault')
    if (empty !== undefined) next.displayEmptyByDefault = empty
    const stretch = optionalBool(settings, 'stretchChildOnInsert')
    if (stretch !== undefined) next.stretchChildOnInsert = stretch
    const min = optionalNum(settings, 'minChildren')
    if (min !== undefined) next.minChildren = min
    const max = optionalNum(settings, 'maxChildren')
    if (max !== undefined) next.maxChildren = max
    patch.slotSettings = next
  }
  return patch
}

/** The slot scope of `id` when it is a slot, for the slot content writers. */
function slotScopeOf(graph: SceneGraph, op: Op): Extract<SlotScope, { kind: 'slot' }> | null {
  const scope = slotScope(graph, text(op, 'id'))
  return scope.kind === 'slot' ? scope : null
}


/** A slot claim snapshot: the instance, its assignments and overrides as node fields, its edited
 * fields, then each copy's `componentId` and each nested instance's overrides in preorder. */
function encodeSnapshot(snapshot: SlotClaimSnapshot | null): string {
  if (!snapshot) return encode(null)
  const fields = canonicalNodeFields({
    componentPropertyAssignments: snapshot.assignments,
    instanceOverrides: snapshot.overrides
  })
  const nested = [...snapshot.nestedOverrides].map(
    ([nodeId, overrides]) => `[${encode(nodeId)},${canonicalNodeFields({ instanceOverrides: overrides })}]`
  )
  return `{"instanceId":${encode(snapshot.instanceId)},"fields":${fields},"editedFields":${encode(snapshot.editedFields)},"componentIds":${encode([...snapshot.componentIds])},"nestedOverrides":[${nested.join(',')}]}`
}

// eslint-disable-next-line complexity -- one case per operation
const sliceOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    // Members of SceneGraph
    case 'createInstance':
      return id(g.createInstance(text(op, 'componentId'), text(op, 'parent'), nodeFields(op, 'overrides')))
    case 'populateInstanceChildren':
      g.populateInstanceChildren(text(op, 'id'), text(op, 'componentId'), cloneMode(op))
      return encode(undefined)
    case 'detachInstance':
      g.detachInstance(text(op, 'id'))
      return encode(undefined)
    case 'syncInstances':
      g.syncInstances(text(op, 'componentId'))
      return encode(undefined)
    case 'syncInstancesTogether':
      g.syncInstancesTogether(textList(op, 'componentIds'))
      return encode(undefined)
    case 'syncInstance':
      g.syncInstance(text(op, 'id'))
      return encode(undefined)
    case 'swapInstanceComponent':
      g.swapInstanceComponent(text(op, 'id'), text(op, 'componentId'), swapOptions(op))
      return encode(undefined)
    case 'restoreReplacedLayer':
      return encode(restoreReplacedLayer(g, text(op, 'id')))
    case 'getMainComponent':
      return id(g.getMainComponent(text(op, 'id')))
    case 'getInstances':
      return encode(g.getInstances(text(op, 'componentId')).map((node) => node.id))
    // Helpers that take the graph
    case 'copyInstanceComponentProps':
      return canonicalNodeFields(copyInstanceComponentProps(nodeOf(g, op)))
    case 'takesOwnSize':
      return encode(takesOwnSize(g, nodeOf(g, op)))
    case 'hasInstanceOverride':
      return encode(hasInstanceOverride(g, text(op, 'id'), text(op, 'field')))
    case 'assignmentOverrideOwner':
      return id(assignmentOverrideOwner(g, text(op, 'id')))
    case 'takeAssignmentOverrideState': {
      const state = takeAssignmentOverrideState(g, text(op, 'id'))
      return state
        ? `{"ownerId":${encode(state.ownerId)},"fields":${canonicalNodeFields({ instanceOverrides: state.overrides })}}`
        : encode(undefined)
    }
    case 'restoreAssignmentOverrideState':
      restoreAssignmentOverrideState(g, { ownerId: text(op, 'ownerId'), overrides: overrideState(op) })
      return encode(undefined)
    case 'recordAssignmentOverride':
      recordAssignmentOverride(g, text(op, 'id'), text(op, 'propertyId'), text(op, 'value'))
      return encode(undefined)
    case 'canCreateInstance':
      return encode(canCreateInstance(g, text(op, 'componentId'), text(op, 'parent')))
    case 'createsComponentCycle':
      return encode(createsComponentCycle(g, text(op, 'id'), text(op, 'parent')))
    case 'cycleSafeParent':
      return encode(cycleSafeParent(g, text(op, 'parent'), textList(op, 'ids')))
    case 'instanceMainComponent':
      return id(instanceMainComponent(g, nodeOf(g, op)))
    case 'owningInstance':
      return id(owningInstance(g, nodeOf(g, op)))
    case 'replacedComponentLayerId':
      return encode(replacedComponentLayerId(g, nodeOf(g, op)))
    case 'isReplacedLayer':
      return encode(isReplacedLayer(g, nodeOf(g, op)))
    case 'showsReplacedLayer':
      return encode(showsReplacedLayer(g, nodeOf(g, op)))
    case 'isInShownReplacedLayer':
      return encode(isInShownReplacedLayer(g, text(op, 'id')))
    case 'replacedLayerMatch':
      return encode(replacedLayerMatch(g, text(op, 'id'), textList(op, 'ids')))
    case 'replaceInstanceLayer':
      return encode(replaceInstanceLayer(g, text(op, 'id'), text(op, 'replacement')))
    case 'walkInstanceSources': {
      // `stop` names a source layer whose children the walk skips.
      const stop = optionalText(op, 'stop')
      const pairs: Array<[string, string]> = []
      walkInstanceSources(
        g,
        nodeOf(g, op),
        (source, target) => {
          pairs.push([source.id, target.id])
          return source.id !== stop
        },
        optionalBool(op, 'strict') ?? false
      )
      return encode(pairs)
    }
    case 'copiedComponentLayerId': {
      const instance = nodeOf(g, op, 'instanceId')
      return encode(copiedComponentLayerId(instance.instanceOverrides, instance.id, nodeOf(g, op)))
    }
    // components/
    case 'propertyOwner':
      return id(propertyOwner(g, nodeOf(g, op)))
    case 'componentPropertyOwners':
      return ids(componentPropertyOwners(g, nodeOf(g, op)))
    case 'componentPropertyDefinitions':
      return canonicalNodeFields({
        componentPropertyDefinitions: componentPropertyDefinitions(g, nodeOf(g, op))
      })
    case 'resolveComponentPropertyValue':
      return id(resolveComponentPropertyValue(g, text(op, 'value')))
    case 'findComponentPropertyTargets':
    case 'findComponentPropertyTarget': {
      const instance = nodeOf(g, op)
      const propertyId = text(op, 'propertyId')
      const targets =
        name === 'findComponentPropertyTargets'
          ? findComponentPropertyTargets(g, instance, propertyId)
          : [findComponentPropertyTarget(g, instance, propertyId)]
      return encode(
        targets.map((target) => target && [target.node.id, target.field, target.source.id])
      )
    }
    case 'exposableInstances':
      return ids(exposableInstances(g, text(op, 'componentId')))
    case 'exposedInstances':
      return ids(exposedInstances(g, nodeOf(g, op)))
    case 'instanceExposureIssue':
      return encode(instanceExposureIssue(g, nodeOf(g, op)))
    case 'variantSetsAround':
      return ids(variantSetsAround(g, text(op, 'id')))
    case 'variantInstanceFor':
      return id(variantInstanceFor(g, text(op, 'id'), text(op, 'setId')))
    case 'compareCanvasPosition':
      return encode(compareCanvasPosition(nodeOf(g, op, 'a'), nodeOf(g, op, 'b')))
    case 'defaultVariant':
      return id(defaultVariant(g, nodeOf(g, op)))
    case 'variantDefaultValue': {
      const set = nodeOf(g, op)
      const property = {
        name: text(op, 'name'),
        defaultValue: text(op, 'defaultValue'),
        variantOptions: op.variantOptions === undefined ? undefined : textList(op, 'variantOptions')
      }
      return encode(variantDefaultValue(g, set, property))
    }
    case 'restingVariant':
      return id(restingVariant(g, nodeOf(g, op)))
    case 'libraryDefinitionsPage':
      return id(libraryDefinitionsPage(g))
    // slots/
    case 'slotPropertyId':
      return encode(slotPropertyId(nodeOf(g, op)))
    case 'ownsSlotContent':
      return encode(ownsSlotContent(g, nodeOf(g, op), optionalText(op, 'propertyId')))
    case 'instanceSlotFrames':
      return ids(instanceSlotFrames(g, nodeOf(g, op)))
    case 'isPreferredComponent': {
      const componentId = optionalText(op, 'componentId')
      const preferred = op.preferredValues === undefined ? undefined : textList(op, 'preferredValues')
      return encode(
        isPreferredComponent(componentId === undefined ? undefined : g.getNode(componentId), preferred)
      )
    }
    case 'nonPreferredLayers':
      return ids(nonPreferredLayers(g, ...slotOf(g, op)))
    case 'slotLimitViolations':
      return encode(slotLimitViolations(g, ...slotOf(g, op)))
    case 'slotOwner':
      return id(slotOwner(g, nodeOf(g, op)))
    case 'canCreateSlot':
      return encode(canCreateSlot(g, nodeOf(g, op)))
    // Writers
    case 'applyComponentPropertyValue': {
      const instance = nodeOf(g, op)
      const propertyId = text(op, 'propertyId')
      const definition = componentPropertyDefinitions(g, instance).find(
        (candidate) => candidate.id === propertyId
      )
      if (!definition) throw new InvalidOpError('no such definition')
      return id(applyComponentPropertyValue(g, instance.id, definition, text(op, 'value')))
    }
    case 'removeComponentProperty':
      return encode(removeComponentProperty(g, text(op, 'id'), text(op, 'propertyId')))
    case 'createSlotProperty': {
      const definition = createSlotProperty(g, text(op, 'id'), text(op, 'propertyId'))
      return definition
        ? canonicalNodeFields({ componentPropertyDefinitions: [definition] })
        : encode(null)
    }
    case 'updateSlotProperty':
      return encode(updateSlotProperty(g, text(op, 'ownerId'), text(op, 'propertyId'), slotPatch(op)))
    case 'recordInstanceOverride':
      recordInstanceOverride(g, text(op, 'id'), textList(op, 'fields'))
      return encode(undefined)
    case 'instanceOverrideFields':
      return encode(instanceOverrideFields(nodeOf(g, op), nodeFields(op, 'changes')))
    case 'forEachInstanceOverride': {
      const visited: unknown[] = []
      forEachInstanceOverride(overrideState(op), (nodeId, field, value) =>
        visited.push([nodeId, field, value])
      )
      return encode(visited)
    }
    case 'canReplaceInstanceLayer':
      return encode(canReplaceInstanceLayer(g, text(op, 'id')))
    case 'slotScope':
      return encode(scopeList(slotScope(g, text(op, 'id'))))
    case 'enclosingSlotScope':
      return encode(scopeList(enclosingSlotScope(g, text(op, 'id'))))
    case 'claimSlotContent':
    case 'resetSlotContent':
    case 'clearSlotContent': {
      const scope = slotScopeOf(g, op)
      if (scope && name === 'claimSlotContent') claimSlotContent(g, scope)
      if (scope && name === 'resetSlotContent') resetSlotContent(g, scope)
      if (scope && name === 'clearSlotContent') clearSlotContent(g, scope)
      return encode(scope !== null)
    }
    case 'snapshotSlotClaim': {
      const scope = slotScopeOf(g, op)
      return scope ? encodeSnapshot(snapshotSlotClaim(g, scope)) : encode(false)
    }
    case 'restoreSlotClaim': {
      // Snapshots the slot, runs the edits in `ops` (a claim, say), then puts the snapshot back,
      // as one undo step does.
      const scope = slotScopeOf(g, op)
      const snapshot = scope ? snapshotSlotClaim(g, scope) : null
      run.runNested(opList(op))
      if (snapshot) restoreSlotClaim(g, snapshot)
      return scope ? encodeSnapshot(snapshot) : encode(false)
    }
    case 'dropDuplicateSlotContentAssignments':
      return encode(dropDuplicateSlotContentAssignments(g))
    case 'childPlacementRefusal':
      return encode(childPlacementRefusal(g, text(op, 'parentId'), text(op, 'method')))
    case 'groupPlacementRefusal':
      return encode(
        groupPlacementRefusal(g, text(op, 'parentId'), textList(op, 'memberIds'), text(op, 'method'))
      )
    case 'nodeMovementRefusal':
      return encode(nodeMovementRefusal(g, text(op, 'id'), text(op, 'method')))
    case 'assertChildPlacement':
      assertChildPlacement(g, text(op, 'parentId'), text(op, 'method'))
      return encode(undefined)
    case 'assertGroupPlacement':
      assertGroupPlacement(g, text(op, 'parentId'), textList(op, 'memberIds'), text(op, 'method'))
      return encode(undefined)
    case 'assertNodeMovable':
      assertNodeMovable(g, text(op, 'id'), text(op, 'method'))
      return encode(undefined)
    default:
      return undefined
  }
}

/**
 * The S4 and S6 operations, for slice drivers that chain them (the pen reader): the encoded result,
 * or `undefined` for an op they leave to S3 (`variableOps`) or S1.
 */
export const instanceOps: ExtraOps = (name, op, run) =>
  sliceOps(name, op, run) ?? variationOps(name, op, run)

/** Runs `script` with the S1, S3, S4 and S6 operations on a fresh graph; see the file comment. */
export function runInstancesScript(script: string): string {
  return runGraphScriptWith(script, (name, op, run) => instanceOps(name, op, run) ?? variableOps(name, op, run))
}
