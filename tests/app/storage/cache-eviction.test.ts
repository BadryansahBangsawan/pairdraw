import { afterEach, describe, expect, test } from 'bun:test'

import { evictLocalFigCache } from '@/app/storage/cache-eviction'
import { resetLocalCanvasStoreForTests, type LocalCanvasStore } from '@/app/storage/local-store'
import { createMemoryLocalCanvasStore } from '@/app/storage/local-store/memory'

afterEach(() => resetLocalCanvasStoreForTests())

describe('evicting cached documents', () => {
  test('an edit saved while eviction runs is never thrown away', async () => {
    const memory = createMemoryLocalCanvasStore()
    await memory.writeCanvas({
      id: 'old',
      providerId: 's3',
      name: 'Old',
      figBytes: new Uint8Array(100),
      syncStatus: 'synced'
    })
    const edited = new Uint8Array([7, 7, 7])
    // Autosave writes the person's new edit after eviction listed the copies, before it clears.
    const store: LocalCanvasStore = {
      ...memory,
      async clearFig(id) {
        await memory.writeCanvas({ id, providerId: 's3', name: 'Old', figBytes: edited })
        return memory.clearFig(id)
      }
    }
    resetLocalCanvasStoreForTests(store)

    await evictLocalFigCache(new Set(), 0)

    expect(await memory.readFig('old')).toEqual(edited)
    expect((await memory.getMeta('old'))?.hasFig).toBe(true)
  })
})
