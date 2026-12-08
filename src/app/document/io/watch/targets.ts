import { invoke } from '@tauri-apps/api/core'
import { useIntervalFn } from '@vueuse/core'

const RECENT_WRITE_MS = 1000
const BROWSER_POLL_MS = 2000
const TAURI_WATCH_DELAY_MS = 500

/** What an event from the desktop watcher calls for: a decision, or nothing. */
export type TauriWatchAction = 'inspect' | 'ignore'

/**
 * The desktop watcher reports a path that was written, renamed, or removed. A content change and
 * a rename can look alike at this point, so both are inspected against the disk: a path that is
 * still there changed, and one that is gone was renamed, moved, or deleted.
 */
export function watchEventAction(type: unknown): TauriWatchAction {
  if (typeof type !== 'object' || type === null) return 'ignore'
  if ('modify' in type) {
    const modify = type.modify
    if (typeof modify !== 'object' || modify === null || !('kind' in modify)) return 'ignore'
    // macOS rewrites a file's metadata, such as its last-used date, when it is opened; only a
    // change to its contents or its name means the document on screen is out of date.
    if (modify.kind === 'metadata') return 'ignore'
    return 'inspect'
  }
  if ('remove' in type) return 'inspect'
  return 'ignore'
}

export type TauriWatchHandlers = {
  /** The file was written in place, such as an atomic replace by another app. */
  onDiskChange: () => void
  /** The file was renamed or moved and sits at `path` now. */
  onMoved: (path: string) => void
  /** The file is gone from where it was: deleted, or moved where it cannot be found. */
  onGone: () => void
}

export async function watchTauriFile(
  filePath: string,
  getLastWriteTime: () => number,
  { onDiskChange, onMoved, onGone }: TauriWatchHandlers
) {
  const { watch: tauriWatch } = await import('@tauri-apps/plugin-fs')
  // Recorded once: after a rename the old path is gone, so its identity is the only way to
  // recognize the same file under its new name.
  let identity = await fileIdentity(filePath)
  let stopped = false
  let inspecting = false

  async function inspect(): Promise<void> {
    if (stopped || inspecting) return
    inspecting = true
    try {
      const present = await fileIdentity(filePath)
      if (present) {
        // An atomic replace changes the file behind the same path; the new file is the one to
        // follow from here on.
        identity = present
        onDiskChange()
        return
      }
      const moved = identity
        ? await invoke<string | null>('document_moved_path', { path: filePath, identity })
        : null
      stopped = true
      if (moved) onMoved(moved)
      else onGone()
    } catch (error) {
      console.warn('[Document] Reading the file after a disk event failed:', error)
    } finally {
      inspecting = false
    }
  }

  const unwatch = await tauriWatch(
    filePath,
    (event) => {
      if (stopped || watchEventAction(event.type) === 'ignore') return
      if (Date.now() - getLastWriteTime() < RECENT_WRITE_MS) return
      void inspect()
    },
    { delayMs: TAURI_WATCH_DELAY_MS }
  )
  return () => {
    stopped = true
    unwatch()
  }
}

function fileIdentity(path: string): Promise<string | null> {
  return invoke<string | null>('document_file_identity', { path })
}

export interface WatchBrowserFileOptions {
  /** How often the handle is read; a test passes a shorter span. */
  pollMs?: number
}

export async function watchBrowserFile(
  fileHandle: FileSystemFileHandle,
  getActiveFileHandle: () => FileSystemFileHandle | null,
  getLastWriteTime: () => number,
  onDiskChange: () => void,
  stopWatchingFile: () => void,
  options: WatchBrowserFileOptions = {}
) {
  let lastModified = (await fileHandle.getFile()).lastModified
  const { pause, resume } = useIntervalFn(
    () => {
      // A hidden tab shows nothing a change on disk would update, and the first tick after it is
      // shown reads the file anyway, so it is not read in the background at all.
      if (typeof document === 'undefined' || document.visibilityState === 'visible') {
        void checkBrowserFileModified(fileHandle)
      }
    },
    options.pollMs ?? BROWSER_POLL_MS,
    { immediate: false }
  )
  resume()

  async function checkBrowserFileModified(handle: FileSystemFileHandle) {
    if (getActiveFileHandle() !== handle) {
      stopWatchingFile()
      return
    }
    try {
      const file = await handle.getFile()
      if (file.lastModified > lastModified) {
        lastModified = file.lastModified
        if (Date.now() - getLastWriteTime() < RECENT_WRITE_MS) return
        onDiskChange()
      }
    } catch {
      stopWatchingFile()
    }
  }

  return pause
}
