import { describe, expect, test, vi } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import {
  actionableReaderDiagnosticCount,
  reportReaderDiagnostics
} from '@/app/document/io/reader-diagnostics'
import { toast } from '@/app/shell/ui'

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

test('says one component for one and the count for many', () => {
  const warning = vi.spyOn(toast, 'warning').mockImplementation(() => undefined)
  const one = new SceneGraph()
  recordReaderDiagnostic(one, {
    kind: 'component',
    diagnostic: { instanceId: '1:1', mainComponentId: '2:2', path: [] } as never
  })
  reportReaderDiagnostics('Card', one)
  expect(String(warning.mock.calls[0]?.[0])).toContain('one component')

  const many = new SceneGraph()
  for (const [instanceId, mainComponentId] of [
    ['1:1', '2:2'],
    ['1:2', '2:3']
  ])
    recordReaderDiagnostic(many, {
      kind: 'component',
      diagnostic: { instanceId, mainComponentId, path: [] } as never
    })
  reportReaderDiagnostics('Card', many)
  expect(String(warning.mock.calls[1]?.[0])).toContain('2 components')
  warning.mockRestore()
})
