import { expect, test } from 'bun:test'

import { createMCPEditorOpen } from '@/app/integrations/mcp/settings/editor-open'

test('a close during a pending reopen leaves the editor open', async () => {
  const editor = createMCPEditorOpen()
  let cancelCalls = 0

  editor.close()
  const { promise, resolve } = Promise.withResolvers<boolean>()
  const opening = editor.open(() => promise)

  // The previous detail's after-leave event lands while the new edit is still loading.
  editor.closed(() => {
    cancelCalls += 1
  })
  expect(cancelCalls).toBe(0)

  resolve(true)
  expect(await opening).toBe(true)
  expect(editor.editing.value).toBe(true)
})

test('a close with no pending edit resets the editor', () => {
  const editor = createMCPEditorOpen()
  let resets = 0
  editor.close()
  editor.closed(() => {
    resets += 1
  })
  expect(resets).toBe(1)
})
