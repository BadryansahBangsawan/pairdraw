import { tryOnScopeDispose } from '@vueuse/core'

export function useNativeMenuEvents(handler: (id: string) => void): void {
  let disposed = false
  let unlisten: (() => void) | undefined

  // The shell sends each menu command to one window with `emit_to`; the global `listen` would
  // also receive commands sent to every other window.
  void import('@tauri-apps/api/webviewWindow').then(({ getCurrentWebviewWindow }) => {
    return getCurrentWebviewWindow()
      .listen<string>('menu-event', (event) => {
        handler(event.payload)
      })
      .then((fn) => {
        if (disposed) fn()
        else unlisten = fn
        return undefined
      })
  })

  tryOnScopeDispose(() => {
    disposed = true
    unlisten?.()
    unlisten = undefined
  })
}
