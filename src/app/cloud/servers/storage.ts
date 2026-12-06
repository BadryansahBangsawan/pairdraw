const CLOUD_SERVERS_KEY = 'pairdraw:cloud-servers'

/** The browser's storage, looked up when used, so a page may install one after this module loads. */
function cloudServersStorage(): Storage | null {
  return 'window' in globalThis ? window.localStorage : null
}

export function readCloudServersText(): string | null {
  return cloudServersStorage()?.getItem(CLOUD_SERVERS_KEY) ?? null
}

/** Saves the servers, throwing when the browser refuses the write (a full disk, for one). */
export function writeCloudServersText(text: string): void {
  cloudServersStorage()?.setItem(CLOUD_SERVERS_KEY, text)
}

/** Calls back when another tab changes the saved servers; this tab's own writes never do. */
export function watchCloudServersStorage(listener: () => void): void {
  if (!cloudServersStorage()) return
  window.addEventListener('storage', (event) => {
    if (event.key !== CLOUD_SERVERS_KEY && event.key !== null) return
    listener()
  })
}
