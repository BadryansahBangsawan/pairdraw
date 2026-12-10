/**
 * Fixed-seed generator of random S1 driver scripts: rotated, flipped and nested containers,
 * scopes inside scopes, deletes of ancestors, previews followed by restores, clones and moves.
 * After each top-level operation it runs the script so far through the driver and picks the next
 * targets from the nodes that exist, so most operations reach real paths rather than no-ops.
 * Clones never target the source's own subtree: that recurses until the stack overflows in the
 * TS graph (`cloneSubtree` walks a child list it appends to), which no port can match.
 */
import { runGraphScript } from '../core.ts'
import { isRecord } from './codec.ts'

/** mulberry32: a small deterministic PRNG. */
export function prng(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

interface NodeInfo {
  id: string
  type: string
  parentId: string | null
  x: unknown
  y: unknown
  width: unknown
  height: unknown
  rotation: unknown
}

const CONTAINERS = ['FRAME', 'GROUP', 'SECTION', 'COMPONENT', 'BOOLEAN_OPERATION']
const LEAVES = ['RECTANGLE', 'ELLIPSE', 'TEXT', 'LINE', 'VECTOR', 'STAR', 'POLYGON', 'STICKY']
const RARE = ['INSTANCE', 'CONNECTOR', 'SLICE', 'SHAPE_WITH_TEXT', 'COMPONENT_SET', 'SCRIPT']
const SCOPES = [
  'withLayoutMutations',
  'applyDerivedLayoutDuring',
  'applyComponentDerivedDuring',
  'preserveSourceMetadataDuring',
  'applyImportedStateDuring',
  'withBufferedEvents',
  'runOutsideEdits',
  'runPreviewUpdates'
]
const ROTATIONS = [0, 0, 0, 15, 30, 45, 90, -90, 180, -135]
const NAN = { $num: 'NaN' }

function nodesOf(output: string): NodeInfo[] {
  const parsed: unknown = JSON.parse(output)
  if (!isRecord(parsed) || !Array.isArray(parsed.nodes)) return []
  const nodes: NodeInfo[] = []
  for (const node of parsed.nodes) {
    if (!isRecord(node) || typeof node.id !== 'string' || typeof node.type !== 'string') continue
    nodes.push({
      id: node.id,
      type: node.type,
      parentId: typeof node.parentId === 'string' ? node.parentId : null,
      x: node.x,
      y: node.y,
      width: node.width,
      height: node.height,
      rotation: node.rotation
    })
  }
  return nodes
}

class Generator {
  private nodes: NodeInfo[] = []
  private readonly byId = new Map<string, NodeInfo>()
  private fresh = 0

  constructor(private readonly random: () => number) {}

  observe(nodes: NodeInfo[]): void {
    this.nodes = nodes
    this.byId.clear()
    for (const node of nodes) this.byId.set(node.id, node)
  }

  private int(n: number): number {
    return Math.floor(this.random() * n)
  }

  private chance(p: number): boolean {
    return this.random() < p
  }

  private pick<T>(items: readonly T[]): T {
    return items[this.int(items.length)]
  }

  private anyId(): string {
    if (this.nodes.length === 0 || this.chance(0.03)) return 'missing'
    return this.pick(this.nodes).id
  }

  private containerId(): string {
    const containers = this.nodes.filter(
      (n) => CONTAINERS.includes(n.type) || n.type === 'CANVAS' || n.type === 'INSTANCE'
    )
    if (containers.length === 0 || this.chance(0.05)) return this.anyId()
    return this.pick(containers).id
  }

  private within(id: string, ancestor: string): boolean {
    let current = this.byId.get(id)
    for (let steps = 0; current && steps <= this.nodes.length; steps++) {
      if (current.id === ancestor) return true
      current = current.parentId ? this.byId.get(current.parentId) : undefined
    }
    return false
  }

  private geometry(): Record<string, unknown> {
    const fields: Record<string, unknown> = {}
    if (this.chance(0.7)) fields.x = this.int(400) - 100
    if (this.chance(0.7)) fields.y = this.int(400) - 100
    if (this.chance(0.5)) fields.width = 1 + this.int(300)
    if (this.chance(0.5)) fields.height = 1 + this.int(300)
    if (this.chance(0.3)) fields.rotation = this.pick(ROTATIONS)
    if (this.chance(0.15)) fields.flipX = this.chance(0.5)
    if (this.chance(0.15)) fields.flipY = this.chance(0.5)
    if (this.chance(0.03)) fields.x = NAN
    return fields
  }

  private changes(target: string): Record<string, unknown> {
    const changes = this.geometry()
    const node = this.byId.get(target)
    if (this.chance(0.2)) changes.name = `n${this.int(1000)}`
    if (this.chance(0.1)) changes.visible = this.chance(0.7)
    if (this.chance(0.1)) changes.opacity = this.int(101) / 100
    if (this.chance(0.1))
      changes.fills = [
        {
          type: 'SOLID',
          color: { r: this.int(256) / 255, g: 0, b: 1, a: 1 },
          opacity: 1,
          visible: true
        }
      ]
    if (this.chance(0.08)) changes.layoutMode = this.pick(['NONE', 'HORIZONTAL', 'VERTICAL'])
    if (this.chance(0.05)) changes.itemSpacing = this.int(20)
    if (node?.type === 'TEXT' && this.chance(0.4)) changes.text = `t${this.int(100)}`
    if (this.chance(0.03)) changes.name = { $undefined: true }
    return changes
  }

  private createOp(): Record<string, unknown> {
    const roll = this.random()
    let types = RARE
    if (roll < 0.4) types = CONTAINERS
    else if (roll < 0.9) types = LEAVES
    const type = this.pick(types)
    const overrides = this.geometry()
    if (type === 'INSTANCE') {
      const components = this.nodes.filter((n) => n.type === 'COMPONENT')
      if (components.length > 0) overrides.componentId = this.pick(components).id
    }
    if (this.chance(0.05)) {
      return {
        op: 'createNodeWithId',
        id: `g:${++this.fresh}`,
        type,
        parent: this.chance(0.1) ? null : this.containerId(),
        overrides
      }
    }
    return { op: 'createNode', type, parent: this.containerId(), overrides }
  }

  private cloneOp(): Record<string, unknown> {
    const source = this.anyId()
    let parent = this.containerId()
    if (this.within(parent, source)) parent = this.nodes[1]?.id ?? parent
    if (this.within(parent, source)) return { op: 'getAbsoluteBounds', id: source }
    const op: Record<string, unknown> = { op: 'cloneTree', id: source, parent }
    if (this.chance(0.3)) op.overrides = this.geometry()
    return op
  }

  /** A preview of a node, then a restore of what it had. */
  private previewThenRestore(): unknown[] {
    const id = this.anyId()
    const node = this.byId.get(id)
    const preview = this.chance(0.5)
      ? { op: 'updateNodePositionPreview', id, x: this.int(300), y: this.int(300) }
      : { op: 'updateNodePreview', id, changes: this.geometry() }
    const restore = {
      op: 'restoreNodeProperties',
      id,
      changes: node
        ? { x: node.x, y: node.y, width: node.width, height: node.height, rotation: node.rotation }
        : {},
      absent: this.chance(0.1) ? ['opacity'] : []
    }
    return [preview, restore]
  }

  private readOp(): Record<string, unknown> {
    const id = this.anyId()
    switch (this.int(9)) {
      case 0:
        return { op: 'getAbsolutePosition', id }
      case 1:
        return { op: 'getAbsoluteBounds', id }
      case 2:
        return { op: 'pageOf', id }
      case 3:
        return { op: 'flattenTree', parentId: id }
      case 4:
        return { op: 'getChildren', id }
      case 5:
        return { op: 'countDescendants', id }
      case 6:
        return { op: 'closest', id, match: this.pick(['page', 'frame', 'container', 'root']) }
      case 7:
        return { op: 'isDescendant', id, ancestor: this.anyId() }
      default:
        return { op: 'takeSourceMarks' }
    }
  }

  private scopeOp(depth: number): Record<string, unknown> {
    const scope = this.pick(SCOPES)
    const count = 1 + this.int(4)
    const ops: unknown[] = []
    for (let i = 0; i < count; i++) ops.push(...this.next(depth + 1))
    if (this.chance(0.08)) ops.push({ op: 'throw', message: `stop ${this.int(10)}` })
    const op: Record<string, unknown> = { op: scope, ops }
    if (scope === 'applyImportedStateDuring' && this.chance(0.5)) op.generator = 'imported'
    if (scope === 'runPreviewUpdates' && this.chance(0.5)) op.observer = 'record'
    return op
  }

  /** The next operations at `depth` (0 is top level). */
  next(depth: number): unknown[] {
    const roll = this.random()
    if (roll < 0.22) return [this.createOp()]
    if (roll < 0.4) {
      const id = this.anyId()
      return [{ op: 'updateNode', id, changes: this.changes(id) }]
    }
    if (roll < 0.47) return [{ op: 'reparentNode', id: this.anyId(), parent: this.containerId() }]
    if (roll < 0.53) {
      const index = this.pick([0, 0, 1, 2, 5, 99, -1])
      return [{ op: 'insertChildAt', id: this.anyId(), parent: this.containerId(), index }]
    }
    if (roll < 0.58) {
      // Prefer containers, so deletes take whole subtrees.
      const target = this.chance(0.7) ? this.containerId() : this.anyId()
      return [{ op: 'deleteNode', id: target }]
    }
    // Inside a scope the generator does not see earlier nested moves, so it clones only at the top.
    if (roll < 0.62) return depth === 0 ? [this.cloneOp()] : [this.readOp()]
    if (roll < 0.68) return this.previewThenRestore()
    if (roll < 0.8 && depth < 3) return [this.scopeOp(depth)]
    if (roll < 0.82) return [{ op: 'addPage', name: `Page ${this.int(9)}` }]
    if (roll < 0.85) {
      const fields = this.chance(0.5) ? ['x', 'y'] : ['width']
      const op = this.chance(0.5) ? 'addSourceMarks' : 'removeSourceMarks'
      return [{ op, id: this.anyId(), fields }]
    }
    return [this.readOp()]
  }
}

/**
 * `count` scripts of about `length` top-level operations from `seed`, each starting with
 * `prefix` (such as a `loadSnapshot` operation).
 */
export function generateScripts(
  seed: number,
  count: number,
  length: number,
  prefix: unknown[] = []
): unknown[][] {
  const random = prng(seed)
  const scripts: unknown[][] = []
  for (let s = 0; s < count; s++) {
    const generator = new Generator(random)
    const ops: unknown[] = [...prefix]
    generator.observe(nodesOf(runGraphScript(JSON.stringify(ops))))
    const total = Math.max(1, Math.round(length * (0.5 + random())))
    for (let i = 0; i < total; i++) {
      const added = generator.next(0)
      ops.push(...added)
      const output = runGraphScript(JSON.stringify(ops))
      if (output.includes('Maximum call stack size exceeded')) {
        ops.length -= added.length
        continue
      }
      generator.observe(nodesOf(output))
    }
    scripts.push(ops)
  }
  return scripts
}
