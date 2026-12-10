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

interface SyncNode {
  id: string
  type: string
  parentId: string | null
}

/** The nodes a script leaves and each op's result, through the driver. */
function runSync(ops: Op[]): { nodes: SyncNode[]; results: unknown[] } {
  const result: unknown = JSON.parse(runInstancesScript(JSON.stringify(ops)))
  const nodes = isRecord(result) && Array.isArray(result.nodes) ? result.nodes : []
  const results = isRecord(result) && Array.isArray(result.results) ? result.results : []
  return {
    results,
    nodes: nodes.flatMap((node: unknown) =>
      isRecord(node) && typeof node.id === 'string' && typeof node.type === 'string'
        ? [{ id: node.id, type: node.type, parentId: typeof node.parentId === 'string' ? node.parentId : null }]
        : []
    )
  }
}

/** The id an op's result names, when it made something. */
function madeId(result: unknown): string | undefined {
  return isRecord(result) && typeof result.ok === 'string' ? result.ok : undefined
}

const SYNC_LAYER_TYPES = ['RECTANGLE', 'TEXT', 'FRAME', 'ELLIPSE', 'VECTOR']
const CONSTRAINTS = ['MIN', 'MAX', 'CENTER', 'STRETCH', 'SCALE']
const solid = (r: number) => [{ type: 'SOLID', color: { r, g: 0.5, b: 0.2, a: 1 }, opacity: 1, visible: true }]
const shadow = (radius: number) => [
  { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.5 }, offset: { x: 1, y: 2 }, radius, spread: 0, visible: true }
]

/**
 * Fixed-seed generator of instance sync scripts: one or two components with layers, instances
 * of them (nested ones included), then edits to the components and the copies — paints, sizes,
 * constraints, layers added, removed and moved out and back, recorded overrides, bound variables,
 * text and visibility properties — each followed now and then by `syncInstances`, `syncInstance`,
 * `syncInstancesTogether`, a swap, or a replaced layer restored.
 */
