/**
 * Fixed-seed generator of S2 driver scripts: a random tree of turned, flipped, masked, clipped,
 * hidden and locked layers built with S1 operations, then spatial queries at points around the
 * layers, mixed with moves, deletes and group fits so the position cache goes stale.
 * Ids are the counter ids: the page is "0:2" and the k-th created layer "0:(k+2)"; parents are
 * only types that accept children, so every creation succeeds.
 */
import { prng } from '../core/generate.ts'
import { blob } from './hand.ts'

const PAGE = '0:2'
const CONTAINERS = ['FRAME', 'FRAME', 'GROUP', 'SECTION', 'COMPONENT', 'INSTANCE', 'BOOLEAN_OPERATION', 'COMPONENT_SET']
const LEAVES = ['RECTANGLE', 'ELLIPSE', 'TEXT', 'LINE', 'VECTOR', 'STAR', 'POLYGON', 'SLICE', 'ROUNDED_RECTANGLE']
const ROTATIONS = [0, 0, 0, 0, 15, 30, 45, 90, -90, 180, -135]
const QUERIES = [
  'hitTest',
  'hitTestDeep',
  'hitTestSelectable',
  'hitTestSelectable',
  'hitTestOpenContainer',
  'hitTestDropTarget',
  'isPointInNode',
  'isOpenContainer',
  'hitTestDeepInRect',
  'clippingMasks',
  'isPointMaskedOut',
  'showsPaint',
  'drawnChildIds',
  'getWorldMatrix',
  'getAxisAlignedWorldBounds',
  'getAxisAlignedBoundsInParent',
  'coordinate.getAbsolutePosition',
  'getAbsoluteRotation',
  'getAbsolutePositionFull',
  'getNodeLocalMatrix',
  'getNodeWorldBounds',
  'getWorldHandles',
  'getParentToContainerMatrix',
  'computeAbsoluteBounds',
  'polygonVertices',
  'computeSnap',
  'computeSelectionBounds',
  'spacingTargets',
  'groupBounds',
  'fitEnclosingGroups',
  'getAbsolutePosition'
]

interface Layer {
  id: string
  type: string
  parent: string
  children: string[]
}

class Generator {
  private readonly layers: Layer[] = []
  private readonly ops: unknown[] = []

  constructor(private readonly random: () => number) {}

  private int(n: number): number {
    return Math.floor(this.random() * n)
  }

  private pick<T>(list: readonly T[]): T {
    return list[this.int(list.length)]
  }

  private chance(p: number): boolean {
    return this.random() < p
  }

  private coord(): number {
    return this.int(320) - 40
  }

  private paint(): Record<string, unknown> {
    const a = this.pick([0, 0.5, 1])
    if (this.chance(0.3))
      return {
        type: 'GRADIENT_LINEAR',
        opacity: 1,
        visible: true,
        color: { r: 0, g: 0, b: 0, a: 1 },
        gradientStops: [{ position: 0, color: { r: 0, g: 0, b: 0, a } }]
      }
    return { type: this.pick(['SOLID', 'SOLID', 'IMAGE']), color: { r: 1, g: 0, b: 0, a }, opacity: this.pick([0, 1]), visible: this.chance(0.85) }
  }

