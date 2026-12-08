import { readTauriDesignFile } from '@/app/shell/menu/files'
import { getTabsSnapshot, openFileInNewTab, switchTab, withSessionRestore } from '@/app/tabs'
import type { SavedSession } from '@/app/tabs/session'
import { focusDocumentWindow } from '@/app/window/documents'
import { windowLabel } from '@/app/window/identity'

export interface RestoreSessionIo {
  focusWindow?: (path: string) => Promise<boolean>
  readFile?: (path: string) => Promise<File>
}

/**
 * Reopens the files the last session showed, and the pages they were on, in the main window only.
 * A file already open in another window is never opened twice, and a file that moved or can no
 * longer be read is skipped so the app still starts.
 */
export async function restoreSessionTabs(
  session: SavedSession | null,
  io: RestoreSessionIo = {}
): Promise<void> {
  if (windowLabel() !== 'main' || !session || session.tabs.length === 0) return
  const focusWindow = io.focusWindow ?? focusDocumentWindow
  const readFile = io.readFile ?? readTauriDesignFile
  await withSessionRestore(async () => {
    for (const entry of session.tabs) {
      try {
        if (await focusWindow(entry.path)) continue
        const file = await readFile(entry.path)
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
