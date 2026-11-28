import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import {
  readerDiagnosticComponents,
  readerDiagnostics,
  recordReaderDiagnostic
} from '#core/kiwi/fig/session/document-state'

function guidOf(id: string) {
  const [sessionID, localID] = id.split(':').map(Number)
  return { sessionID: sessionID ?? 0, localID: localID ?? 0 }
}

describe('reader diagnostics on a file whose path targets all exist', () => {
  test('a property path that names only read layers is stale, not lost', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    if (!page) throw new Error('Missing page')
    const first = graph.createNode('FRAME', page.id, { name: 'First', width: 10, height: 10 })
    const second = graph.createNode('RECTANGLE', first.id, {
      name: 'Second',
      width: 10,
      height: 10
    })
    recordReaderDiagnostic(graph, {
      kind: 'property',
      diagnostic: {
        ownerId: first.id,
        mainComponentId: null,
        path: [guidOf(first.id), guidOf(second.id)],
        reason: 'missing-target'
      }
    })
    expect(readerDiagnostics(graph)[0]?.diagnostic).toMatchObject({ reason: 'stale-target' })
    expect(readerDiagnosticComponents(graph)).toEqual([])
  })

  test('a path naming a layer the file does not hold stays reported', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    if (!page) throw new Error('Missing page')
    const first = graph.createNode('FRAME', page.id, { name: 'First', width: 10, height: 10 })
    recordReaderDiagnostic(graph, {
      kind: 'property',
      diagnostic: {
        ownerId: first.id,
        mainComponentId: null,
        path: [guidOf(first.id), { sessionID: 999, localID: 999 }],
        reason: 'missing-target'
      }
    })
    expect(readerDiagnostics(graph)[0]?.diagnostic).toMatchObject({ reason: 'missing-target' })
    expect(readerDiagnosticComponents(graph)).toHaveLength(1)
  })

  test('a path into another owner stays reported even though its layers exist', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    if (!page) throw new Error('Missing page')
    const owner = graph.createNode('INSTANCE', page.id, { name: 'Owner', width: 10, height: 10 })
    const elsewhere = graph.createNode('RECTANGLE', page.id, {
      name: 'Elsewhere',
      width: 10,
      height: 10
    })
    recordReaderDiagnostic(graph, {
      kind: 'property',
      diagnostic: {
        ownerId: owner.id,
        mainComponentId: null,
        path: [guidOf(elsewhere.id)],
        reason: 'missing-target'
      }
    })
    expect(readerDiagnostics(graph)[0]?.diagnostic).toMatchObject({ reason: 'stale-target' })
    expect(readerDiagnosticComponents(graph)).toEqual([])
  })

  test('a path whose last segment is outside the owner stays reported', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    if (!page) throw new Error('Missing page')
    const owner = graph.createNode('INSTANCE', page.id, { name: 'Owner', width: 10, height: 10 })
    const inside = graph.createNode('RECTANGLE', owner.id, { name: 'Inside', width: 10, height: 10 })
    const elsewhere = graph.createNode('RECTANGLE', page.id, {
      name: 'Elsewhere',
      width: 10,
      height: 10
    })
    recordReaderDiagnostic(graph, {
      kind: 'property',
      diagnostic: {
        ownerId: owner.id,
        mainComponentId: null,
        path: [guidOf(inside.id), guidOf(elsewhere.id)],
        reason: 'missing-target'
      }
    })
    expect(readerDiagnostics(graph)[0]?.diagnostic).toMatchObject({ reason: 'stale-target' })
    expect(readerDiagnosticComponents(graph)).toEqual([])
  })
})
