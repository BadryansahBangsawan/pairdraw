// Runs before the driver and its imports: a desktop webview build (`IS_TAURI`) whose test
// runtime flag is on, so `src/app/browser/**` takes its desktop paths.
globalThis.window = {
  __TAURI_INTERNALS__: {},
  location: { search: '?test' },
}
// The TS code warns through console.warn in two swallowed paths; keep recordings quiet.
console.warn = () => undefined
