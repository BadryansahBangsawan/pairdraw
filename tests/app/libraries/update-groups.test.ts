import { expect, test } from 'bun:test'

import { MemoryLibraryCatalog } from '@pairdraw/core/library'
import { SceneGraph } from '@pairdraw/scene-graph'

import { createEditorStore } from '@/app/editor/session'
import { LibraryService } from '@/app/libraries/service'
import { scopeLibraryUpdateGroups } from '@/app/libraries/update-groups'

function librarySource(width: number) {
  const graph = new SceneGraph()
  graph.createNode('COMPONENT', graph.getPages()[0].id, {
    name: 'Button',
    componentKey: 'button',
    width,
    height: 32
  })
  return graph
}

test('getUpdateGroups and all-pages scoping report currentPageCount for the active page only', async () => {
  const catalog = new MemoryLibraryCatalog()
  const first = await catalog.publishRevision({
    libraryId: 'acme',
    name: 'Acme UI',
    graph: librarySource(80),
    publishedAt: '2026-01-01T00:00:00Z'
  })
  await catalog.publishRevision({
    libraryId: 'acme',
    name: 'Acme UI',
    graph: librarySource(120),
    previousRevisionId: first.manifest.revisionId,
    publishedAt: '2026-01-02T00:00:00Z'
  })

  const consumer = new SceneGraph()
  const page1 = consumer.getPages()[0]
  const page2 = consumer.addPage('Page 2')
  const editor = createEditorStore(consumer)
  const service = new LibraryService(catalog)
  service.bindEditor(editor)
  await service.enable(editor, 'acme', first.manifest.revisionId)

  await service.insertComponent({ libraryId: 'acme', assetKey: 'button', parentId: page1.id })
  await service.insertComponent({ libraryId: 'acme', assetKey: 'button', parentId: page2.id })
  await service.insertComponent({ libraryId: 'acme', assetKey: 'button', parentId: page2.id })
  await service.refresh(editor)

  const groups = await service.getUpdateGroups(editor)
  expect(groups).toHaveLength(1)
  expect(groups[0]?.allPagesCount).toBe(3)
  expect(groups[0]?.currentPageCount).toBe(1)

  const allPages = scopeLibraryUpdateGroups(editor, groups, true)
  expect(allPages[0]?.currentPageCount).toBe(1)
})
