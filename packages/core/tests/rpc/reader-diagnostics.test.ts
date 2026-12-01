import { describe, expect, test } from 'bun:test'

import { infoCommand } from '#core/rpc/read-commands'
import { recordReaderDiagnostic } from '#core/kiwi/fig/session/document-state'
import { SceneGraph } from '@pairdraw/scene-graph'

describe('reader diagnostics in document info', () => {
  test('counts what the reader skipped, so a host can report it', async () => {
    const graph = new SceneGraph()
    recordReaderDiagnostic(graph, {
      kind: 'duplicate-slot-content',
      diagnostic: { instanceId: '1:1', propertyId: 'slot:content', frameId: '1:2' }
    })
    recordReaderDiagnostic(graph, {
      kind: 'duplicate-slot-content',
      diagnostic: { instanceId: '1:3', propertyId: 'slot:content', frameId: '1:2' }
    })

    expect((await infoCommand.execute(graph, undefined as never))?.diagnostics).toEqual([
      { kind: 'duplicate-slot-content', count: 2 }
    ])
  })

  test('reports none for a graph no reader touched', async () => {
    expect((await infoCommand.execute(new SceneGraph(), undefined as never))?.diagnostics).toEqual([])
  })
})
