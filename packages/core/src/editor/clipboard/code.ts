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
import { bindCodeTokens, codeLayerNodes } from '#core/io/formats/code'
import { computeAllLayouts, layoutAuthoredNodes } from '#core/layout'

import type { PasteHistoryOperation } from './paste/replace'

/** What a pasted code layer tree could not keep, plus what the target document bound. */
export interface CodePasteReport {
  placeholders: number
  componentsAsFrames: number
  droppedProps: number
  approximations: number
  imagesAsPlaceholders: number
  layers: number
  variantsStripped: number
  tokensBound: number
  tokensAmbiguous: number
}

export interface CodePasteResult {
  ids: string[]
  report: CodePasteReport
}

type PushCreatedNodesUndo = (
  created: string[],
  previousSelection: Set<string>,
  label?: string,
  operation?: PasteHistoryOperation
) => void

interface CodePasteDependencies {
  pushCreatedNodesUndo: PushCreatedNodesUndo
  placeForeignPaste: (nodeIds: string[], parentId: string, cursor?: Vector) => void
  loadFontsForNodes: (nodeIds: string[]) => Promise<unknown>
}

/**
 * Paste of the layers a pasted JSX or HTML source draws: the target document's variables bind to
 * matching colours and numbers first, then the layers land as any foreign paste does, in one undo
 * step, and the report says what the paste could not keep.
 */
export function createCodePasteActions(ctx: EditorContext, deps: CodePasteDependencies) {
  async function pasteCode(
    source: SceneGraph,
    report: CodePasteReport,
    cursorPos?: Vector
  ): Promise<CodePasteResult> {
    const page = source.getPages().at(0)
    const rootIds = page?.childIds ?? []
    if (rootIds.length === 0) return { ids: [], report }

    const created = ctx.undo.runBatch('Paste code', () => {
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
      // Bound after the transfer: the layers now hold the document's own variable IDs.
      bindCodeTokens(codeLayerNodes(ctx.graph, ids), ctx.graph, report)
      layoutAuthoredNodes(ctx.graph, ids)
      deps.placeForeignPaste(ids, parentId, cursorPos)
      computeAllLayouts(ctx.graph, ctx.state.currentPageId)
      ctx.setSelectedIds(new Set(ids))
      deps.pushCreatedNodesUndo(ids, previousSelection, 'Paste code', operation)
      return ids
    })
    if (created.length === 0) return { ids: created, report }
    await deps.loadFontsForNodes(created)
    ctx.requestRender()
    return { ids: created, report }
  }

  return { pasteCode }
}
