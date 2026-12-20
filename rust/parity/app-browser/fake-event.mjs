// The `@tauri-apps/api/event` fake: `listen` registers with the driver's scripted events.
export function listen(name, handler) {
  const handlerFn = globalThis.__pairdrawFakeListen
  if (typeof handlerFn !== 'function') {
    return Promise.reject(new Error(`no fake listen handler for ${name}`))
  }
  return handlerFn(name, handler)
}
