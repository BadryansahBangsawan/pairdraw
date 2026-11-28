import type { SceneGraph } from '../graph'

/** A slot-content assignment the reader dropped because another instance owns the frame. */
export interface DuplicateSlotContentAssignment {
  instanceId: string
  propertyId: string
  frameId: string
}

/**
 * Re-establishes one-owner-per-slot-content-frame on a graph read from a file, where nothing
 * prevented two instances naming the same frame. Keeps the first owner in document order and
 * clears the later assignment, without marking the cleared instance as edited by the user.
 */
export function dropDuplicateSlotContentAssignments(
  graph: SceneGraph
): DuplicateSlotContentAssignment[] {
  const owners = new Map<string, string>()
  const dropped: DuplicateSlotContentAssignment[] = []
  for (const instance of graph.nodes.values()) {
    if (instance.type !== 'INSTANCE') continue
    const assignments = instance.componentPropertyAssignments
    const droppedHere = new Set<string>()
    for (const [propertyId, frameId] of Object.entries(assignments)) {
      if (frameId === '' || graph.getNode(frameId)?.type !== 'FRAME') continue
      const owner = owners.get(frameId)
      if (owner === undefined) {
        owners.set(frameId, instance.id)
        continue
      }
      if (owner === instance.id) continue
      droppedHere.add(propertyId)
      dropped.push({ instanceId: instance.id, propertyId, frameId })
    }
    if (droppedHere.size > 0) {
      const kept = Object.fromEntries(
        Object.entries(assignments).filter(([propertyId]) => !droppedHere.has(propertyId))
      )
      graph.applyImportedStateDuring(() =>
        graph.updateNode(instance.id, { componentPropertyAssignments: kept })
      )
    }
  }
  return dropped
}
