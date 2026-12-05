import 'fake-indexeddb/auto'
import { describe, expect, test } from 'bun:test'

import { createMemoryLocalCanvasStore, type LocalCanvasStore } from '@/app/storage/local-store'
import { createIdbLocalCanvasStore } from '@/app/storage/local-store/idb'

const stores: [string, () => LocalCanvasStore][] = [
  ['memory', createMemoryLocalCanvasStore],
  ['IndexedDB', createIdbLocalCanvasStore]
]

describe.each(stores)('dropping a cached copy (%s)', (_, createStore) => {
  async function write(store: LocalCanvasStore, name: string, syncStatus?: 'synced') {
    const id = `${name}-${crypto.randomUUID()}`
    await store.writeCanvas({
      id,
      providerId: 's3',
      name: 'Doc',
      figBytes: new Uint8Array([1, 2, 3]),
      syncStatus
    })
    return id
  }

  test('keeps a copy with changes not yet uploaded', async () => {
    const store = createStore()
    const id = await write(store, 'pending')
    expect(await store.clearFig(id)).toBeNull()
    expect(await store.readFig(id)).toEqual(new Uint8Array([1, 2, 3]))
  })

  test('drops an uploaded copy once, and says nothing was dropped the second time', async () => {
    const store = createStore()
    const id = await write(store, 'synced', 'synced')
    expect((await store.clearFig(id))?.hasFig).toBe(false)
    expect(await store.clearFig(id)).toBeNull()
  })

  test('stores a thumbnail for a copy with changes not yet uploaded', async () => {
    const store = createStore()
    const id = await write(store, 'thumb')
    expect((await store.writeThumb(id, new Uint8Array([9])))?.hasThumb).toBe(true)
  })
})
