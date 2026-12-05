import 'fake-indexeddb/auto'
import { afterEach, expect, test } from 'bun:test'

import type { CommentThread } from '@pairdraw/scene-graph'
import { readComments, writeComments } from '@pairdraw/scene-graph/comments'

import { useComments } from '@/app/comments/use'
import { setActiveEditorStore } from '@/app/editor/active-store'
import { createEditorStore } from '@/app/editor/session/create'

const stores: ReturnType<typeof createEditorStore>[] = []
afterEach(() => {
  for (const store of stores.splice(0)) store.dispose()
})

function thread(pageId: string): CommentThread {
  return {
    id: 'kept',
    pageId,
    x: 0,
    y: 0,
    author: 'Ada',
    text: 'Original comment',
    createdAt: '2026-11-03T10:00:00.000Z',
    updatedAt: '2026-11-03T10:00:00.000Z',
    resolved: false,
    replies: [
      {
        id: 'reply-1',
        author: 'Ada',
        text: 'Original reply',
        createdAt: '2026-11-03T10:00:00.000Z'
      }
    ]
  }
}

test('view-only document blocks adding, replying, resolving, moving, and deleting comments', () => {
  const store = createEditorStore()
  stores.push(store)
  const pageId = store.state.currentPageId
  const initial = [thread(pageId)]
  writeComments(store.graph, initial)
  // View-only (e.g. version history or view-only share link): readOnly true, comments false.
  store.setReadOnly(true)
  setActiveEditorStore(store)

  const comments = useComments()
  comments.startDraft({ pageId, x: 20, y: 30 })
  comments.addThread('Should not be added')
  comments.reply('kept', 'Should not reply')
  comments.setResolved('kept', true)
  comments.movePin('kept', { x: 500, y: 500 })
  comments.deleteReply('kept', 'reply-1')
  comments.confirmDelete('kept')

  expect(readComments(store.graph)).toEqual(initial)
})
