import { boundsOf, holds, type Box, type Place } from './camera'

/** A layer as the reader gives it. */
export interface Layer {
  id: string
  name: string
  kind: string
  depth: number
  hidden: boolean
  w: number
  h: number
  at: Place
}

/** A layer with its place in the tree, by index into the page's list. */
export interface TreeLayer extends Layer {
  parent: number
  /** One past its last descendant. */
  end: number
  /** Its place among its siblings, from 1, and how many they are. */
  position: number
  siblings: number
  /** Whether it and everything it is in is shown. */
  shown: boolean
}

/** Parents and extents for a list that names each layer before what it holds. */
export function treeOf(layers: readonly Layer[]): TreeLayer[] {
  const tree: TreeLayer[] = []
  const open: number[] = []
  const families = new Map<number, number[]>()
  for (const [index, layer] of layers.entries()) {
    while (open.length > layer.depth) {
      const done = open.pop()
      if (done !== undefined) tree[done].end = index
    }
    const parent = open.at(-1) ?? -1
    const family = families.get(parent) ?? []
    family.push(index)
    families.set(parent, family)
    const shown = !layer.hidden && (parent < 0 || tree[parent].shown)
    tree.push({ ...layer, parent, end: layers.length, position: family.length, siblings: 0, shown })
    open.push(index)
  }
  for (const family of families.values())
    for (const index of family) tree[index].siblings = family.length
  return tree
}

export function boxOf(layer: Layer): Box {
  return boundsOf(layer.at, layer.w, layer.h)
}

/** The rows of the list: the top layers, and what lies in the open ones. */
export function rowsOf(tree: readonly TreeLayer[], open: ReadonlySet<number>): number[] {
  const rows: number[] = []
  let index = 0
  while (index < tree.length) {
    rows.push(index)
    index = open.has(index) ? index + 1 : tree[index].end
  }
  return rows
}

/** A layer and everything it is in, from the top. */
export function chainOf(tree: readonly TreeLayer[], index: number): number[] {
  const chain: number[] = []
  for (let at = index; at >= 0; at = tree[at].parent) chain.unshift(at)
  return chain
}

const WHOLE = new Set(['COMPONENT', 'INSTANCE', 'BOOLEAN_OPERATION'])

/**
 * The layer a click on a page point selects: the innermost one drawn there, but a component as a
 * whole first. A click inside the selected layer goes one step into it.
 */
export function layerAt(
  tree: readonly TreeLayer[],
  x: number,
  y: number,
  selected: number
): number {
  let hit = -1
  let index = 0
  while (index < tree.length) {
    const layer = tree[index]
    const group = layer.kind === 'GROUP'
    const inside = layer.shown && (group || holds(layer.at, layer.w, layer.h, x, y))
    if (inside && !group) hit = index
    // What lies outside its frame may still be drawn; only a hidden layer hides all it holds.
    index = layer.shown ? index + 1 : layer.end
  }
  if (hit < 0) return -1
  const chain = chainOf(tree, hit)
  const at = chain.indexOf(selected)
  if (at !== -1 && at < chain.length - 1) return chain[at + 1]
  return chain.find((step) => tree[step].parent >= 0 && WHOLE.has(tree[step].kind)) ?? hit
}