export function generateSyncScripts(seed: number, count: number, length: number): Op[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const int = (max: number) => Math.floor(random() * max)
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    const layout = pick([{}, {}, { layoutMode: 'HORIZONTAL', itemSpacing: 4 }, { layoutMode: 'VERTICAL', itemSpacing: 2 }])
    const ops: Op[] = [
      { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'C', width: 100, height: 60, ...layout } }
    ]
    const first = madeId(runSync(ops).results[0]) ?? '0:3'
    const childOf = (type: string, parent: string, i: number): Op => ({
      op: 'createNode',
      type,
      parent,
      overrides: {
        name: `${type[0]}${i % 3}`,
        x: int(40),
        y: int(30),
        width: 10 + int(40),
        height: 10 + int(30),
        horizontalConstraint: pick(CONSTRAINTS),
        verticalConstraint: pick(CONSTRAINTS),
        ...(type === 'TEXT' ? { text: `t${i}`, textAutoResize: pick(['NONE', 'HEIGHT', 'WIDTH_AND_HEIGHT']) } : {}),
        ...(random() < 0.5 ? { fills: solid(random()) } : {})
      }
    })
    for (let i = 0; i < 2 + int(3); i++) ops.push(childOf(pick(SYNC_LAYER_TYPES), first, i))
    if (random() < 0.5) {
      ops.push({ op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'D', width: 40, height: 40 } })
    }
    if (random() < 0.4) {
      ops.push({ op: 'createCollection', name: 'Theme' })
    }
    for (let i = 0; i < 2; i++) ops.push({ op: 'createInstance', componentId: first, parent: '0:2' })
    let run = runSync(ops)
    let nodes = run.nodes
    const made = ops.findIndex((op) => op.op === 'createCollection')
    const collection = made >= 0 ? madeId(run.results[made]) : undefined
    const parked: string[] = []
    let variables: Array<{ id: string; type: string }> = []
    for (let i = 0; i < length; i++) {
      const of = (type: string) => nodes.filter((node) => node.type === type).map((node) => node.id)
      const components = of('COMPONENT')
      const instances = of('INSTANCE')
      const inComponent = nodes.filter((node) => node.parentId !== null && components.includes(node.parentId)).map((node) => node.id)
      const inInstance = nodes.filter((node) => node.parentId !== null && instances.includes(node.parentId)).map((node) => node.id)
      const all = nodes.map((node) => node.id)
      const layer = () => (inComponent.length > 0 && random() < 0.85 ? pick(inComponent) : pick(all))
      const copy = () => (inInstance.length > 0 ? pick(inInstance) : pick(all))
      const roll = random()
      let op: Op
      if (roll < 0.22) {
        const changes = pick<Record<string, unknown>>([
          { opacity: 0.25 + int(3) / 4 },
          { width: 5 + int(80) },
          { height: 5 + int(60) },
          { x: int(60), y: int(40) },
          { fills: solid(random()) },
          { strokes: solid(random()).map((paint) => ({ ...paint, align: 'INSIDE', weight: 2 })), strokeWeight: 1 + int(4) },
          { strokeWeight: 1 + int(6) },
          { name: `R${i}` },
          { visible: random() < 0.5 },
          { text: `T${i}` },
          { cornerRadius: int(12) },
          { rotation: int(4) * 15 },
          { effects: shadow(int(8)) },
          { horizontalConstraint: pick(CONSTRAINTS), verticalConstraint: pick(CONSTRAINTS) },
          { layoutPositioning: 'ABSOLUTE' },
          { fontSize: 10 + int(10) }
        ])
        op = { op: 'updateNode', id: random() < 0.15 ? pick(components.length > 0 ? components : all) : layer(), changes }
      } else if (roll < 0.3) {
        op = { op: 'updateNode', id: copy(), changes: pick<Record<string, unknown>>([{ opacity: 0.5 }, { fills: solid(0.9) }, { name: `O${i}` }, { width: 33 }]) }
      } else if (roll < 0.36) {
        op = childOf(pick(SYNC_LAYER_TYPES), pick(components.length > 0 ? components : all), i)
      } else if (roll < 0.4) {
        op = { op: 'deleteNode', id: layer() }
      } else if (roll < 0.46) {
        if (parked.length > 0 && random() < 0.6) {
          op = { op: 'reparentNode', id: parked.pop() ?? layer(), parent: pick(components.length > 0 ? components : all) }
        } else {
          const id = layer()
          parked.push(id)
          op = { op: 'reparentNode', id, parent: '0:2' }
        }
      } else if (roll < 0.53 && instances.length > 0) {
        const target = copy()
        const instance = pick(instances)
        const field = pick(['opacity', 'fills', 'width', 'text', 'visible', 'boundVariables', 'strokeWeight', 'name'])
        const descendants = random() < 0.8 ? [[target, { $map: [[field, true]] }]] : []
        const self = random() < 0.3 ? [[pick(['fills', 'width', 'opacity']), true]] : []
        op = { op: 'updateNode', id: instance, changes: { instanceOverrides: { descendants: { $map: descendants }, self: { $map: self } } } }
      } else if (roll < 0.66) {
        op = { op: 'syncInstances', componentId: random() < 0.95 ? pick(components.length > 0 ? components : all) : 'nope' }
      } else if (roll < 0.7 && instances.length > 0) {
        op = { op: 'syncInstance', id: pick(instances) }
      } else if (roll < 0.72) {
        op = { op: 'syncInstancesTogether', componentIds: components.slice(0, 2) }
      } else if (roll < 0.76 && components.length > 0) {
        op = { op: 'createInstance', componentId: pick(components), parent: random() < 0.5 ? pick(components) : '0:2' }
      } else if (roll < 0.8 && instances.length > 0 && components.length > 0) {
        const options = pick([undefined, { keepName: true }, { restoreOverrides: false }, { keepName: false, restoreOverrides: true }])
        op = { op: 'swapInstanceComponent', id: pick(instances), componentId: pick(components), ...(options ? { options } : {}) }
      } else if (roll < 0.84 && inInstance.length > 0) {
        op = { op: 'replaceInstanceLayer', id: copy(), replacement: pick(all) }
      } else if (roll < 0.87) {
        op = { op: 'restoreReplacedLayer', id: random() < 0.7 ? copy() : pick(all) }
      } else if (roll < 0.95 && collection) {
        if (variables.length === 0 || random() < 0.25) {
          const type = pick(['COLOR', 'FLOAT'])
          op = {
            op: 'createVariable',
            name: `v${i}`,
            type,
            collectionId: collection,
            value: type === 'COLOR' ? { r: random(), g: 0, b: 1, a: 1 } : 1 + int(20)
          }
        } else {
          const variable = pick(variables)
          const field =
            variable.type === 'COLOR'
              ? pick(['fills/0/color', 'strokes/0/color', 'effects/0/color'])
              : pick(['opacity', 'width', 'cornerRadius', 'strokeWeight', 'effects/0/radius', 'itemSpacing', 'fontSize', 'lineHeight'])
          op = { op: 'bindVariable', nodeId: random() < 0.8 ? layer() : copy(), field, variableId: variable.id }
        }
      } else if (roll < 0.99 && random() < 0.6) {
        const frames = of('FRAME')
        const property = pick(['pTEXT', 'pBOOLEAN', 'slot0', 'slot1'])
        op = pick<Op>([
          { op: 'applyComponentPropertyValue', id: pick(instances.length > 0 ? instances : all), propertyId: property, value: pick(['true', 'false', `w${i}`]) },
          { op: 'removeComponentProperty', id: pick(components.length > 0 ? components : all), propertyId: property },
          { op: 'recordInstanceOverride', id: copy(), fields: [pick(['opacity', 'fills', 'name', 'variableModes', 'text', 'nope'])] },
          { op: 'createSlotProperty', id: pick(frames.length > 0 ? frames : all), propertyId: `slot${int(2)}` },
          { op: pick(['claimSlotContent', 'resetSlotContent', 'clearSlotContent']), id: copy() },
          { op: pick(['assertChildPlacement', 'childPlacementRefusal']), parentId: copy(), method: 'appendChild' },
          { op: pick(['assertNodeMovable', 'nodeMovementRefusal']), id: copy(), method: 'move' },
          { op: 'canReplaceInstanceLayer', id: copy() },
          { op: 'updateSlotProperty', ownerId: pick(components.length > 0 ? components : all), propertyId: `slot${int(2)}`, patch: { name: `S${i}`, slotSettings: { maxChildren: int(4) } } },
          { op: 'snapshotSlotClaim', id: copy() },
          { op: 'restoreSlotClaim', id: copy(), ops: [{ op: pick(['claimSlotContent', 'resetSlotContent', 'clearSlotContent']), id: copy() }] },
          { op: 'updateNode', id: pick(instances.length > 0 ? instances : all), changes: { componentPropertyAssignments: { [`slot${int(2)}`]: pick(frames.length > 0 ? frames : all) } } },
          { op: 'dropDuplicateSlotContentAssignments' }
        ])
      } else if (roll < 0.99 && components.length > 0) {
        const component = pick(components)
        const kind = pick(['TEXT', 'BOOLEAN'])
        const property = `p${kind}`
        op = pick<Op>([
          {
            op: 'updateNode',
            id: component,
            changes: { componentPropertyDefinitions: [{ id: property, name: kind, type: kind, defaultValue: kind === 'TEXT' ? 'd' : 'true' }] }
          },
          { op: 'updateNode', id: layer(), changes: { componentPropertyReferences: [{ field: kind === 'TEXT' ? 'TEXT' : 'VISIBLE', propertyId: property }] } },
          { op: 'updateNode', id: pick(instances.length > 0 ? instances : all), changes: { componentPropertyAssignments: { [property]: kind === 'TEXT' ? `a${i}` : pick(['true', 'false']) } } }
        ])
      } else {
        op = { op: 'getNode', id: copy() }
      }
      ops.push(op)
      run = runSync(ops)
      nodes = run.nodes
      const id = madeId(run.results.at(-1))
      if (op.op === 'createVariable' && id) variables = [...variables, { id, type: String(op.type) }]
    }
    scripts.push(ops)
  }
  return scripts
}
