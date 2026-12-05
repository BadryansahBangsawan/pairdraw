import { describe, expect, test } from 'bun:test'

import {
  LibraryRevisionNotFoundError,
  MemoryLibraryCatalog,
  type LibraryCatalog
} from '@pairdraw/core/library'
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

async function waitFor(check: () => boolean, attempts = 20): Promise<void> {
  for (let index = 0; index < attempts; index++) {
    if (check()) return
    await new Promise((resolve) => {
      setTimeout(resolve, 5)
    })
  }
}

describe('partial library updates', () => {
  test('updating one asset keeps remaining outdated assets reported in library updates', async () => {
    const { editor, service } = await setupWithOutdatedInstances()
    expect(service.updates.value).toHaveLength(1)

    await service.applyAssetUpdate(editor, 'acme', 'button')

    // Card is still on rev 1, so the library update offer stays visible for Card.
    expect(service.updates.value).toHaveLength(1)
    expect((await service.getUpdateGroups(editor)).map((group) => group.assetKey)).toEqual(['card'])
  })

  test('undoing an instance update restores the library update status', async () => {
    const { editor, service, buttonInstance } = await setupWithOutdatedInstances()

    await service.applyInstanceUpdate(editor, buttonInstance.id)
    editor.undo.undo()
    await waitFor(() => service.updates.value.length === 1)

    expect(service.updates.value).toHaveLength(1)
    expect(
      (await service.getUpdateGroups(editor)).map((group) => group.assetKey).toSorted()
    ).toEqual(['button', 'card'])
  })

  test('updates clear once the last outdated asset is updated, and undo and redo restore and clear the offer', async () => {
    const { editor, service, buttonInstance, cardInstance } = await setupWithOutdatedInstances()

    await service.applyInstanceUpdate(editor, buttonInstance.id)
    await service.applyInstanceUpdate(editor, cardInstance.id)
    expect(service.updates.value).toHaveLength(0)

    editor.undo.undo()
    await waitFor(() => service.updates.value.length === 1)
    expect(service.updates.value).toHaveLength(1)
    expect((await service.getUpdateGroups(editor)).map((group) => group.assetKey)).toEqual(['card'])

    editor.undo.redo()
    await waitFor(() => service.updates.value.length === 0)
    expect(service.updates.value).toHaveLength(0)
  })

  test('updating a library whose component nests another clears updates without counting hidden definitions', async () => {
    const buildNestedLibrary = (buttonWidth: number) => {
      const graph = new SceneGraph()
      const pageId = graph.getPages()[0].id
      const button = graph.createNode('COMPONENT', pageId, {
        name: 'Button',
        componentKey: 'button',
        width: buttonWidth,
        height: 32
      })
      const card = graph.createNode('COMPONENT', pageId, {
        name: 'Card',
        componentKey: 'card',
        width: 200,
        height: 120
      })
      graph.createNode('INSTANCE', card.id, {
        name: 'Nested Button',
        componentId: button.id,
        width: buttonWidth,
        height: 32
      })
      return graph
    }

    const catalog = new MemoryLibraryCatalog()
    const first = await catalog.publishRevision({
      libraryId: 'nested',
      name: 'Nested UI',
      graph: buildNestedLibrary(80),
      publishedAt: '2026-01-01T00:00:00Z'
    })
    const second = await catalog.publishRevision({
      libraryId: 'nested',
      name: 'Nested UI',
      graph: buildNestedLibrary(120),
      previousRevisionId: first.manifest.revisionId,
      publishedAt: '2026-01-02T00:00:00Z'
    })

    const consumer = new SceneGraph()
    const editor = createEditorStore(consumer)
    const service = new LibraryService(catalog)
    service.bindEditor(editor)
    await service.enable(editor, 'nested', first.manifest.revisionId)
    const buttonInst = await service.insertComponent({ libraryId: 'nested', assetKey: 'button' })
    const cardInst = await service.insertComponent({ libraryId: 'nested', assetKey: 'card' })
    await service.refresh(editor)

    await service.applyInstanceUpdate(editor, buttonInst.id)
    await service.applyInstanceUpdate(editor, cardInst.id)

    expect(consumer.enabledLibraries.get('nested')?.revisionId).toBe(second.manifest.revisionId)
    expect(service.updates.value).toHaveLength(0)
    expect(await service.getUpdateGroups(editor)).toEqual([])
  })

  test('after a partial update, new inserts of the updated component use the latest revision', async () => {
    const { consumer, editor, service, second } = await setupWithOutdatedInstances()

    await service.applyAssetUpdate(editor, 'acme', 'button')
    const inserted = await service.insertComponent({ libraryId: 'acme', assetKey: 'button' })
    const insertedComponent = consumer.getNode(inserted.componentId)

    expect(insertedComponent?.librarySource?.identity.revisionId).toBe(second.manifest.revisionId)
    expect(service.updates.value).toHaveLength(1)
    expect((await service.getUpdateGroups(editor)).map((group) => group.assetKey)).toEqual(['card'])
  })

  test('an unreadable unrelated library does not block partial updates on a healthy library', async () => {
    const inner = new MemoryLibraryCatalog()
    const first = await inner.publishRevision({
      libraryId: 'acme',
      name: 'Acme UI',
      graph: librarySource(80, 200),
      publishedAt: '2026-01-01T00:00:00Z'
    })
    const second = await inner.publishRevision({
      libraryId: 'acme',
      name: 'Acme UI',
      graph: librarySource(120, 260),
      previousRevisionId: first.manifest.revisionId,
      publishedAt: '2026-01-02T00:00:00Z'
    })
    await inner.publishRevision({
      libraryId: 'broken',
      name: 'Broken UI',
      graph: librarySource(40, 100),
      publishedAt: '2026-01-01T00:00:00Z'
    })

    const catalog: LibraryCatalog = {
      listLibraries: () => inner.listLibraries(),
      getRevision: async (libraryId, revisionId) => {
        if (libraryId === 'broken') throw new LibraryRevisionNotFoundError(libraryId, revisionId)
        return inner.getRevision(libraryId, revisionId)
      },
      publishRevision: (input) => inner.publishRevision(input)
    }

    const consumer = new SceneGraph()
    const editor = createEditorStore(consumer)
    const service = new LibraryService(catalog)
    service.bindEditor(editor)
    await service.enable(editor, 'acme', first.manifest.revisionId)
    const buttonInst = await service.insertComponent({ libraryId: 'acme', assetKey: 'button' })
    await service.refresh(editor)

    await service.applyInstanceUpdate(editor, buttonInst.id)
    const updatedNode = consumer.getNode(buttonInst.id)
    const updatedComponent = updatedNode?.componentId
      ? consumer.getNode(updatedNode.componentId)
      : null
    expect(updatedComponent?.librarySource?.identity.revisionId).toBe(second.manifest.revisionId)
  })

  test('reports the oldest outdated revision when instances span multiple older revisions', async () => {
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
      graph: librarySource(100, 200),
      previousRevisionId: first.manifest.revisionId,
      publishedAt: '2026-01-02T00:00:00Z'
    })
    const third = await catalog.publishRevision({
      libraryId: 'acme',
      name: 'Acme UI',
      graph: librarySource(120, 260),
      previousRevisionId: second.manifest.revisionId,
      publishedAt: '2026-01-03T00:00:00Z'
    })

    const consumer = new SceneGraph()
    const editor = createEditorStore(consumer)
    const service = new LibraryService(catalog)
    service.bindEditor(editor)
    await service.enable(editor, 'acme', third.manifest.revisionId)
    // Insert rev 2 first, then rev 1, so graph order meets rev 2 before rev 1.
    await service.insertComponent({
      libraryId: 'acme',
      assetKey: 'button',
      revisionId: second.manifest.revisionId
    })
    await service.insertComponent({
      libraryId: 'acme',
      assetKey: 'card',
      revisionId: first.manifest.revisionId
    })
    await service.refresh(editor)

    expect(service.updates.value).toHaveLength(1)
    expect(service.updates.value[0]?.currentRevisionId).toBe(first.manifest.revisionId)
    expect(service.updates.value[0]?.latestRevisionId).toBe(third.manifest.revisionId)
  })
})