  private overrides(type: string): Record<string, unknown> {
    const o: Record<string, unknown> = {
      x: this.coord(),
      y: this.coord(),
      width: this.chance(0.1) ? 0 : this.int(150) + 1,
      height: this.chance(0.1) ? 0 : this.int(150) + 1
    }
    if (this.chance(0.35)) o.rotation = this.pick(ROTATIONS)
    if (this.chance(0.15)) o.flipX = true
    if (this.chance(0.15)) o.flipY = true
    if (this.chance(0.1)) o.visible = false
    if (this.chance(0.1)) o.locked = true
    if (this.chance(0.04)) o.internalOnly = true
    if (this.chance(0.2)) o.isMask = true
    if (this.chance(0.3)) o.fills = [this.paint()]
    if (this.chance(0.15)) o.strokes = [{ ...this.paint(), weight: 2, align: 'CENTER' }]
    if (type === 'FRAME' || type === 'COMPONENT' || type === 'INSTANCE') {
      if (this.chance(0.3)) o.clipsContent = true
      if (this.chance(0.3)) o.layoutMode = this.pick(['HORIZONTAL', 'VERTICAL'])
      if (this.chance(0.3)) o.itemReverseZIndex = true
    }
    if (type === 'RECTANGLE' || type === 'ROUNDED_RECTANGLE') {
      if (this.chance(0.4)) o.cornerRadius = this.int(60)
      if (this.chance(0.2)) {
        o.independentCorners = true
        o.topLeftRadius = this.int(80)
        o.topRightRadius = this.int(10)
        o.bottomRightRadius = this.int(80) - 5
        o.bottomLeftRadius = 0
      }
    }
    if (type === 'STAR' || type === 'POLYGON') {
      o.pointCount = this.int(8) + 2
      if (type === 'STAR') o.starInnerRadius = this.pick([0.3, 0.5, 0.9])
    }
    if (type === 'VECTOR' && this.chance(0.7)) {
      const w = Number(o.width)
      const h = Number(o.height)
      o.fillGeometry = [
        { commandsBlob: blob([[1, 0, 0], [2, w, 0], [4, w, h / 2, w / 2, h, 0, h], [3, w / 3, h / 2, 0, 0], [0]]), windingRule: 'NONZERO' }
      ]
    }
    return o
  }

  private create(type: string, parent: Layer | null): void {
    const id = `0:${this.layers.length + 3}`
    this.ops.push({ op: 'createNode', type, parent: parent?.id ?? PAGE, overrides: this.overrides(type) })
    this.layers.push({ id, type, parent: parent?.id ?? PAGE, children: [] })
    parent?.children.push(id)
  }

  build(size: number): void {
    for (let i = 0; i < size; i++) {
      const parents = this.layers.filter((l) => CONTAINERS.includes(l.type))
      const parent = parents.length > 0 && this.chance(0.7) ? this.pick(parents) : null
      this.create(this.chance(0.4) ? this.pick(CONTAINERS) : this.pick(LEAVES), parent)
    }
  }

  private id(): string {
    return this.chance(0.03) ? 'missing' : this.pick(this.layers).id
  }

  private ids(): string[] {
    return Array.from({ length: this.int(4) }, () => this.id())
  }

  private scope(): string {
    const containers = this.layers.filter((l) => CONTAINERS.includes(l.type))
    return containers.length > 0 && this.chance(0.25) ? this.pick(containers).id : PAGE
  }

  private rect(): Record<string, number> {
    return { x: this.coord(), y: this.coord(), width: this.int(200), height: this.int(200) }
  }

  // eslint-disable-next-line complexity -- one case per query
  query(): void {
    const px = this.coord()
    const py = this.coord()
    const name = this.pick(QUERIES)
    const ops = this.ops
    switch (name) {
      case 'hitTest':
        ops.push(this.chance(0.5) ? { op: name, px, py } : { op: name, px, py, scopeId: this.scope() })
        return
      case 'hitTestDeep':
        ops.push({ op: name, px, py, scopeId: this.scope(), pad: this.pick([0, 0, 3]) })
        return
      case 'hitTestSelectable':
        ops.push({ op: name, px, py, scopeId: this.scope(), selectedIds: this.ids(), pad: this.pick([0, 2]), locked: this.chance(0.2) })
        return
      case 'hitTestOpenContainer':
        ops.push({ op: name, px, py, scopeId: this.scope() })
        return
      case 'hitTestDropTarget':
        ops.push(
          this.chance(0.3)
            ? { op: name, px, py, excludeIds: this.ids(), componentSetIds: this.ids() }
            : { op: name, px, py, excludeIds: this.ids() }
        )
        return
      case 'isPointInNode':
        ops.push({ op: name, nodeId: this.id(), px, py })
        return
      case 'isOpenContainer':
        ops.push({ op: name, nodeId: this.id() })
        return
      case 'hitTestDeepInRect':
        ops.push({ op: name, rect: this.rect(), scopeId: this.scope() })
        return
      case 'clippingMasks': {
        const parent = this.pick(this.layers)
        ops.push({ op: name, childIds: parent.children.length > 0 ? parent.children : this.ids() })
        return
      }
      case 'isPointMaskedOut':
        ops.push({ op: name, masks: this.ids(), px, py })
        return
      case 'getAxisAlignedBoundsInParent':
        ops.push({ op: name, ids: this.ids(), parentId: this.scope() })
        return
      case 'computeAbsoluteBounds':
      case 'computeSelectionBounds':
        ops.push({ op: name, ids: this.ids() })
        return
      case 'getNodeLocalMatrix':
        ops.push(this.chance(0.5) ? { op: name, id: this.id() } : { op: name, id: this.id(), position: { x: px, y: py } })
        return
      case 'getWorldHandles':
        ops.push(this.chance(0.5) ? { op: name, id: this.id() } : { op: name, id: this.id(), localRect: this.rect() })
        return
      case 'computeSnap':
        ops.push({ op: name, movingIds: this.ids(), movingBounds: this.rect(), ids: this.layers.map((l) => l.id), threshold: this.pick([5, 5, 20]) })
        return
      case 'spacingTargets':
        ops.push({ op: name, movingIds: this.ids(), ids: this.layers.map((l) => l.id) })
        return
      case 'groupBounds':
        ops.push({ op: name, childIds: this.ids(), parentId: this.scope(), origin: { x: px, y: py } })
        return
      case 'fitEnclosingGroups': {
        const groups = this.layers.filter((l) => l.type === 'GROUP' || l.type === 'BOOLEAN_OPERATION')
        const parents = groups.length > 0 ? [this.pick(groups).id, ...this.ids()] : this.ids()
        ops.push({ op: name, parentIds: parents, then: this.pick([[], ['undo'], ['undo', 'redo'], ['redo']]) })
        return
      }
      default:
        ops.push({ op: name, id: this.id() })
    }
  }

