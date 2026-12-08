import type { SceneNode } from '@pairdraw/scene-graph'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import type { RenderScheduler } from './cooperative'
import type { TreeNode } from './tree'

export interface RenderOptions {
  x?: number
  y?: number
  /** Each root's position, in the order the roots are written; an entry replaces `x` and `y`. */
  positions?: ReadonlyArray<Partial<Vector>>
  parentId?: string
  /** Called for every layer created from an element, so callers can map source to layers. */
  onNode?: (tree: TreeNode, node: SceneNode) => void
  /** Leave layout to the caller, which lays out once after moving the roots into place. */
  deferLayout?: boolean
  /** How a long render gives the page a turn; the page's own clock and timers by default. */
  scheduler?: RenderScheduler
}
