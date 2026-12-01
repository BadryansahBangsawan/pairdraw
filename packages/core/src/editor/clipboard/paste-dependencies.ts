import type { Vector } from '@pairdraw/scene-graph/primitives'

import type { PasteHistoryOperation } from './paste/replace'

/** The undo entry a paste pushes once its layers are in the document. */
export type PushCreatedNodesUndo = (
  created: string[],
  previousSelection: Set<string>,
  label?: string,
  operation?: PasteHistoryOperation
) => void

/** What a clipboard paste needs from its host, shared by the code and styled-HTML pastes. */
export interface PasteDependencies {
  pushCreatedNodesUndo: PushCreatedNodesUndo
  placeForeignPaste: (nodeIds: string[], parentId: string, cursor?: Vector) => void
  loadFontsForNodes: (nodeIds: string[]) => Promise<unknown>
}
