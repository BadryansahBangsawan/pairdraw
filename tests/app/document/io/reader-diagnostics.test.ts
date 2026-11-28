import { describe, expect, test, vi } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { actionableReaderDiagnosticCount } from '@/app/document/io/reader-diagnostics'

import { recordReaderDiagnostic } from '#core/kiwi/fig/session/document-state'

describe('the reader notice after opening', () => {
  test('counts only kinds a person can act on', () => {
    const graph = new SceneGraph()
    recordReaderDiagnostic(graph, {
      kind: 'component',
      diagnostic: { instanceId: '1:1', mainComponentId: '2:2', path: [] } as never
    })
    recordReaderDiagnostic(graph, {
      kind: 'variable-type',
      diagnostic: { guid: { sessionID: 1, localID: 2 } } as never
    })

    expect(actionableReaderDiagnosticCount(graph)).toBe(1)
  })
})
