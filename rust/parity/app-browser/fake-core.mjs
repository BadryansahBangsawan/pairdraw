// The `@tauri-apps/api/core` fake: `invoke` forwards to the driver's scripted webview.
export function invoke(command, args) {
  const handler = globalThis.__pairdrawFakeInvoke
  if (typeof handler !== 'function') {
    throw new Error(`no fake invoke handler for ${command}`)
  }
  return handler(command, args)
}
