import { describe, expect, test } from 'bun:test'

import type * as Y from 'yjs'

import { bindCollabGraphEvents } from '@/app/collab/yjs-sync'

import { expectDefined, getNodeOrThrow } from '#tests/helpers/assert'
import { settleGraphSync, withSyncedStores } from '#tests/helpers/collab/synced-stores'

describe('collab graph binding', () => {
  test('an edit made just before leaving still reaches the room', async () => {
    await withSyncedStores(async (stores) => {
      const { hostStore, peerStore, hostSync, hostDoc } = stores
      hostSync.syncAllNodesToYjs()
      await settleGraphSync()
      const unbind = bindCollabGraphEvents({
        store: hostStore,
        getYdoc: () => hostDoc,
        getYnodes: () => hostDoc.getMap<Y.Map<unknown>>('nodes'),
        getSuppressGraphSync: () => stores.hostSuppressGraphSync,
        syncLocalEdit: hostSync.syncLocalEdit
      })
      const pageId = expectDefined(hostStore.graph.getPages()[0], 'first page').id
      hostStore.graph.createNode('RECTANGLE', pageId, { id: 'rect:1' })
      // Leaving before the edit's batch is written, as disconnecting can.
      unbind()
      await settleGraphSync()
      expect(getNodeOrThrow(peerStore.graph, 'rect:1').parentId).toBe(pageId)
    })
  })

  test('an image fill on fillGeometry reaches the other peer with its bytes', async () => {
    await withSyncedStores(
      async ({ hostStore, peerStore, hostSync }) => {
        const pageId = expectDefined(hostStore.graph.getPages()[0], 'first page').id
        const hash = 'img-fill-geometry'
        const bytes = new Uint8Array([137, 80, 78, 71, 9, 8, 7])
        hostStore.graph.images.set(hash, bytes)
        hostStore.graph.createNode('VECTOR', pageId, {
          id: 'vec:1',
          fillGeometry: [
            {
              windingRule: 'NONZERO',
              commandsBlob: new Uint8Array([1, 2, 3]),
              fills: [
                {
                  type: 'IMAGE',
                  color: { r: 0, g: 0, b: 0, a: 1 },
                  opacity: 1,
                  visible: true,
                  imageHash: hash,
                  imageScaleMode: 'FILL'
                }
              ]
            }
          ]
        })
        hostSync.syncAllNodesToYjs()
        await settleGraphSync()

        const peerNode = getNodeOrThrow(peerStore.graph, 'vec:1')
        expect(peerNode.fillGeometry[0]?.fills?.[0]?.imageHash).toBe(hash)
        expect(peerStore.graph.images.get(hash)).toEqual(bytes)
      },
      { bindGraphEvents: true }
    )
  })
})
