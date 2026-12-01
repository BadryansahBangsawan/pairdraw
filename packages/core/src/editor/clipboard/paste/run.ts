import type { SceneGraph } from '@pairdraw/scene-graph'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import {
  applyGraphTransfer,
  captureTransferredState,
  prepareGraphTransfer,
  removeGraphTransfer
} from '@pairdraw/scene-graph/transfer'

import { resolvePasteTarget } from '#core/editor/clipboard/paste/target'
import { prepareSlotEdits } from '#core/editor/components/slots'
import type { EditorContext } from '#core/editor/types'
import { computeAllLayouts, layoutAuthoredNodes } from '#core/layout'

import type { PasteDependencies } from './dependencies'
import type { PasteHistoryOperation } from './replace'

/**
 * Places a source graph's roots as one undoable paste, then lays them out, selects them, and
 * reports them to the host. `beforeLayout` binds document tokens once the layers hold this
 * document's ids. Returns the new ids, or none when the source draws nothing.
 */
export function placePastedLayers(
  ctx: EditorContext,
  deps: PasteDependencies,
  source: SceneGraph,
  label: string,
  cursorPos?: Vector,
  beforeLayout?: (ids: string[]) => void
): string[] {
  const page = source.getPages().at(0)
  const rootIds = page?.childIds ?? []
  if (rootIds.length === 0) return []

  return ctx.undo.runBatch(label, () => {
    const previousSelection = new Set(ctx.state.selectedIds)
    const parentId = resolvePasteTarget(ctx)
    if (!prepareSlotEdits(ctx, [parentId])) return []
    const plan = prepareGraphTransfer({
      source,
      rootIds,
      dependencyPageIds: [],
      target: ctx.graph,
      parentId
    })
    let snapshot = plan
    const operation: PasteHistoryOperation = {
      capture: () => {
        snapshot = captureTransferredState(ctx.graph, plan)
      },
      undo: () => removeGraphTransfer(ctx.graph, snapshot),
      redo: () => applyGraphTransfer(ctx.graph, snapshot)
    }
    applyGraphTransfer(ctx.graph, plan)
    const ids = plan.rootIds
    beforeLayout?.(ids)
    layoutAuthoredNodes(ctx.graph, ids)
    deps.placeForeignPaste(ids, parentId, cursorPos)
    computeAllLayouts(ctx.graph, ctx.state.currentPageId)
    ctx.setSelectedIds(new Set(ids))
    deps.pushCreatedNodesUndo(ids, previousSelection, label, operation)
    return ids
  })
}
