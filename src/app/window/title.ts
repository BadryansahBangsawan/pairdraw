import { watch } from 'vue'

import { activeTab } from '@/app/tabs'
import { APP_NAME, IS_TAURI } from '@/constants'

/**
 * The window title an active tab produces: the document's own name, or the app name on Home
 * and a New file tab, where no document is open.
 */
export function windowTitleFor(
  tab: { kind: string; documentName?: string } | undefined
): string {
  if (tab?.kind !== 'document') return APP_NAME
  return tab.documentName?.trim() || APP_NAME
}

/**
 * Follows the tab in front: the native window title (Mission Control and the Window menu read
 * it) and the page title. The visible title text stays hidden with the overlay title bar.
 */
export function useWindowTitle(): void {
  watch(
    () => {
      const tab = activeTab.value
      return windowTitleFor(
        tab && { kind: tab.kind, documentName: tab.store.state.documentName }
      )
    },
    (title) => {
      document.title = title
      if (!IS_TAURI) return
      // The browser build has no native window to title.
      void import('@tauri-apps/api/window')
        .then(({ getCurrentWindow }) => getCurrentWindow().setTitle(title))
        .catch((error: unknown) => {
          console.warn('[Window] Failed to set the window title:', error)
        })
    },
    { immediate: true }
  )
}
