import { readTauriDesignFile } from '@/app/shell/menu/files'
import { getTabsSnapshot, openFileInNewTab, switchTab, withSessionRestore } from '@/app/tabs'
import type { SavedSession } from '@/app/tabs/session'

/**
 * Reopens the files the last session showed, and the pages they were on. A file that moved or can
 * no longer be read is skipped: the session must not stop the app from starting.
 */
export async function restoreSessionTabs(session: SavedSession | null): Promise<void> {
  if (!session || session.tabs.length === 0) return
  await withSessionRestore(async () => {
    for (const entry of session.tabs) {
      try {
        const file = await readTauriDesignFile(entry.path)
        const store = await openFileInNewTab(file, undefined, entry.path)
        if (entry.pageId && store.graph.getPages().some((page) => page.id === entry.pageId)) {
          await store.switchPage(entry.pageId)
        }
      } catch (error) {
        console.warn('[Session] Could not reopen a file from the last session:', entry.path, error)
      }
    }
    const active = session.tabs.at(session.activeIndex)
    if (!active) return
    const tab = getTabsSnapshot().find(
      (candidate) => candidate.store.getDocumentFilePath() === active.path
    )
    if (tab) switchTab(tab.id)
  })
}
