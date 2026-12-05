import { describe, expect, test } from 'bun:test'

import { MemoryLibraryCatalog } from '@pairdraw/core/library'
import { SceneGraph } from '@pairdraw/scene-graph'

import { createEditorStore } from '@/app/editor/session'
import { LibraryService } from '@/app/libraries/service'

function librarySource() {
  const graph = new SceneGraph()
  graph.createNode('COMPONENT', graph.getPages()[0].id, {
    name: 'Button',
    componentKey: 'button',
    width: 80,
    height: 32
  })
  return graph
}

async function setupDisabledLibrary() {
  const catalog = new MemoryLibraryCatalog()
  const rev = await catalog.publishRevision({
    libraryId: 'acme',
    name: 'Acme UI',
    graph: librarySource(),
    publishedAt: '2026-01-01T00:00:00Z'
  })
  const consumer = new SceneGraph()
  const editor = createEditorStore(consumer)
  const service = new LibraryService(catalog)
  service.bindEditor(editor)
  await service.enable(editor, 'acme', rev.manifest.revisionId)
  await service.disable(editor, 'acme')
  return { consumer, editor, service, rev }
}

describe('inserting from a disabled library', () => {
  test('rejects inserting without revisionId once the library is disabled', async () => {
    const { consumer, service } = await setupDisabledLibrary()

    await expect(
      service.insertComponent({ libraryId: 'acme', assetKey: 'button' })
    ).rejects.toThrow('Library is not enabled')

    expect(consumer.enabledLibraries.get('acme')?.enabled).toBe(false)
  })

  test('a pinned revision insert does not silently re-enable a disabled library', async () => {
    const { consumer, service, rev } = await setupDisabledLibrary()

    await service.insertComponent({
      libraryId: 'acme',
      assetKey: 'button',
      revisionId: rev.manifest.revisionId
    })

    expect(consumer.enabledLibraries.get('acme')?.enabled).toBe(false)
  })
})
