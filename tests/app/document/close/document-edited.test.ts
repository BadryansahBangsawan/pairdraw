import { afterEach, expect, test } from 'bun:test'

import { nextTick, ref } from 'vue'

import { followNativeDocumentEdited } from '@/app/document/close/document-edited'

import { clearTauriMocks, mockTauriIPC } from '#tests/helpers/tauri/mocks'

afterEach(clearTauriMocks)

async function settle() {
  await nextTick()
  await new Promise((resolve) => {
    setTimeout(resolve, 20)
  })
}

test('the native window edited dot follows the active document dirty state', async () => {
  const calls: boolean[] = []
  await mockTauriIPC((command, args) => {
    expect(command).toBe('set_document_edited')
    calls.push((args as { edited: boolean }).edited)
  })

  const dirty = ref(false)
  const stop = followNativeDocumentEdited(dirty)
  await settle()
  expect(calls).toEqual([false])

  dirty.value = true
  await settle()
  expect(calls).toEqual([false, true])

  dirty.value = false
  await settle()
  expect(calls).toEqual([false, true, false])
  stop()
})
