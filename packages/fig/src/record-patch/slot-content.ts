import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { guidToString } from '@pairdraw/kiwi/fig/guid'
import { orderKeyBetween } from '@pairdraw/scene-graph/order-keys'

import {
  assignedSlotContent,
  forEachOverrideRecord,
  type ComponentPropAssignment
} from '../instance-overrides/types'

/**
 * The content frames a record assigns, to its own slots and through its overrides to the slots
 * of instances nested in it, as `session:local`.
 */
export function assignedSlotContentIds(record: NodeChange): string[] {
  const ids: string[] = []
  forEachOverrideRecord(record, (entry) => {
    const assignments = entry.componentPropAssignments as ComponentPropAssignment[] | undefined
    for (const assignment of assignments ?? []) {
      const guid =
        assignedSlotContent(assignment.varValue?.value) ?? assignedSlotContent(assignment.value)
      if (guid) ids.push(guidToString(guid))
    }
  })
  return ids
}

interface SlotContentEntry<Value> {
  id: string | undefined
  type: string | undefined
  value: Value
}

/**
 * The archive records that go with the content frames instances stop assigning. Figma keeps an
 * instance's slot content as a frame of its own on the internal canvas, so a patch that rewrites
 * or removes an instance leaves the frame its archive record assigned unless that frame goes
 * too, and an instance inside a frame that goes takes its own frames with it. `below` names the
 * records under some roots, those included, that the patch does not write elsewhere.
 */
export function releasedSlotContent<Value>(
  archive: ReadonlyArray<SlotContentEntry<Value>>,
  written: ReadonlyMap<string, { value: NodeChange }>,
  removed: ReadonlySet<string>,
  decode: (value: Value) => NodeChange,
  below: (roots: readonly string[]) => Set<string>
): Set<string> {
  const kept = new Set(
    [...written.values()].flatMap((entry) => assignedSlotContentIds(entry.value))
  )
  const released = new Set<string>()
  const instances = (ids: ReadonlySet<string>) =>
    archive.filter((entry) => entry.type === 'INSTANCE' && !!entry.id && ids.has(entry.id))
  const roots = (entries: ReadonlyArray<SlotContentEntry<Value>>) =>
    entries.flatMap((entry) =>
      assignedSlotContentIds(decode(entry.value)).filter(
        (id) => !kept.has(id) && !released.has(id) && !removed.has(id)
      )
    )
  let pending = roots(instances(new Set([...written.keys(), ...removed])))
  while (pending.length > 0) {
    const gone = new Set([...below(pending)].filter((id) => !released.has(id) && !removed.has(id)))
    for (const id of gone) released.add(id)
    pending = roots(instances(gone))
  }
  return released
}

interface PlacedEntry {
  id: string | undefined
  parent: string | undefined
  parentIndex: NodeChange['parentIndex']
  value: unknown
}

/**
 * New content frames go after the last record on their canvas, as new variables do, so none
 * shares a position with what the archive keeps there.
 */
export function placeNewSlotContent(
  entries: ReadonlyArray<PlacedEntry>,
  archiveIds: ReadonlySet<string>
): void {
  const placed = entries.filter(
    (entry): entry is PlacedEntry & { value: NodeChange; parent: string } =>
      !!entry.parent &&
      !(entry.id && archiveIds.has(entry.id)) &&
      !(entry.value instanceof Uint8Array) &&
      (entry.value as NodeChange & { isSlotContent?: boolean }).isSlotContent === true
  )
  if (placed.length === 0) return
  const last = new Map<string, string>()
  for (const entry of entries) {
    const position = entry.parentIndex?.position
    if (!entry.parent || !position) continue
    if (position > (last.get(entry.parent) ?? '')) last.set(entry.parent, position)
  }
  for (const entry of placed) {
    const position = orderKeyBetween(last.get(entry.parent) ?? null, null)
    const record = entry.value
    if (record.parentIndex) record.parentIndex = { ...record.parentIndex, position }
    entry.parentIndex = record.parentIndex
    last.set(entry.parent, position)
  }
}
