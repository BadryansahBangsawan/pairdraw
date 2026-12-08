import { useLocalStorage } from '@vueuse/core'
import * as v from 'valibot'

import { isTauri } from '@/app/tauri/env'
import { windowLabel } from '@/app/window/identity'

import type { Tab } from './index'

const SESSION_STORAGE_KEY = 'pairdraw:session-tabs'

const sessionTabSchema = v.object({
  path: v.string(),
  pageId: v.optional(v.string()),
  notified: v.optional(v.boolean())
})

const savedSessionSchema = v.object({
  tabs: v.array(sessionTabSchema),
  activeIndex: v.number()
})

const storedSessionSchema = v.pipe(v.string(), v.parseJson(), savedSessionSchema)

export type SessionTab = v.InferOutput<typeof sessionTabSchema>
export type SavedSession = v.InferOutput<typeof savedSessionSchema>

function readStoredSession(raw: string): SavedSession | null {
  const parsed = v.safeParse(storedSessionSchema, raw)
  return parsed.success ? parsed.output : null
}

/**
 * The files, and the page each showed, that were open when the app last saved its session. Only
 * files a tab can reopen by path are kept; untitled documents and stored documents come back from
 * Home's drafts and recents instead.
 */
export const savedSession = useLocalStorage<SavedSession | null>(SESSION_STORAGE_KEY, null, {
  serializer: {
    read: readStoredSession,
    write: (session) => JSON.stringify(session)
  }
})

export function readSavedSession(): SavedSession | null {
  return savedSession.value
}

/** The session a tab list describes, in the order the tabs hold it. */
export function sessionOfTabs(tabs: readonly Tab[], activeTabId: string): SavedSession {
  const entries = tabs.flatMap((tab) => {
    if (tab.kind !== 'document') return []
    const path = tab.store.getDocumentFilePath()
    if (!path) return []
    return [{ id: tab.id, path, pageId: tab.store.state.currentPageId }]
  })
  const activeIndex = entries.findIndex((entry) => entry.id === activeTabId)
  return {
    tabs: entries.map(({ path, pageId }) => ({ path, pageId })),
    activeIndex: Math.max(activeIndex, 0)
  }
}

export function rememberSessionTabs(
  tabs: readonly Tab[],
  activeTabId: string,
  preservedTabs: readonly SessionTab[] = []
): void {
  if (!isTauri() || windowLabel() !== 'main') return
  const current = sessionOfTabs(tabs, activeTabId)
  if (preservedTabs.length === 0) {
    savedSession.value = current
    return
  }
  const openedPaths = new Set(current.tabs.map((entry) => entry.path))
  const kept = preservedTabs.filter((entry) => !openedPaths.has(entry.path))
  savedSession.value = {
    tabs: [...current.tabs, ...kept],
    activeIndex: current.activeIndex
  }
}
