import { groupBy } from 'es-toolkit'

import type { SceneNode } from '@pairdraw/scene-graph'

import { restoreSubtree } from '#core/editor/history/subtree'
import type { EditorContext } from '#core/editor/types'

export type DeletedEntry = {
  id: string
  parentId: string
  index: number
  subtree: Map<string, SceneNode>
}

export function recreateSnapshots(ctx: EditorContext, snapshots: SceneNode[], pageId: string) {
  for (const snapshot of snapshots) {
    ctx.graph.createNode(snapshot.type, snapshot.parentId ?? pageId, {
      ...snapshot,
      childIds: []
    })
  }
}

export function deleteIds(ctx: EditorContext, ids: string[]) {
  for (const id of [...ids].reverse()) ctx.graph.deleteNode(id)
}

/**
 * Puts deleted layers back. Each index was read before any delete, so a parent's layers go back
 * lowest first, which leaves every index free when its layer goes in; layers of different
 * parents keep their reverse order.
 */
export function restoreDeletedEntries(ctx: EditorContext, entries: DeletedEntry[]) {
  const reversed = [...entries].reverse()
  const byParent = groupBy(reversed, (entry) => entry.parentId)
  for (const siblings of Object.values(byParent)) siblings.sort((a, b) => a.index - b.index)
  const ordered = reversed.map((entry) => byParent[entry.parentId].shift() ?? entry)
  for (const { id, parentId, index, subtree } of ordered) {
    const rootSnap = subtree.get(id)
    if (rootSnap) restoreSubtree(ctx.graph, rootSnap, parentId, subtree)
    if (index >= 0) ctx.graph.insertChildAt(id, parentId, index)
  }
}
