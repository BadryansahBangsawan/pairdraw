import { watch, type Ref } from 'vue'

import { isTauri } from '@/app/tauri/env'

async function syncNativeDocumentEdited(edited: boolean): Promise<void> {
  if (!isTauri()) return
  const { invoke } = await import('@tauri-apps/api/core')
  await invoke('set_document_edited', { edited })
}

/**
 * Keeps the macOS window close-button edited dot synced with the active document's dirty state.
 * Each IPC call waits for the previous one so rapid save/edit cycles land on the latest state.
 */
export function followNativeDocumentEdited(isDirty: Ref<boolean>): () => void {
  let pending: Promise<void> = Promise.resolve()
  return watch(
    isDirty,
    (edited) => {
      pending = pending
        .then(() => syncNativeDocumentEdited(edited))
        .catch((error: unknown) => {
          console.error('[Window] Failed to synchronize the native document edited dot:', error)
        })
    },
    { immediate: true }
  )
}
