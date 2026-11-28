import { describe, expect, test } from 'bun:test'

import { normalizeSlotContentOwners } from '#core/kiwi/fig/session/document-state'
import { parseFigFile, readerDiagnostics } from '@pairdraw/core/io/formats/fig'

import { FIXTURES } from '#core-tests/helpers/fig/fixtures'

/**
 * A file from outside Pairdraw could name one slot-content frame from two instances. The reader
 * keeps the first owner in document order and drops the later assignment, with a diagnostic, so
 * the model never starts with two owners of one frame.
 */
describe('slot content ownership on read', () => {
  test('a real file never opens with two owners of one frame', async () => {
    const graph = await parseFigFile(await Bun.file(`${FIXTURES}/slots.fig`).arrayBuffer())
    const owners = new Map<string, number>()
    for (const node of graph.nodes.values()) {
      for (const frameId of Object.values(node.componentPropertyAssignments)) {
        if (frameId === '' || graph.getNode(frameId)?.type !== 'FRAME') continue
        owners.set(frameId, (owners.get(frameId) ?? 0) + 1)
      }
    }
    expect([...owners.values()].filter((count) => count > 1)).toEqual([])
    expect(readerDiagnostics(graph).filter((d) => d.kind === 'duplicate-slot-content')).toEqual(
      []
    )
  })

  test('keeps the first owner, clears the later assignment, and reports it', async () => {
    const graph = await parseFigFile(await Bun.file(`${FIXTURES}/slots.fig`).arrayBuffer())
    const instances = [...graph.nodes.values()].filter((node) => node.type === 'INSTANCE')
    const frame = [...graph.nodes.values()].find((node) => node.type === 'FRAME')
    if (!frame) throw new Error('fixture has no frame')
    const owner = instances[0]
    const later = instances[1]
    const propertyId = '14:0'
    // A file from outside Pairdraw can name one frame from two instances; nothing in the reader
    // rejects it, so the graph starts with two owners.
    owner.componentPropertyAssignments = { [propertyId]: frame.id }
    later.componentPropertyAssignments = { [propertyId]: frame.id }

    normalizeSlotContentOwners(graph)

    expect(graph.getNode(owner.id)?.componentPropertyAssignments[propertyId]).toBe(frame.id)
    expect(graph.getNode(later.id)?.componentPropertyAssignments[propertyId] ?? '').toBe('')
    expect(readerDiagnostics(graph)).toContainEqual({
      kind: 'duplicate-slot-content',
      diagnostic: { instanceId: later.id, propertyId, frameId: frame.id }
    })
  })
})
