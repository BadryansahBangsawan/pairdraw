import { describe, expect, test } from 'bun:test'

import { MemoryLibraryCatalog } from '@pairdraw/core/library'
import { SceneGraph } from '@pairdraw/scene-graph'

import { createEditorStore } from '@/app/editor/session'
import { LibraryService } from '@/app/libraries/service'

function librarySource(buttonWidth: number, cardWidth: number) {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  graph.createNode('COMPONENT', pageId, {
    name: 'Button',
    componentKey: 'button',
    width: buttonWidth,
    height: 32
  })
  graph.createNode('COMPONENT', pageId, {
    name: 'Card',
    componentKey: 'card',
    width: cardWidth,
    height: 120
  })
  return graph
}

async function setupWithOutdatedInstances() {
  const catalog = new MemoryLibraryCatalog()
  const first = await catalog.publishRevision({
    libraryId: 'acme',
    name: 'Acme UI',
    graph: librarySource(80, 200),
    publishedAt: '2026-01-01T00:00:00Z'
  })
  const second = await catalog.publishRevision({
    libraryId: 'acme',
    name: 'Acme UI',
    graph: librarySource(120, 260),
    previousRevisionId: first.manifest.revisionId,
    publishedAt: '2026-01-02T00:00:00Z'
  })

  const consumer = new SceneGraph()
  const editor = createEditorStore(consumer)
  const service = new LibraryService(catalog)
  service.bindEditor(editor)
  await service.enable(editor, 'acme', first.manifest.revisionId)

  const buttonInstance = await service.insertComponent({ libraryId: 'acme', assetKey: 'button' })
  const cardInstance = await service.insertComponent({ libraryId: 'acme', assetKey: 'card' })
  await service.refresh(editor)

  return { consumer, editor, service, first, second, buttonInstance, cardInstance }
}

describe('partial library updates', () => {
  test('updating one asset keeps remaining outdated assets reported in library updates', async () => {
    const { consumer, editor, service, first } = await setupWithOutdatedInstances()
    expect(service.updates.value).toHaveLength(1)

    await service.applyAssetUpdate(editor, 'acme', 'button')

    // Card is still on rev 1, so the library still has pending updates and must not advance to rev 2.
    expect(consumer.enabledLibraries.get('acme')?.revisionId).toBe(first.manifest.revisionId)
    expect(service.updates.value).toHaveLength(1)
  })

  test('undoing an instance update restores the library update status', async () => {
    const { consumer, editor, service, first, buttonInstance } = await setupWithOutdatedInstances()

    await service.applyInstanceUpdate(editor, buttonInstance.id)
    editor.undo.undo()
    await service.refresh(editor)

    expect(consumer.enabledLibraries.get('acme')?.revisionId).toBe(first.manifest.revisionId)
    expect(service.updates.value).toHaveLength(1)
  })

  test('the binding advances once the last outdated asset is updated, and undo and redo move it with the instances', async () => {
    const { consumer, editor, service, first, second, buttonInstance, cardInstance } =
      await setupWithOutdatedInstances()

    await service.applyInstanceUpdate(editor, buttonInstance.id)
    await service.applyInstanceUpdate(editor, cardInstance.id)
    expect(consumer.enabledLibraries.get('acme')?.revisionId).toBe(second.manifest.revisionId)
    expect(service.updates.value).toHaveLength(0)

    editor.undo.undo()
    expect(consumer.enabledLibraries.get('acme')?.revisionId).toBe(first.manifest.revisionId)
    editor.undo.redo()
    expect(consumer.enabledLibraries.get('acme')?.revisionId).toBe(second.manifest.revisionId)
  })
})
