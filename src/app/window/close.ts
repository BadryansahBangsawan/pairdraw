import { activeTab, closeTab, getTabsSnapshot } from '@/app/tabs'
import { IS_TAURI } from '@/constants'

interface CloseTarget {
  closeWindow?: () => Promise<void>
  /** Whether a window can be closed: false in the browser build and in app tests. */
  desktop?: boolean
}

/**
 * Closes the tab in front, or the window once no document tab remains. Home stays pinned beside
 * documents, so Home being active does not mean the window is empty: with another tab open it
 * leaves everything alone, and only a window holding Home alone closes.
 */
export async function closeActiveTabOrWindow({
  closeWindow = closeNativeWindow,
  desktop = IS_TAURI
}: CloseTarget = {}): Promise<void> {
  const tab = activeTab.value
  if (tab && tab.kind !== 'home') {
    await closeTab(tab.id)
    return
  }
  if (getTabsSnapshot().some((candidate) => candidate.kind !== 'home')) return
  if (desktop) await closeWindow()
}

async function closeNativeWindow(): Promise<void> {
  // The browser build has no Tauri window API, so it is loaded only when a desktop window closes.
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  await getCurrentWindow().close()
}
