import { basename } from 'pathe'

import { notificationMessages } from '@/app/i18n/notifications'
import { readTauriDesignFile } from '@/app/shell/menu/files'
import { toast } from '@/app/shell/ui'
import { getTabsSnapshot, openFileInNewTab, switchTab, withSessionRestore } from '@/app/tabs'
import type { SavedSession, SessionTab } from '@/app/tabs/session'
import { focusDocumentWindow } from '@/app/window/documents'
import { windowLabel } from '@/app/window/identity'

export interface RestoreSessionIo {
  focusWindow?: (path: string) => Promise<boolean>
  readFile?: (path: string) => Promise<File>
}

/**
 * Reopens the files the last session showed, and the pages they were on, in the main window only.
 * A file already open in another window is never opened twice; a file that cannot be read stays
 * in the stored session and notifies the user once so the app still starts.
 */
export async function restoreSessionTabs(
  session: SavedSession | null,
  io: RestoreSessionIo = {}
): Promise<void> {
  if (windowLabel() !== 'main' || !session || session.tabs.length === 0) return
  const focusWindow = io.focusWindow ?? focusDocumentWindow
  const readFile = io.readFile ?? readTauriDesignFile
  await withSessionRestore(async () => {
    const failed: SessionTab[] = []
    for (const entry of session.tabs) {
      try {
        if (await focusWindow(entry.path)) continue
        const file = await readFile(entry.path)
        const store = await openFileInNewTab(file, undefined, entry.path)
        if (entry.pageId && store.graph.getPages().some((page) => page.id === entry.pageId)) {
          await store.switchPage(entry.pageId)
        }
      } catch (error) {
        failed.push(entry)
        console.warn('[Session] Could not reopen a file from the last session:', entry.path, error)
      }
    }
    if (failed.length > 0) {
      const names = failed.map((entry) => basename(entry.path) || entry.path).join(', ')
      toast.warning(notificationMessages.get().sessionRestoreFailed({ names }))
    }
    const active = session.tabs.at(session.activeIndex)
    if (active) {
      const tab = getTabsSnapshot().find(
        (candidate) => candidate.store.getDocumentFilePath() === active.path
      )
      if (tab) switchTab(tab.id)
    }
    return failed
  })
}