  /** An S1 change between queries: a move, a resize, a turn or a delete. */
  change(): void {
    const id = this.pick(this.layers).id
    const roll = this.random()
    if (roll < 0.5) this.ops.push({ op: 'updateNode', id, changes: { x: this.coord(), y: this.coord() } })
    else if (roll < 0.7) this.ops.push({ op: 'updateNode', id, changes: { rotation: this.pick(ROTATIONS), flipX: this.chance(0.3) } })
    else if (roll < 0.85) this.ops.push({ op: 'updateNode', id, changes: { visible: this.chance(0.5), locked: this.chance(0.2) } })
    else this.ops.push({ op: 'deleteNode', id })
  }

  script(queries: number): unknown[] {
    for (let i = 0; i < queries; i++) {
      if (this.chance(0.15)) this.change()
      this.query()
    }
    return this.ops
  }
}

/** `count` scripts of a random tree of `size` layers and `queries` queries, from `seed`. */
export function generateScripts(seed: number, count: number, size: number, queries: number): unknown[][] {
  const random = prng(seed)
  return Array.from({ length: count }, () => {
    const generator = new Generator(random)
    generator.build(Math.max(1, Math.floor(size / 2) + Math.floor(random() * size)))
    return generator.script(queries)
  })
}

/** Queries on top of `prefix` (a `loadSnapshot` of fixture layers `ids`), from `seed`. */
export function snapshotQueries(seed: number, prefix: unknown[], ids: string[], pages: string[], queries: number): unknown[] {
  const random = prng(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const ops: unknown[] = [...prefix]
  const coord = () => Math.floor(random() * 1600) - 100
  for (let i = 0; i < queries; i++) {
    const px = coord()
    const py = coord()
    const scopeId = pick(pages)
    const id = pick(ids)
    switch (Math.floor(random() * 8)) {
      case 0:
        ops.push({ op: 'hitTest', px, py, scopeId })
        break
      case 1:
        ops.push({ op: 'hitTestDeep', px, py, scopeId, pad: 2 })
        break
      case 2:
        ops.push({ op: 'hitTestSelectable', px, py, scopeId, selectedIds: [id] })
        break
      case 3:
        ops.push({ op: 'hitTestDeepInRect', rect: { x: px, y: py, width: 400, height: 300 }, scopeId })
        break
      case 4:
        ops.push({ op: 'getAbsolutePositionFull', id })
        break
      case 5:
        ops.push({ op: 'hitTestDropTarget', px, py, excludeIds: [id], scopeId })
        break
      case 6:
        ops.push({ op: 'computeAbsoluteBounds', ids: [id, pick(ids)] })
        break
      default:
        ops.push({ op: 'hitTestOpenContainer', px, py, scopeId })
    }
  }
  return ops
}
