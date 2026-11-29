import type { LayoutGrid, SceneNode } from '@pairdraw/scene-graph'
import { listBindingsAfterEdit } from '@pairdraw/scene-graph/variables'

/** The list and binding changes one grid add/remove makes on a frame. */
export interface GridListEdit {
  layoutGrids: LayoutGrid[]
  boundVariables: Record<string, string>
}

/**
 * `grids` after an add, remove or reorder, with each grid binding moved to the position its grid
 * now has or dropped with a removed grid.
 */
export function gridListEdit(
  node: Pick<SceneNode, 'boundVariables'>,
  grids: readonly LayoutGrid[],
  sources: readonly (number | null)[]
): GridListEdit {
  return {
    layoutGrids: grids.map((grid) => structuredClone(grid)),
    boundVariables: listBindingsAfterEdit(node.boundVariables, 'layoutGrids', sources)
  }
}
