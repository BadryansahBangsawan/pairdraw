import { basename, dirname } from 'pathe'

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
  exists?: (path: string) => Promise<boolean>
}

async function defaultPathExists(path: string): Promise<boolean> {
  const { exists } = await import('@tauri-apps/plugin-fs')
  return exists(path)
}

/**
 * Distinguishes a file deleted on a mounted folder (drop from session) from one whose volume is
 * unmounted or whose read was refused (keep so it can reopen once available again).
 */
async function shouldPreserveUnreadableEntry(
  path: string,
  checkExists: (path: string) => Promise<boolean>
): Promise<boolean> {
  try {
    const parent = dirname(path)
    if (parent && parent !== path && (await checkExists(parent)) && !(await checkExists(path))) {
      return false
    }
  } catch (error) {
    // If checking existence fails, err on keeping the entry rather than dropping it.
    console.warn('[Session] Could not check whether a restored file still exists:', path, error)
  }
  return true
}

/**
 * Reopens the files the last session showed, and the pages they were on, in the main window only.
 * A file already open in another window is never opened twice. A file deleted while its folder
 * exists is dropped from the stored session; one on an unmounted volume or with a permission error
 * stays in the stored session and notifies the user once.
 */
export async function restoreSessionTabs(
  session: SavedSession | null,
  io: RestoreSessionIo = {}
): Promise<void> {
  if (windowLabel() !== 'main' || !session || session.tabs.length === 0) return
  const focusWindow = io.focusWindow ?? focusDocumentWindow
  const readFile = io.readFile ?? readTauriDesignFile
  const checkExists = io.exists ?? defaultPathExists
  await withSessionRestore(async () => {
    const preserved: SessionTab[] = []
    const toNotify: SessionTab[] = []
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
        if (!entry.notified) toNotify.push(entry)
        if (await shouldPreserveUnreadableEntry(entry.path, checkExists)) {
          preserved.push({ ...entry, notified: true })
        }
      }
    }
    if (toNotify.length > 0) {
      const names = toNotify.map((entry) => basename(entry.path) || entry.path).join(', ')
      toast.warning(notificationMessages.get().sessionRestoreFailed({ names }))
    }
    const active = session.tabs.at(session.activeIndex)
    if (active) {
      const tab = getTabsSnapshot().find(
        (candidate) => candidate.store.getDocumentFilePath() === active.path
      )
      if (tab) switchTab(tab.id)
    }
    return preserved
  })
}
