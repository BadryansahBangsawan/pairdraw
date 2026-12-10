/**
 * Parity driver for slice S4 of the Rust SceneGraph (instances): every S1 operation (`core.ts`)
 * plus the instance members of `SceneGraph`, the `instances/` helpers that take the graph, and
 * the component and slot readers of `components/` and `slots/`. The Rust counterpart is `rust/sg-instances-graph-rs`.
 *
 * Ported here: creating and populating instances, detaching them, the component and instance
 * readers, cycles, replaced layers (reading, replacing), assignment overrides and the instance
 * override readers, the component property readers, exposure, the variant sets around a layer,
 * the library definitions page, and the slot frame and limit readers. Not yet ported: syncing (`syncInstances`, `syncInstancesTogether`,
 * `syncInstance`), swapping (`swapInstanceComponent`) and what depends on them; those members
 * fail with `Unported: ...` before the graph sees them, on both sides.
 * The S3 variable operations are not included: `variables.ts` does not export its `ExtraOps`.
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import {
  assignmentOverrideOwner,
  canCreateInstance,
  copyInstanceComponentProps,
  createsComponentCycle,
  cycleSafeParent,
  hasInstanceOverride,
  instanceMainComponent,
  isInShownReplacedLayer,
  isReplacedLayer,
  owningInstance,
  recordAssignmentOverride,
  replaceInstanceLayer,
  replacedComponentLayerId,
  restoreAssignmentOverrideState,
  showsReplacedLayer,
  takeAssignmentOverrideState,
  takesOwnSize,
  walkInstanceSources
} from '../../../packages/scene-graph/src/instances/index.ts'
import { copiedComponentLayerId } from '../../../packages/scene-graph/src/instances/overrides.ts'
import { replacedLayerMatch } from '../../../packages/scene-graph/src/instances/replacements.ts'
import {
  componentPropertyDefinitions,
  componentPropertyOwners,
  exposableInstances,
  exposedInstances,
  findComponentPropertyTarget,
  findComponentPropertyTargets,
  instanceExposureIssue,
  libraryDefinitionsPage,
  propertyOwner,
  resolveComponentPropertyValue,
  variantInstanceFor,
  variantSetsAround
} from '../../../packages/scene-graph/src/components/index.ts'
import {
  canCreateSlot,
  instanceSlotFrames,
  isPreferredComponent,
  nonPreferredLayers,
  ownsSlotContent,
  slotLimitViolations,
  slotOwner,
  slotPropertyId
} from '../../../packages/scene-graph/src/slots/index.ts'
import type { ComponentPropertyDefinition, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { canonicalNodeFields } from './types/check.ts'
import { encode } from './core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  nodeFields,
  optionalBool,
  optionalText,
  runGraphScriptWith,
  text,
  textList
} from './core.ts'

class UnportedError extends Error {
  override name = 'Unported'
}

/** Instance members whose closure (sync, swap) is not ported yet. */
const UNPORTED = new Set([
  'syncInstances',
  'syncInstancesTogether',
  'syncInstance',
  'swapInstanceComponent'
])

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

// eslint-disable-next-line complexity -- one case per operation
const instanceOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  if (UNPORTED.has(name)) throw new UnportedError(`${name} is not ported yet (slice S4)`)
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
    default:
      return undefined
  }
}

/** Runs `script` with the S1 and S4 operations on a fresh graph; see the file comment. */
export function runInstancesScript(script: string): string {
  return runGraphScriptWith(script, instanceOps)
}
