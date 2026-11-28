import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import {
  readerDiagnosticComponents,
  recordReaderDiagnostic
} from '#core/kiwi/fig/session/document-state'

function missingPath() {
  return [{ sessionID: 999, localID: 999 }]
}

describe('reader diagnostics by component', () => {
  test('groups records under their component and marks a missing library layer', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    if (!page) throw new Error('Missing page')
    const icon = graph.createNode('COMPONENT', page.id, {
      name: 'Icon button',
      width: 10,
      height: 10,
      sourceLibraryKey: 'material-icons'
    })
    const button = graph.createNode('COMPONENT', page.id, {
      name: 'Button',
      width: 10,
      height: 10
    })
    recordReaderDiagnostic(graph, {
      kind: 'property',
      diagnostic: {
        ownerId: '1:1',
        mainComponentId: icon.id,
        path: missingPath(),
        reason: 'missing-target',
        targetAbsent: true
      }
    })
    recordReaderDiagnostic(graph, {
      kind: 'assignment',
      diagnostic: {
        ownerId: '1:2',
        mainComponentId: button.id,
        path: missingPath(),
        reason: 'missing-target',
        targetAbsent: true,
        assignments: []
      }
    })

    expect(readerDiagnosticComponents(graph)).toEqual([
      { id: button.id, name: 'Button', count: 1, reasons: ['missing-target'] },
      { id: icon.id, name: 'Icon button', count: 1, reasons: ['library-not-loaded'] }
    ])
  })
})
