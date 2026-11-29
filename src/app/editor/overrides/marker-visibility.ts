/** Whether a row's marker may show: one layer is selected and it is the row's layer. */
export function canShowOverrideMarker(
  nodeId: string | undefined,
  selectedIds: ReadonlySet<string>,
  canOverride: (id: string) => boolean
): boolean {
  return (
    nodeId !== undefined && selectedIds.size === 1 && selectedIds.has(nodeId) && canOverride(nodeId)
  )
}
