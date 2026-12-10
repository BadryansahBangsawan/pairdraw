/**
 * Fixed-seed generator of random S4 driver scripts: components built from layers, instances of
 * them placed anywhere (nested ones included), layers moved and updated, instances detached,
 * populated and deleted, layers replaced, assignment overrides recorded, and the readers
 * asked about random layers. After each operation it reads the nodes through the driver and picks
 * the next targets from the layers that exist.
 */
import { isRecord } from '../core/codec.ts'
import { prng } from '../core/generate.ts'
import { runInstancesScript } from '../instances.ts'

type Op = Record<string, unknown>

interface NodeInfo {
  id: string
  type: string
}

const MAX_NODES = 120
const LAYER_TYPES = ['FRAME', 'RECTANGLE', 'ELLIPSE', 'TEXT', 'GROUP', 'COMPONENT', 'COMPONENT_SET']
const READERS = [
  'getMainComponent',
  'instanceMainComponent',
  'owningInstance',
  'takesOwnSize',
  'assignmentOverrideOwner',
  'takeAssignmentOverrideState',
  'replacedComponentLayerId',
  'isReplacedLayer',
  'showsReplacedLayer',
  'isInShownReplacedLayer',
  'walkInstanceSources',
  'copyInstanceComponentProps'
]

function readNodes(ops: Op[]): NodeInfo[] {
  const result: unknown = JSON.parse(runInstancesScript(JSON.stringify(ops)))
  const nodes = isRecord(result) && Array.isArray(result.nodes) ? result.nodes : []
  return nodes.flatMap((node: unknown) =>
    isRecord(node) && typeof node.id === 'string' && typeof node.type === 'string'
      ? [{ id: node.id, type: node.type }]
      : []
  )
}

export function generateInstanceScripts(seed: number, count: number, length: number): Op[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    const ops: Op[] = []
    let nodes = readNodes(ops)
    for (let i = 0; i < length; i++) {
      const all = nodes.map((node) => node.id)
      const of = (type: string) => nodes.filter((node) => node.type === type).map((node) => node.id)
      const components = of('COMPONENT')
      const instances = of('INSTANCE')
      const containers = nodes
        .filter((node) => ['CANVAS', 'FRAME', 'COMPONENT', 'COMPONENT_SET', 'GROUP', 'INSTANCE'].includes(node.type))
        .map((node) => node.id)
      // Instances of components holding instances grow fast; past the cap only shrink or read.
      const roll = nodes.length > MAX_NODES ? 0.73 + random() * 0.27 : random()
      const any = () => (random() < 0.05 ? 'nope' : pick(all))
      let op: Op
      if (roll < 0.25 || components.length === 0) {
        op = {
          op: 'createNode',
          type: components.length === 0 && random() < 0.6 ? 'COMPONENT' : pick(LAYER_TYPES),
          parent: pick(containers),
          overrides: { name: `L${i}`, x: Math.floor(random() * 50), width: 10 + Math.floor(random() * 90) }
        }
      } else if (roll < 0.45) {
        op = {
          op: 'createInstance',
          componentId: random() < 0.9 ? pick(components) : any(),
          parent: pick(containers),
          ...(random() < 0.3 ? { overrides: { name: `I${i}`, y: 5 } } : {})
        }
      } else if (roll < 0.52) {
        op = { op: 'reparentNode', id: any(), parent: pick(containers) }
      } else if (roll < 0.57) {
        op = { op: 'updateNode', id: any(), changes: random() < 0.5 ? { opacity: 0.5 } : { componentScale: pick([1, 2, 0.5]) } }
      } else if (roll < 0.62 && instances.length > 0) {
        op = { op: 'detachInstance', id: pick(instances) }
      } else if (roll < 0.66) {
        op = { op: 'replaceInstanceLayer', id: any(), replacement: any() }
      } else if (roll < 0.7 && instances.length > 0) {
        op = { op: 'recordAssignmentOverride', id: pick(instances), propertyId: `p#${i}`, value: `v${i}` }
      } else if (roll < 0.73) {
        // No cloneTree: record shifts the ids of a script it varies, which can turn any clone into
        // a clone into the layer's own subtree, whose stack overflow S1 matches only roughly.
        op = { op: 'getInstances', componentId: any() }
      } else if (roll < 0.76) {
        op = { op: 'deleteNode', id: any() }
      } else if (roll < 0.8 && instances.length > 0) {
        op = { op: 'populateInstanceChildren', id: pick(instances), componentId: pick(components), ...(random() < 0.3 ? { mode: 'fig-import' } : {}) }
      } else if (roll < 0.84) {
        op = { op: 'createsComponentCycle', id: any(), parent: pick(containers) }
      } else if (roll < 0.87) {
        op = { op: 'cycleSafeParent', parent: pick(containers), ids: [any(), any()] }
      } else if (roll < 0.9) {
        op = { op: 'getInstances', componentId: pick(components) }
      } else if (roll < 0.92) {
        op = { op: 'replacedLayerMatch', id: any(), ids: [any(), any()] }
      } else if (roll < 0.94 && instances.length > 0) {
        op = { op: 'copiedComponentLayerId', instanceId: pick(instances), id: any() }
      } else {
        op = { op: pick(READERS), id: any() }
      }
      ops.push(op)
      nodes = readNodes(ops)
    }
    scripts.push(ops)
  }
  return scripts
}
