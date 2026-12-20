const state = () => globalThis.__designTest ?? (globalThis.__designTest = { log: {}, config: {} })
export const APP_DATABASE_NAMES = { tokenSources: 'token-sources' }
export const defineAppDatabase = (definition) => definition
export const connectAppDatabase = () => ({
  async open() {
    throw new Error('IndexedDB is unavailable in the parity driver')
  },
})

export const toast = {
  info: (message) => state().log.toasts.push({ kind: 'info', message }),
  warning: (message) => state().log.toasts.push({ kind: 'warning', message }),
  error: (message) => state().log.toasts.push({ kind: 'error', message }),
  startProgress: () => 0,
  remove: () => {},
  toasts: { value: [] },
  setupGlobalErrorHandler: () => {},
  TOAST_DURATION: 4000,
  ERROR_TOAST_DURATION: 8000,
}

export async function saveExportedFile(data, fileName, format, ext, mime, download) {
  const log = state().log
  log.saves.push({
    bytes: Array.from(data),
    fileName,
    format,
    ext,
    mime,
    downloadName: typeof download === 'function' ? download.name : null,
  })
  return true
}

export function downloadBlob(data, name, mime) {
  state().log.downloads.push({ bytes: Array.from(data), name, mime })
}

export function createFileWatcher(options) {
  const log = state().log
  log.watchers.push(options)
  return {
    async startWatchingFile() {
      log.watcherStart += 1
    },
    stopWatchingFile() {
      log.watcherStop += 1
    },
  }
}

export async function copyPendingText(text, label) {
  const log = state().log
  log.copies.push(label)
  const resolved = await text
  if (state().config.copyError) throw new Error(state().config.copyError)
  log.copied.push({ label, text: resolved })
}

export function getTabForStore() {
  return state().config.hasTab === false ? undefined : { id: 'tab' }
}

export function isFigPagePending() {
  return false
}
